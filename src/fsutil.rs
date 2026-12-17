// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Shared filesystem safety, atomic temp-file writes, path normalization,
//! and bounded subprocess execution.

use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Directories skipped during workspace and repository scans.
pub fn should_skip_dir(dir: &Path, name: &str) -> bool {
    matches!(
        name,
        ".git" | ".veebzy" | "node_modules" | "target" | ".venv" | "__pycache__" | ".idea"
    ) || dir.join("CACHEDIR.TAG").is_file()
}

/// Returns true if `path` is a symlink or (on Windows) an NTFS directory junction /
/// mount point. Cloud placeholders (OneDrive/iCloud) and WOF-compressed files carry
/// `FILE_ATTRIBUTE_REPARSE_POINT` with non-link tags and return `false`.
pub fn is_link(path: &Path) -> io::Result<bool> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_type().is_symlink() {
            return Ok(true);
        }
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
            return Ok(false);
        }
        windows_is_symlink_or_mount_point(path)
    }
    #[cfg(not(windows))]
    {
        Ok(meta.file_type().is_symlink())
    }
}

#[cfg(windows)]
fn windows_is_symlink_or_mount_point(path: &Path) -> io::Result<bool> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
    const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

    #[repr(C)]
    struct Win32FindDataW {
        dw_file_attributes: u32,
        ft_creation_time: [u32; 2],
        ft_last_access_time: [u32; 2],
        ft_last_write_time: [u32; 2],
        n_file_size_high: u32,
        n_file_size_low: u32,
        dw_reserved0: u32,
        dw_reserved1: u32,
        c_file_name: [u16; 260],
        c_alternate_file_name: [u16; 14],
    }

    unsafe extern "system" {
        fn FindFirstFileW(
            lp_file_name: *const u16,
            lp_find_file_data: *mut Win32FindDataW,
        ) -> *mut c_void;
        fn FindClose(h_find_file: *mut c_void) -> i32;
    }

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    // Strip trailing path separators (except drive root like `C:\`) so FindFirstFileW queries the entry itself.
    while wide.len() > 3 && matches!(wide.last(), Some(&b) if b == b'\\' as u16 || b == b'/' as u16)
    {
        wide.pop();
    }
    wide.push(0);

    let mut data: Win32FindDataW = unsafe { std::mem::zeroed() };
    let handle = unsafe { FindFirstFileW(wide.as_ptr(), &mut data) };
    let invalid = -1isize as *mut c_void;
    if handle == invalid {
        // Fail closed when a reparse point's tag cannot be inspected.
        return Ok(true);
    }
    unsafe {
        FindClose(handle);
    }
    Ok(matches!(
        data.dw_reserved0,
        IO_REPARSE_TAG_SYMLINK | IO_REPARSE_TAG_MOUNT_POINT
    ))
}

/// Write `bytes` to `target` atomically via a unique temporary file beside `target`.
/// Removes the temporary file on any error so failed writes never wedge future runs.
pub fn write_atomic(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target.parent().context("missing parent directory")?;
    let stem = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let pid = std::process::id();
    let mut attempt = 0u32;
    let (tmp_path, mut file) = loop {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{stem}.veebzy-{pid}-{seq}.tmp"));
        match fs::File::create_new(&candidate) {
            Ok(f) => break (candidate, f),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempt < 16 => {
                attempt += 1;
            }
            Err(e) => return Err(e).with_context(|| format!("create {}", candidate.display())),
        }
    };

    struct RemoveOnDrop(Option<PathBuf>);
    impl Drop for RemoveOnDrop {
        fn drop(&mut self) {
            if let Some(p) = self.0.take() {
                let _ = fs::remove_file(p);
            }
        }
    }
    let mut guard = RemoveOnDrop(Some(tmp_path.clone()));
    file.write_all(bytes)?;
    file.sync_all().or_else(|_| file.sync_data())?;
    drop(file);
    fs::rename(&tmp_path, target).with_context(|| format!("replace {}", target.display()))?;
    guard.0 = None;
    Ok(())
}

/// Lexically normalize `.` and `..` components without touching the filesystem.
pub fn normalize_lexical(path: &Path) -> PathBuf {
    let mut stack: Vec<Component<'_>> = Vec::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => match stack.last() {
                Some(Component::Normal(_)) => {
                    stack.pop();
                }
                Some(Component::RootDir) => {}
                _ => stack.push(comp),
            },
            other => stack.push(other),
        }
    }
    stack.into_iter().collect()
}

