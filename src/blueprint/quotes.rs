// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Quote-to-source verification and avoid-term screening for research folders.

use super::{Error, Result, collect_files, links, to_slash};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// One quote verification failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuoteMismatch {
    pub file: String,
    pub line: usize,
    pub source: String,
    pub quote_preview: String,
    pub reason: String,
}

/// One forbidden/avoid term hit found in a Markdown note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvoidHit {
    pub file: String,
    pub line: usize,
    pub term: String,
}

/// Summary returned by `verify_quotes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuoteReport {
    pub quotes_checked: usize,
    pub mismatches: Vec<QuoteMismatch>,
    pub avoid_hits: Vec<AvoidHit>,
}

/// Verify cited quotes against their linked local source files and check for avoid-list phrases.
///
/// Looks for blockquote lines carrying a double-quoted passage and a relative Markdown link
/// to a source file, e.g.:
/// `> "Exact words from the transcript." — [Interview](../Sources/interview.md)`
///
/// If `avoid_file` is `None`, automatically uses `Reference/avoid-terms.txt` when present.
pub fn verify_quotes(root: &Path, avoid_file: Option<&Path>) -> Result<QuoteReport> {
    let files = collect_files(root)?;
    let avoid_terms = load_avoid_terms(root, avoid_file)?;
    let avoid_path_norm = resolve_avoid_rel(root, avoid_file);

    let mut source_cache: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut quotes_checked = 0usize;
    let mut mismatches = Vec::new();
    let mut avoid_hits = Vec::new();

    for rel in &files {
        let is_md = rel
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if !is_md {
            continue;
        }
        let slash = to_slash(rel);
        let lower_slash = slash.to_ascii_lowercase();
        if avoid_path_norm.as_deref() == Some(slash.as_str())
            || lower_slash.starts_with("templates/")
            || lower_slash.starts_with("archive/")
        {
            continue;
        }

        let full = root.join(rel);
        let text = fs::read_to_string(&full).map_err(|e| Error::io(&full, e))?;
        let base_dir = rel.parent().unwrap_or_else(|| Path::new(""));

        for (idx, line) in text.lines().enumerate() {
            let line_no = idx + 1;

            let lower_line = line.to_lowercase();
            for term in &avoid_terms {
                if lower_line.contains(&term.to_lowercase()) {
                    avoid_hits.push(AvoidHit {
                        file: slash.clone(),
                        line: line_no,
                        term: term.clone(),
                    });
                }
            }

            // Quote-against-source verification on blockquotes.
            let trimmed = line.trim_start();
            if !trimmed.starts_with('>') {
                continue;
            }
            if let Some((quote, target)) = parse_cited_blockquote(trimmed) {
                quotes_checked += 1;
                let Some(normalized) = links::resolve_markdown(root, base_dir, &target)
                    .filter(|p| root.join(p).is_file() && !p.eq_ignore_ascii_case(&slash))
                else {
                    mismatches.push(QuoteMismatch {
                        file: slash.clone(),
                        line: line_no,
                        source: target,
                        quote_preview: preview(&quote),
                        reason: "expected a separate source file in the project".to_string(),
                    });
                    continue;
                };
                let source_disk = root.join(&normalized);

                let source = match source_cache.get(&source_disk) {
                    Some(cached) => cached,
                    None => {
                        let raw = fs::read_to_string(&source_disk)
                            .map_err(|e| Error::io(&source_disk, e))?;
                        source_cache.insert(source_disk.clone(), raw);
                        &source_cache[&source_disk]
                    }
                };

                if quote.trim().is_empty() || !source.contains(&quote) {
                    mismatches.push(QuoteMismatch {
                        file: slash.clone(),
                        line: line_no,
                        source: normalized,
                        quote_preview: preview(&quote),
                        reason: "quote text not found verbatim in source".to_string(),
                    });
                }
            }
        }
    }

    Ok(QuoteReport {
        quotes_checked,
        mismatches,
        avoid_hits,
    })
}

fn load_avoid_terms(root: &Path, explicit: Option<&Path>) -> Result<Vec<String>> {
    let path = match explicit {
        Some(p) => {
            if !p.is_file() {
                return Err(Error::NotFound(p.to_path_buf()));
            }
            p.to_path_buf()
        }
        None => {
            let default = root.join("Reference").join("avoid-terms.txt");
            if !default.is_file() {
                return Ok(Vec::new());
            }
            default
        }
    };

    let raw = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    let terms = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(ToString::to_string)
        .collect();
    Ok(terms)
}

fn resolve_avoid_rel(root: &Path, explicit: Option<&Path>) -> Option<String> {
    let p = explicit?;
    let norm_root = crate::fsutil::normalized_path(root).ok()?;
    let norm_p = crate::fsutil::normalized_path(p).ok()?;
    norm_p.strip_prefix(&norm_root).ok().map(to_slash)
}

/// Extract `("quoted text", "relative/source.md")` from a Markdown blockquote line.
fn parse_cited_blockquote(line: &str) -> Option<(String, String)> {
    let body = line.trim_start_matches('>').trim();
    // Accept straight or curly double quotes around the passage.
    let (before, citation) = body.rsplit_once('[')?;
    let first = before.find(['"', '“'])?;
    let open = before[first..].chars().next()?;
    let rest = &before[first + open.len_utf8()..];
    let end = rest.rfind(if open == '“' { '”' } else { '"' })?;
    let quote = rest[..end].to_string();

    // Look for a relative Markdown link `[label](target)` after the closing quote.
    let target = links::extract_markdown_links(&format!("[{citation}"))
        .into_iter()
        .next()?;

    let lower = target.to_ascii_lowercase();
    if target.is_empty()
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || target.starts_with('#')
    {
        return None;
    }

    Some((quote, target))
}

fn preview(text: &str) -> String {
    let mut chars = text.chars();
    let clipped: String = chars.by_ref().take(60).collect();
    if chars.next().is_some() {
        format!("{clipped}...")
    } else {
        clipped
    }
}
