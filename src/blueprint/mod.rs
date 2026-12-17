// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Human-centered project folder blueprints, audits, and verification for Veebzy.
//!
//! Runs locally, without requiring a workspace database.

use anyhow::{Context, ensure};
use std::{
    error::Error as StdError,
    fmt, fs, io,
    path::{Component, Path, PathBuf},
};

pub mod index;
pub mod layout;
pub mod links;
pub mod quotes;
#[cfg(test)]
mod tests;
pub mod walk;

pub(crate) const ENTRY_FILES: [&str; 6] = [
    "AGENTS.md",
    "README.md",
    "STATUS.md",
    "CLAUDE.md",
    "GEMINI.md",
    "START_HERE.md",
];

#[derive(clap::Subcommand)]
pub enum Command {
    /// Preview a layout. Add --apply to create files (refuses to overwrite existing files)
    Scaffold {
        layout: layout::LayoutKind,
        dest: PathBuf,
        #[arg(long, value_name = "TITLE")]
        name: Option<String>,
        #[arg(long)]
        apply: bool,
    },
    /// Inventory roles, incoming references and case-insensitive name collisions
    Audit {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Check relative links and step inputs; optionally export a new graph for import
    Links {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long, value_name = "OUT.json")]
        graph: Option<PathBuf>,
    },
    /// Preview INDEX.md or write the generated index
    Index {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        write: bool,
    },
    /// Match cited blockquotes exactly and screen avoid terms
    Quotes {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long, value_name = "FILE")]
        avoid: Option<PathBuf>,
    },
    /// Check existing entry files and links, plus contracts and reviews for Blueprint workflows
    Check {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
}

impl Command {
    pub fn run(self, base: &Path, workspace: Option<&Path>) -> anyhow::Result<()> {
        use std::io::Write;
        ensure!(base.is_dir(), "expected a directory: {}", base.display());
        let base = std::path::absolute(base)?;
        match self {
            Self::Scaffold {
                layout,
                dest,
                name,
                apply,
            } => {
                let dest = crate::fsutil::normalize_lexical(&base.join(dest));
                let title = name
                    .as_deref()
                    .or_else(|| dest.file_name()?.to_str())
                    .unwrap_or("My Project");
                ensure!(
                    !title.trim().is_empty() && !title.contains(['\r', '\n']),
                    "supply a one-line project title"
                );
                if apply {
                    let created = layout::apply_scaffold(&dest, layout, title)?;
                    println!(
                        "Created {} layout '{title}' at {} ({} files)",
                        layout.title(),
                        dest.display(),
                        created.len()
                    );
                } else {
                    println!(
                        "Preview: {} layout '{title}' at {}",
                        layout.title(),
                        dest.display()
                    );
                    for entry in layout::plan_scaffold(layout, title) {
                        println!(
                            "  {}{}",
                            to_slash(&entry.rel_path),
                            if entry.content.is_none() { "/" } else { "" }
                        );
                    }
                    println!("Repeat with --apply to create these files.");
                }
            }
            Self::Audit { dir } => {
                let report = layout::audit_tree(&base.join(dir))?;
                for file in report.files {
                    let refs = file.referenced_by.join(", ");
                    println!(
                        "[{}] {} ({} bytes) {} · refs: {refs}",
                        file.role.label(),
                        file.rel_path,
                        file.bytes,
                        file.title.as_deref().unwrap_or("")
                    );
                }
                for (_, paths) in &report.case_collisions {
                    eprintln!("Case collision: {}", paths.join(" vs "));
                }
                ensure!(
                    report.case_collisions.is_empty(),
                    "case-insensitive path collisions"
                );
            }
            Self::Links { dir, graph } => {
                let root = base.join(dir);
                let report = links::check_links(&root)?;
                println!(
                    "Checked {} Markdown files, {} links/inputs ({} edges)",
                    report.files_checked,
                    report.links_checked,
                    report.edges.len()
                );
                for b in &report.broken {
                    eprintln!(
                        "Broken {} {}:{} -> {}",
                        b.kind, b.source_file, b.line, b.target
                    );
                }
                ensure!(
                    report.broken.is_empty(),
                    "{} broken links or inputs",
                    report.broken.len()
                );
                if let Some(path) = graph {
                    let path = base.join(path);
                    ensure!(
                        path.extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("json")),
                        "use a .json graph path"
                    );
                    let json = links::export_veebzy_graph_json(&root, &report, workspace)?;
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::File::create_new(&path)
                        .with_context(|| format!("choose a new graph file: {}", path.display()))?
                        .write_all(json.as_bytes())?;
                    println!("Wrote {}", path.display());
                }
            }
            Self::Index { dir, write } => {
                let root = base.join(dir);
                if write {
                    index::write_index(&root)?;
                    println!("Updated {}", root.join("INDEX.md").display());
                } else {
                    print!("{}", index::render_index(&root)?);
                }
            }
            Self::Quotes { dir, avoid } => {
                let report =
                    quotes::verify_quotes(&base.join(dir), avoid.map(|p| base.join(p)).as_deref())?;
                println!("Checked {} cited quotes", report.quotes_checked);
                for m in &report.mismatches {
                    eprintln!(
                        "Mismatch {}:{} ({}): {} [\"{}\"]",
                        m.file, m.line, m.source, m.reason, m.quote_preview
                    );
                }
                for hit in &report.avoid_hits {
                    eprintln!("Avoid {}:{} contains '{}'", hit.file, hit.line, hit.term);
                }
                ensure!(
                    report.mismatches.is_empty() && report.avoid_hits.is_empty(),
                    "quote or avoid-term check failed"
                );
            }
            Self::Check { dir } => {
                let report = walk::check_project(&base.join(dir))?;
                if let Some(entry) = report.entry {
                    println!("Entry: {entry}");
                }
                println!(
                    "Fresh-eyes check: {} steps, {} links checked, {} broken",
                    report.steps.len(),
                    report.links_checked,
                    report.broken_links
                );
                for step in &report.steps {
                    println!(
                        "{} · review: {} · ~{} tokens",
                        step.step_dir, step.review_state, step.estimated_tokens
                    );
                }
                for finding in &report.findings {
                    eprintln!(
                        "{:?} {}: {}",
                        finding.severity, finding.path, finding.message
                    );
                }
                ensure!(!report.has_errors(), "project check failed");
            }
        }
        Ok(())
    }
}

