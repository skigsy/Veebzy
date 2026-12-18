// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! The Markdown handoff each job keeps in the workspace. Agents write it; the
//! ledger records its SHA-256 at each transition so a reader can tell whether
//! the file still matches the last recorded state.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{ErrorKind, Read, Write},
    time::UNIX_EPOCH,
};

pub const DIR: &str = "Handoffs";

pub fn active(id: &str) -> String {
    format!("{DIR}/{id}.md")
}

pub fn archived(id: &str) -> String {
    format!("{DIR}/done/{id}.md")
}

pub fn relative(db: &Connection, root: &Path, id: &str) -> Result<String> {
    if db
        .prepare_cached("SELECT 1 FROM jobs WHERE id=? AND state IN ('done','cancelled')")?
        .exists([id])?
    {
        setup::check_dir(&root.join(DIR).join("done"))?;
        let saved = archived(id);
        if root.join(&saved).try_exists()? || !root.join(active(id)).try_exists()? {
            return Ok(saved);
        }
    }
    // Closed jobs in older workspaces stay readable before upgrade.
    Ok(active(id))
}

pub fn archive_dir(root: &Path) -> Result<()> {
    let folder = root.join(DIR);
    setup::check_dir(&folder)?;
    let done = folder.join("done");
    setup::check_dir(&done)?;
    fs::create_dir_all(done)?;
    Ok(())
}

/// Pre-flight check run before committing DB closure so a conflicting archive
/// rolls back the transaction cleanly instead of leaving DB closed and file active.
pub fn archive_check(root: &Path, id: &str) -> Result<()> {
    let from = root.join(active(id));
    if !from.try_exists()? {
        return Ok(());
    }
    ensure!(
        !fsutil::is_link(&from)? && from.symlink_metadata()?.is_file(),
        "expected a regular handoff for {id}"
    );
    let folder = root.join(DIR);
    setup::check_dir(&folder)?;
    let done = folder.join("done");
    setup::check_dir(&done)?;
    let to = root.join(archived(id));
    if to.try_exists()? {
        ensure!(
            !fsutil::is_link(&to)? && to.symlink_metadata()?.is_file(),
            "archive {id} without replacing {}",
            to.display()
        );
        ensure!(
            fs::read(&to)? == fs::read(&from)?,
            "archive {id} without replacing {}",
            to.display()
        );
    }
    Ok(())
}

pub fn archive(root: &Path, id: &str) -> Result<()> {
    let from = root.join(active(id));
    if !from.try_exists()? {
        return Ok(());
    }
    ensure!(
        !fsutil::is_link(&from)? && from.symlink_metadata()?.is_file(),
        "expected a regular handoff for {id}"
    );
    archive_dir(root)?;
    let to = root.join(archived(id));
    if to.try_exists()? {
        ensure!(
            !fsutil::is_link(&to)?
                && to.symlink_metadata()?.is_file()
                && fs::read(&to)? == fs::read(&from)?,
            "archive {id} without replacing {}",
            to.display()
        );
        fs::remove_file(from)?;
        return Ok(());
    }
    // Prefer hard_link (never overwrites on Unix), falling back to create_new copy
    // on filesystems without hard links (e.g. FAT32/exFAT removable drives).
    match fs::hard_link(&from, &to) {
        Ok(()) => {}
        Err(e) if hard_link_unsupported(&e) => {
            let bytes = fs::read(&from)?;
            fs::File::create_new(&to)
                .with_context(|| format!("archive {id} without replacing {}", to.display()))?
                .write_all(&bytes)?;
        }
        Err(e) => {
            return Err(e)
                .with_context(|| format!("archive {id} without replacing {}", to.display()));
        }
    }
    fs::remove_file(from)?;
    Ok(())
}

fn hard_link_unsupported(e: &std::io::Error) -> bool {
    e.kind() == ErrorKind::Unsupported
        || e.kind() == ErrorKind::CrossesDevices
        || cfg!(windows) && matches!(e.raw_os_error(), Some(1 | 17 | 50))
}

/// Render the handoff template body for a job.
pub fn template_body(id: &str, brief: &str) -> String {
    let title = brief.split_whitespace().collect::<Vec<_>>().join(" ");
    include_str!("../assets/handoff.md")
        .replace("{title}", &title)
        .replace("{id}", id)
}

