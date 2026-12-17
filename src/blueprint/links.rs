// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Relative Markdown link checking, step input verification, and Veebzy graph export.

use super::{Error, Result, collect_files, first_heading, normalize_lexical, to_slash};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path},
};

/// A single broken link or missing step input path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLink {
    pub source_file: String,
    pub line: usize,
    pub target: String,
    pub kind: &'static str,
}

/// Directed link edge between two files inside the project root.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkEdge {
    pub from: String,
    pub to: String,
    pub relationship: &'static str,
}

/// Result of checking Markdown links and step inputs under a root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkReport {
    pub files_checked: usize,
    pub links_checked: usize,
    pub broken: Vec<BrokenLink>,
    pub edges: Vec<LinkEdge>,
}

/// Verify relative Markdown links and literal input paths in STEP.md contracts.
pub fn check_links(root: &Path) -> Result<LinkReport> {
    let files = collect_files(root)?;
    let mut files_checked = 0usize;
    let mut links_checked = 0usize;
    let mut broken = Vec::new();
    let mut edge_set: BTreeSet<LinkEdge> = BTreeSet::new();

    for rel in &files {
        let is_md = rel
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if !is_md {
            continue;
        }
        let source_slash = to_slash(rel);
        let lower_source = source_slash.to_ascii_lowercase();
        // A nested skill or Blueprint ships examples relative to their future destination.
        let nested_template = rel.ancestors().skip(1).any(|dir| {
            dir.file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("templates"))
                && ["SKILL.md", "BLUEPRINT.md"]
                    .iter()
                    .any(|marker| files.binary_search(&dir.with_file_name(marker)).is_ok())
        });
        if lower_source.starts_with("templates/")
            || lower_source.starts_with("archive/")
            || nested_template
        {
            continue;
        }
        files_checked += 1;

        let full = root.join(rel);
        let text = fs::read_to_string(&full).map_err(|e| Error::io(&full, e))?;
        let base_dir = rel.parent().unwrap_or_else(|| Path::new(""));
        let is_step = rel
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("STEP.md"));

        let mut in_code_fence = false;
        let mut in_inputs_section = false;

        for (idx, line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = line.trim_start();

            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_code_fence = !in_code_fence;
                continue;
            }
            if in_code_fence {
                continue;
            }

            if let Some(heading) = trimmed.strip_prefix("## ") {
                in_inputs_section = is_step && heading.trim().eq_ignore_ascii_case("inputs");
            } else if trimmed.starts_with("# ") {
                in_inputs_section = false;
            }

            for raw_target in extract_markdown_links(line) {
                if is_external_or_anchor(&raw_target) {
                    continue;
                }
                links_checked += 1;
                match resolve_markdown(root, base_dir, &raw_target) {
                    Some(resolved) => {
                        edge_set.insert(LinkEdge {
                            from: source_slash.clone(),
                            to: resolved,
                            relationship: "links",
                        });
                    }
                    None => {
                        broken.push(BrokenLink {
                            source_file: source_slash.clone(),
                            line: line_no,
                            target: raw_target,
                            kind: "markdown-link",
                        });
                    }
                }
            }

            if in_inputs_section {
                for raw_path in extract_backticked_paths(line) {
                    links_checked += 1;
                    match resolve_relative(root, base_dir, &raw_path) {
                        Some(resolved) => {
                            edge_set.insert(LinkEdge {
                                from: source_slash.clone(),
                                to: resolved,
                                relationship: "reads",
                            });
                        }
                        None => {
                            broken.push(BrokenLink {
                                source_file: source_slash.clone(),
                                line: line_no,
                                target: raw_path,
                                kind: "step-input",
                            });
                        }
                    }
                }
            }
        }
    }

    Ok(LinkReport {
        files_checked,
        links_checked,
        broken,
        edges: edge_set.into_iter().collect(),
    })
}

/// Build a map from target relative path -> set of source relative paths that link to it.
pub fn collect_inbound_references(root: &Path) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let report = check_links(root)?;
    let mut inbound: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for edge in report.edges {
        inbound.entry(edge.to).or_default().insert(edge.from);
    }
    Ok(inbound)
}

/// Export links as a Veebzy-compatible JSON system graph (`components` + `connections`),
/// ready for `veebzy import` and `veebzy ui`.
pub fn export_veebzy_graph_json(
    root: &Path,
    report: &LinkReport,
    workspace: Option<&Path>,
) -> anyhow::Result<String> {
    let root = root.canonicalize()?;
    let workspace = workspace.map(Path::canonicalize).transpose()?;
    let project = workspace
        .as_ref()
        .and_then(|w| root.strip_prefix(w).ok())
        .map(to_slash)
        .filter(|p| !p.is_empty())
        .or_else(|| root.file_name().map(|p| p.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "root".into());
    let key = |id: &str| format!("blueprint:{project}/{id}");
    let mut node_ids: BTreeSet<String> = BTreeSet::new();
    for edge in &report.edges {
        node_ids.insert(edge.from.clone());
        node_ids.insert(edge.to.clone());
    }

    // Include isolated Markdown documents too.
    for rel in collect_files(&root)? {
        if rel
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
            node_ids.insert(to_slash(&rel));
        }
    }

    let mut components = Vec::new();
    for id in node_ids {
        let group = id
            .split('/')
            .next()
            .filter(|_| id.contains('/'))
            .unwrap_or("root");
        let full = root.join(&id);
        let title = if full.is_file() && id.to_ascii_lowercase().ends_with(".md") {
            first_heading(&fs::read_to_string(&full)?)
        } else {
            None
        };
        components.push(
            json!({"id":key(&id), "owner":"me", "recovery":"Review file and links",
            "group":group, "type":"doc", "summary":title.as_ref().unwrap_or(&id)}),
        );
    }
    let connections: Vec<_> = report
        .edges
        .iter()
        .filter(|edge| edge.from != edge.to)
        .map(|edge| {
            json!({
                "id":edge.relationship, "from":key(&edge.from), "to":key(&edge.to), "relationship":edge.relationship
            })
        })
        .collect();
    Ok(
        serde_json::to_string_pretty(&json!({"components":components,"connections":connections}))?
            + "\n",
    )
}