/// Error returned by blueprint operations.
#[derive(Debug)]
pub enum Error {
    Io { path: PathBuf, source: io::Error },
    InvalidArgument(String),
    NotFound(PathBuf),
    AlreadyExists(PathBuf),
}

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::InvalidArgument(msg) => write!(f, "{msg}"),
            Self::NotFound(path) => write!(f, "path not found: {}", path.display()),
            Self::AlreadyExists(path) => write!(f, "path already exists: {}", path.display()),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Directories skipped during workspace scans (build caches, VCS internals, Veebzy private state).
pub(crate) fn should_skip_dir(dir: &Path, name: &str) -> bool {
    crate::fsutil::should_skip_dir(dir, name)
}

/// Recursively collect all regular files beneath `root`, sorted deterministically by relative path.
pub(crate) fn collect_files(root: &Path) -> Result<Vec<PathBuf>> {
    if !root.exists() {
        return Err(Error::NotFound(root.to_path_buf()));
    }
    let mut out = Vec::new();
    walk_dir(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

fn walk_dir(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries = fs::read_dir(dir).map_err(|e| Error::io(dir, e))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(dir, e))?;
        paths.push(entry.path());
    }
    paths.sort();

    for path in paths {
        let meta = fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?;
        if crate::fsutil::is_link(&path).unwrap_or(true) {
            continue;
        }
        if meta.is_dir() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if should_skip_dir(&path, name) {
                continue;
            }
            walk_dir(root, &path, out)?;
        } else if meta.is_file() {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push(rel);
        }
    }
    Ok(())
}

/// Format a relative path with forward slashes for Markdown links and reports.
pub(crate) fn to_slash(path: &Path) -> String {
    let mut parts = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            Component::ParentDir => parts.push("..".to_string()),
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => {}
        }
    }
    parts.join("/")
}

/// Lexically normalize `.` and `..` components without touching the filesystem.
pub(crate) fn normalize_lexical(path: &Path) -> PathBuf {
    crate::fsutil::normalize_lexical(path)
}

/// Parse lightweight YAML frontmatter (`---` ... `---`) at the top of a Markdown file.
pub(crate) fn parse_frontmatter(text: &str) -> Vec<(String, String)> {
    let trimmed = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = trimmed.lines();
    if lines.next().map(str::trim) != Some("---") {
        return Vec::new();
    }
    let mut fields = Vec::new();
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = line.split_once(':') {
            let key = key.trim().to_ascii_lowercase();
            let val = val.trim().trim_matches('"').trim_matches('\'').to_string();
            if !key.is_empty() {
                fields.push((key, val));
            }
        }
    }
    fields
}

/// Extract the first level-1 Markdown heading (`# Title`), skipping YAML frontmatter.
pub(crate) fn first_heading(text: &str) -> Option<String> {
    let trimmed = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = trimmed.lines().peekable();
    if lines.peek().map(|l| l.trim()) == Some("---") {
        lines.next();
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
        }
    }
    for line in lines {
        if let Some(rest) = line.strip_prefix("# ") {
            let title = rest.trim();
            if !title.is_empty() {
                return Some(title.to_string());
            }
        }
    }
    None
}