/// Digest of the existing handoff file, or the template bytes if it will be scaffolded.
pub fn initial_digest(root: &Path, id: &str, brief: &str) -> Result<String> {
    let path = root.join(active(id));
    if let Some(existing) = digest(&path)? {
        return Ok(existing);
    }
    Ok(format!("{:x}", Sha256::digest(template_body(id, brief))))
}

/// Create the job's handoff from the template. An existing file is kept as is.
pub fn scaffold(root: &Path, id: &str, brief: &str) -> Result<()> {
    let dir = root.join(DIR);
    setup::check_dir(&dir)?;
    fs::create_dir_all(dir)?;
    let body = template_body(id, brief);
    match fs::File::create_new(root.join(active(id))) {
        Ok(mut file) => Ok(Write::write_all(&mut file, body.as_bytes())?),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e).context("create the handoff file"),
    }
}

pub fn digest(path: &Path) -> Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(format!("{:x}", Sha256::digest(&bytes)))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[derive(Default)]
pub struct Summary {
    pub finished: Option<String>,
    pub next: Option<String>,
    pub blocked: Option<String>,
}

pub fn read(path: &Path) -> Result<Option<Summary>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(summarize(&text))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The lead line says what finished. The first line under a Next, Remaining or
/// Continue heading is the next action. A line starting with "Blocked", or the
/// first line under a Blocker heading, is the blocker. Template comments and
/// fenced code blocks are skipped, so an untouched handoff has no finished line.
pub fn summarize(text: &str) -> Summary {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut s = Summary::default();
    let mut section = String::new();
    let mut comment = false;
    let mut fence = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if comment {
            comment = !line.contains("-->");
            continue;
        }
        if line.starts_with("<!--") {
            comment = !line.contains("-->");
            continue;
        }
        if let Some(heading) = line.strip_prefix("## ") {
            section = heading.trim().to_lowercase();
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let item = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .unwrap_or(line)
            .trim();
        if item.is_empty() {
            continue;
        }
        if s.blocked.is_none()
            && (item.to_lowercase().starts_with("blocked") || section.starts_with("block"))
        {
            s.blocked = Some(item.into());
        }
        if section.is_empty() {
            s.finished.get_or_insert_with(|| clip(item));
        } else if ["next", "remaining", "continue"]
            .iter()
            .any(|k| section.starts_with(k))
        {
            s.next.get_or_insert_with(|| item.into());
        }
    }
    s
}
fn clip(text: &str) -> String {
    match text.char_indices().nth(200) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.into(),
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct FileState {
    baseline: BTreeMap<String, Fingerprint>,
    changed: BTreeSet<String>,
    partial: bool,
    metadata_only: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Fingerprint {
    len: u64,
    modified: Option<u128>,
    hash: Option<String>,
}

impl FileState {
    pub fn start(root: &Path, adopted: &BTreeMap<String, PathBuf>, scopes: &[String]) -> Self {
        let scan = Scan::new(root, adopted, scopes, &[]);
        Self {
            baseline: scan.files,
            partial: scan.partial,
            ..Self::default()
        }
    }

    // Compare only paths leaving the claim. Retained paths keep their original baseline.
    pub fn finish(
        &mut self,
        root: &Path,
        adopted: &BTreeMap<String, PathBuf>,
        scopes: &[String],
        keep: &[String],
    ) {
        let scan = Scan::new(root, adopted, scopes, keep);
        let retained = |file: &str| is_retained(file, keep);
        for (path, after) in &scan.files {
            if retained(path) {
                continue;
            }
            let changed = match self.baseline.get(path) {
                None => !self.partial,
                Some(before) => match (&before.hash, &after.hash) {
                    (Some(a), Some(b)) => a != b,
                    _ => {
                        self.metadata_only = true;
                        before.len != after.len || before.modified != after.modified
                    }
                },
            };
            if changed {
                self.changed.insert(path.clone());
            }
        }
        self.baseline.retain(|path, _| {
            if retained(path) {
                return true;
            }
            if !scan.partial && !scan.files.contains_key(path) {
                self.changed.insert(path.clone());
            }
            false
        });
        self.partial |= scan.partial;
    }

    pub fn brief(&self) -> String {
        if self.partial || self.metadata_only {
            format!(" · {} changed (estimate)", self.changed.len())
        } else if self.changed.is_empty() {
            String::new()
        } else {
            format!(" · {} changed", self.changed.len())
        }
    }

    pub fn describe(&self) -> String {
        let scan = if self.partial {
            " (partial scan)"
        } else if self.metadata_only {
            " (some files compared by metadata only)"
        } else {
            ""
        };
        match self.changed.len() {
            0 if !scan.is_empty() => format!("No changes confirmed{scan}"),
            0 => "No claimed files changed".into(),
            n => format!(
                "Changed {n} file{}{scan} · {}{}",
                if n == 1 { "" } else { "s" },
                self.changed
                    .iter()
                    .take(10)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                if n > 10 { ", …" } else { "" }
            ),
        }
    }
}

fn is_retained(file: &str, keep: &[String]) -> bool {
    if keep.is_empty() {
        return false;
    }
    let path = file.to_lowercase();
    keep.iter()
        .any(|scope| path == *scope || path.strip_prefix(scope).is_some_and(|s| s.starts_with('/')))
}

pub fn linked(path: &Path) -> bool {
    fsutil::is_link(path).unwrap_or(true)
}

struct Scan {
    files: BTreeMap<String, Fingerprint>,
    entries: usize,
    bytes: u64,
    partial: bool,
}

impl Scan {
    fn new(
        root: &Path,
        adopted: &BTreeMap<String, PathBuf>,
        scopes: &[String],
        keep: &[String],
    ) -> Self {
        let mut scan = Self {
            files: BTreeMap::new(),
            entries: 5000,
            bytes: 64 * 1024 * 1024,
            partial: false,
        };
        for scope in scopes {
            if is_retained(scope, keep) {
                continue;
            }
            if let Err(err) = scan.scope(root, adopted, scope, keep) {
                eprintln!("Partial change scan for {scope}: {err}");
                scan.partial = true;
            }
        }
        scan
    }

    fn scope(
        &mut self,
        root: &Path,
        adopted: &BTreeMap<String, PathBuf>,
        scope: &str,
        keep: &[String],
    ) -> Result<()> {
        let (head, rest) = match scope.split_once('/') {
            Some((h, r)) => (h, Some(r)),
            None => (scope, None),
        };
        // If the leading segment matches an adopted external system, resolve under its watched folder.
        if let Some(watch) = adopted.get(head)
            && !root.join(head).exists()
        {
            if !watch.is_dir() || linked(watch) {
                return Ok(());
            }
            let base = watch.canonicalize()?;
            let mut at = base.clone();
            if let Some(sub) = rest {
                for part in sub.split('/') {
                    let Some(next) = resolve_segment(&at, part)? else {
                        return Ok(());
                    };
                    at = next;
                }
            }
            if !at.canonicalize()?.starts_with(&base) {
                return Ok(());
            }
            return self.walk(&base, Some(head), &at, keep);
        }

        let mut at = root.to_path_buf();
        for part in scope.split('/') {
            let Some(next) = resolve_segment(&at, part)? else {
                return Ok(());
            };
            at = next;
        }
        self.walk(root, None, &at, keep)
    }

    fn walk(
        &mut self,
        base: &Path,
        prefix: Option<&str>,
        at: &Path,
        keep: &[String],
    ) -> Result<()> {
        if self.entries == 0 {
            self.partial = true;
            return Ok(());
        }
        self.entries -= 1;
        let meta = match at.symlink_metadata() {
            Ok(m) => m,
            Err(err) => {
                eprintln!("Partial change scan for {}: {err}", at.display());
                self.partial = true;
                return Ok(());
            }
        };
        if linked(at) {
            return Ok(());
        }
        let rel_key = format_key(base, prefix, at);
        if let Some(key) = &rel_key
            && is_retained(key, keep)
        {
            return Ok(());
        }
        if meta.is_dir() {
            if let Some(name) = at.file_name().and_then(|s| s.to_str())
                && at != base
                && fsutil::should_skip_dir(at, name)
            {
                return Ok(());
            }
            let entries = match fs::read_dir(at) {
                Ok(e) => e,
                Err(err) => {
                    eprintln!("Partial change scan for {}: {err}", at.display());
                    self.partial = true;
                    return Ok(());
                }
            };
            for entry in entries {
                if self.entries == 0 {
                    self.partial = true;
                    break;
                }
                let entry = match entry {
                    Ok(e) => e,
                    Err(err) => {
                        eprintln!("Partial change scan for {}: {err}", at.display());
                        self.partial = true;
                        continue;
                    }
                };
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with('.') {
                    continue;
                }
                let child = entry.path();
                if fsutil::should_skip_dir(&child, &name_str) {
                    continue;
                }
                self.walk(base, prefix, &child, keep)?;
            }
        } else if meta.is_file()
            && let Some(name) = rel_key
        {
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos());
            let hash = if meta.len() <= self.bytes {
                match fs::File::open(at) {
                    Ok(mut file) => {
                        let mut digest = Sha256::new();
                        let mut chunk = [0u8; 8192];
                        let mut hashed = true;
                        loop {
                            match file.read(&mut chunk) {
                                Ok(0) => break,
                                Ok(n) => {
                                    if n as u64 > self.bytes {
                                        hashed = false;
                                        break;
                                    }
                                    self.bytes -= n as u64;
                                    digest.update(&chunk[..n]);
                                }
                                Err(err) => {
                                    eprintln!("Partial change scan for {}: {err}", at.display());
                                    self.partial = true;
                                    hashed = false;
                                    break;
                                }
                            }
                        }
                        hashed.then(|| format!("{:x}", digest.finalize()))
                    }
                    Err(err) => {
                        eprintln!("Partial change scan for {}: {err}", at.display());
                        self.partial = true;
                        None
                    }
                }
            } else {
                None
            };
            self.files.insert(
                name,
                Fingerprint {
                    len: meta.len(),
                    modified,
                    hash,
                },
            );
        }
        Ok(())
    }
}

fn resolve_segment(at: &Path, part: &str) -> Result<Option<PathBuf>> {
    let meta = at.symlink_metadata()?;
    if matches!(part, ".git" | ".veebzy") || !meta.is_dir() || linked(at) {
        return Ok(None);
    }
    for entry in fs::read_dir(at)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().to_lowercase() == part {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

fn format_key(base: &Path, prefix: Option<&str>, at: &Path) -> Option<String> {
    let rel = at
        .strip_prefix(base)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    match (prefix, rel.is_empty()) {
        (Some(p), true) => Some(p.to_string()),
        (Some(p), false) => Some(format!("{p}/{rel}")),
        (None, true) => None,
        (None, false) => Some(rel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_strips_bom_and_skips_fenced_code_blocks() {
        let untouched = "\u{feff}# Demo\n\n<!-- Write what finished -->\n```sh\necho fake\n```\n## Next\n\n<!-- Next step -->\n";
        let s = summarize(untouched);
        assert!(s.finished.is_none());
        assert!(s.next.is_none());

        let filled = "\u{feff}# Demo\n\nShipped the patch.\n```md\n## Next\nnot real\n```\n## Next\nRun tests.\n";
        let s2 = summarize(filled);
        assert_eq!(s2.finished.as_deref(), Some("Shipped the patch."));
        assert_eq!(s2.next.as_deref(), Some("Run tests."));
    }

    #[test]
    fn summarize_keeps_long_action_lines_whole() {
        let next = format!("Run this exact command: {}", "step-".repeat(50));
        let body = format!("# Demo\n\nShort finish.\n\n## Next\n\n{next}\n");
        let summary = summarize(&body);
        assert_eq!(summary.finished.as_deref(), Some("Short finish."));
        assert_eq!(summary.next.as_deref(), Some(next.as_str()));

        let blocked = format!("Blocked: {}", "waiting-".repeat(40));
        let body = format!("# Demo\n\nShort finish.\n\n## Next\n\n{blocked}\n");
        let summary = summarize(&body);
        assert_eq!(summary.blocked.as_deref(), Some(blocked.as_str()));
        assert_eq!(summary.next.as_deref(), Some(blocked.as_str()));

        let long_finish = format!("Finished {}", "word ".repeat(80));
        let summary = summarize(&format!("# Demo\n\n{long_finish}\n"));
        assert!(summary.finished.unwrap().chars().count() <= 201);
    }
}