fn is_external_or_anchor(target: &str) -> bool {
    let t = target.trim();
    let lower = t.to_ascii_lowercase();
    t.is_empty()
        || t.starts_with(['#', '?'])
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with("tel:")
        || lower.starts_with("file://")
}

pub(super) fn resolve_markdown(root: &Path, base_dir: &Path, target: &str) -> Option<String> {
    // Split before decoding so encoded delimiters remain part of the filename.
    let path = target.split(['#', '?']).next()?.trim();
    if path.is_empty() {
        return None;
    }
    let mut bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    while let Some((&byte, rest)) = bytes.split_first() {
        if let [b'%', hi, lo, tail @ ..] = bytes
            && let Some(h) = char::from(*hi).to_digit(16)
            && let Some(l) = char::from(*lo).to_digit(16)
        {
            decoded.push((h * 16 + l) as u8);
            bytes = tail;
        } else {
            decoded.push(byte);
            bytes = rest;
        }
    }
    resolve_relative(root, base_dir, std::str::from_utf8(&decoded).ok()?)
}

fn resolve_relative(root: &Path, base_dir: &Path, target: &str) -> Option<String> {
    if target.starts_with(['/', '\\']) || target.contains(':') {
        return None;
    }
    let normalized = normalize_lexical(&base_dir.join(target));
    let mut path = root.to_path_buf();
    for part in normalized.components() {
        let Component::Normal(name) = part else {
            return None;
        };
        path.push(name);
        let meta = path.symlink_metadata().ok()?;
        if crate::fsutil::is_link(&path).unwrap_or(true)
            || (!meta.is_file() && !meta.is_dir())
            || name.eq_ignore_ascii_case(".veebzy")
            || name.eq_ignore_ascii_case(".git")
        {
            return None;
        }
    }
    Some(if normalized.as_os_str().is_empty() {
        ".".into()
    } else {
        to_slash(&normalized)
    })
}

/// Extract `[label](target)` destinations outside inline code spans.
pub(super) fn extract_markdown_links(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut results = Vec::new();
    let mut i = 0;
    let mut code_ticks = 0usize;
    let mut seen_open_bracket = false;

    while i < bytes.len() {
        if bytes[i] == b'`' {
            let start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            let count = i - start;
            if code_ticks == 0 {
                code_ticks = count;
            } else if code_ticks == count {
                code_ticks = 0;
            }
            continue;
        }
        if code_ticks == 0 {
            if bytes[i] == b'[' {
                seen_open_bracket = true;
            } else if seen_open_bracket
                && bytes[i] == b']'
                && i + 1 < bytes.len()
                && bytes[i + 1] == b'('
            {
                let mut j = i + 2;
                let dest = if j < bytes.len() && bytes[j] == b'<' {
                    // Angle-bracketed destination `<path (with parens)>`.
                    let start = j + 1;
                    let mut end = None;
                    j = start;
                    while j < bytes.len() {
                        if bytes[j] == b'>' {
                            end = Some(j);
                            j += 1;
                            break;
                        }
                        j += 1;
                    }
                    // Advance to closing `)` after optional title.
                    while j < bytes.len() && bytes[j] != b')' {
                        j += 1;
                    }
                    if j < bytes.len() {
                        end.map(|e| line[start..e].trim())
                    } else {
                        None
                    }
                } else {
                    let mut depth = 1usize;
                    while j < bytes.len() && depth > 0 {
                        match bytes[j] {
                            b'(' => depth += 1,
                            b')' => depth -= 1,
                            _ => {}
                        }
                        if depth > 0 {
                            j += 1;
                        }
                    }
                    if depth == 0 {
                        let raw = line[i + 2..j].trim();
                        Some(raw.split_whitespace().next().unwrap_or(""))
                    } else {
                        None
                    }
                };
                if let Some(dest) = dest {
                    if !dest.is_empty() {
                        results.push(dest.to_string());
                    }
                    seen_open_bracket = false;
                    i = j + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    results
}

/// Extract backticked file/folder paths inside `## Inputs` sections.
fn extract_backticked_paths(line: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('`') else {
            break;
        };
        let token = after[..end].trim();
        if looks_like_path(token) {
            results.push(token.to_string());
        }
        rest = &after[end + 1..];
    }
    results
}

fn looks_like_path(token: &str) -> bool {
    if token.is_empty()
        || token.contains('*')
        || token.contains('<')
        || token.contains('>')
        || token.starts_with("http://")
        || token.starts_with("https://")
    {
        return false;
    }
    token.contains(['/', '\\']) || Path::new(token).extension().is_some()
}