/// Strip the Windows `\\?\` verbatim disk prefix so canonicalized paths stay readable
/// and consistent with `std::path::absolute`.
pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str()
            && let Some(rest) = s.strip_prefix(r"\\?\")
            && !rest.starts_with("UNC\\")
        {
            return PathBuf::from(rest);
        }
    }
    path
}

/// Canonicalize an existing path (fixing Windows casing and Unix `..`), or lexically
/// normalize an absolute path when the target no longer exists.
pub fn normalized_path(path: &Path) -> Result<PathBuf> {
    if let Ok(real) = fs::canonicalize(path) {
        return Ok(strip_verbatim(real));
    }
    Ok(normalize_lexical(&std::path::absolute(path)?))
}

/// Check whether `child` is `root` or inside `root` (case-insensitive on Windows).
pub fn path_starts_with(child: &Path, root: &Path) -> bool {
    #[cfg(windows)]
    {
        let mut c_iter = child.components();
        for r in root.components() {
            let Some(c) = c_iter.next() else {
                return false;
            };
            if !c
                .as_os_str()
                .to_string_lossy()
                .eq_ignore_ascii_case(&r.as_os_str().to_string_lossy())
            {
                return false;
            }
        }
        true
    }
    #[cfg(not(windows))]
    {
        child.starts_with(root)
    }
}

/// Returns true if a single path segment is safe as a filename on Windows, macOS, and Linux.
pub fn safe_filename_part(part: &str) -> bool {
    if part.is_empty()
        || part.starts_with('.')
        || part.ends_with('.')
        || part.trim() != part
        || part.chars().any(|c| {
            c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
    {
        return false;
    }
    let stem = part
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| ('1'..='9').contains(&c)))
}

/// Run a command with piped stdout/stderr and a hard wall-clock timeout.
pub fn output_with_timeout(cmd: &mut Command, timeout: Duration) -> Result<Output> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    fn drain(mut pipe: impl Read) -> io::Result<Vec<u8>> {
        let mut buf = Vec::new();
        pipe.read_to_end(&mut buf)?;
        Ok(buf)
    }
    let out_pipe = child.stdout.take().context("missing stdout pipe")?;
    let err_pipe = child.stderr.take().context("missing stderr pipe")?;
    let out_thread = thread::spawn(move || drain(out_pipe));
    let err_thread = thread::spawn(move || drain(err_pipe));
    let deadline = Instant::now() + timeout;
    let status = loop {
        // A bridge may exit while its worker still holds the output pipes.
        let status = child.try_wait()?;
        if let Some(status) = status
            && out_thread.is_finished()
            && err_thread.is_finished()
        {
            break status;
        }
        if Instant::now() >= deadline {
            if status.is_none() {
                child.kill()?;
                child.wait()?;
            }
            bail!("command timed out after {timeout:?}");
        }
        thread::sleep(Duration::from_millis(20));
    };
    let stdout = out_thread
        .join()
        .map_err(|_| anyhow::anyhow!("stdout reader stopped"))??;
    let stderr = err_thread
        .join()
        .map_err(|_| anyhow::anyhow!("stderr reader stopped"))??;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherited_output_pipes_cannot_extend_the_command_deadline() {
        let mut child = Command::new(if cfg!(windows) { "python" } else { "python3" });
        child.args(["-I", "-c", "import subprocess,sys; subprocess.Popen([sys.executable,'-I','-c','import time; time.sleep(1)'], stdout=sys.stdout, stderr=sys.stderr)"]);
        let result = output_with_timeout(&mut child, Duration::from_millis(400));
        assert!(result.unwrap_err().to_string().contains("timed out"));
    }

    #[test]
    fn rejects_windows_reserved_names_and_bad_chars() {
        assert!(!safe_filename_part("CON"));
        assert!(!safe_filename_part("nul.txt"));
        assert!(!safe_filename_part("COM1.md"));
        assert!(!safe_filename_part("lpt9"));
        assert!(!safe_filename_part("a:b"));
        assert!(!safe_filename_part("a?b"));
        assert!(!safe_filename_part("a*b"));
        assert!(!safe_filename_part(".hidden"));
        assert!(!safe_filename_part("trailing."));
        assert!(safe_filename_part("COM0.txt"));
        assert!(safe_filename_part("report-2026.md"));
    }

    #[test]
    fn write_atomic_replaces_and_leaves_no_tmp() {
        let dir = std::env::temp_dir().join(format!(
            "veebzy-fsutil-test-{}-{}",
            std::process::id(),
            TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("out.md");
        write_atomic(&target, b"first").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"first");
        write_atomic(&target, b"second").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");
        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["out.md"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
