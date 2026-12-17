// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Cold-start "fresh-eyes check" validating that a new person or agent can orient,
//! run any step within a sane context budget, and read status directly from disk.

use super::{Error, Result, links, to_slash};
use std::{fs, path::Path};

/// Maximum recommended lines for the project root `README.md` routing file.
pub const MAX_ROUTING_LINES: usize = 60;
/// Approximate token ceiling per step contract (`STEP.md` + referenced inputs).
pub const MAX_STEP_TOKENS: usize = 8_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepStatus {
    pub step_dir: String,
    pub review_state: String,
    pub estimated_tokens: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkReport {
    pub entry: Option<&'static str>,
    pub findings: Vec<Finding>,
    pub steps: Vec<StepStatus>,
    pub links_checked: usize,
    pub broken_links: usize,
}

impl WalkReport {
    pub fn has_errors(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Error)
    }
}

/// Run the fresh-eyes validation pass on a project folder.
pub fn check_project(root: &Path) -> Result<WalkReport> {
    if !root.exists() {
        return Err(Error::NotFound(root.to_path_buf()));
    }

    let mut findings = Vec::new();
    let mut steps = Vec::new();

    // Every scaffold supplies BLUEPRINT.md. A folder named Steps alone is not an opt-in.
    let blueprint = root
        .join("BLUEPRINT.md")
        .symlink_metadata()
        .is_ok_and(|m| m.is_file());
    let candidates: &[&str] = if blueprint {
        &["README.md"]
    } else {
        &super::ENTRY_FILES
    };
    let mut entry = None;
    for &name in candidates {
        let path = root.join(name);
        if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            continue;
        }
        let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
        if text.trim_start_matches('\u{feff}').trim().is_empty() {
            continue;
        }
        entry = Some(name);
        let line_count = text.lines().count();
        if blueprint && line_count > MAX_ROUTING_LINES {
            findings.push(Finding {
                severity: Severity::Warning,
                path: "README.md".to_string(),
                message: format!(
                    "README.md is {line_count} lines (recommended <= {MAX_ROUTING_LINES}); move detail into Reference/ or BLUEPRINT.md"
                ),
            });
        }
        break;
    }
    if entry.is_none() {
        findings.push(Finding {
            severity: Severity::Error,
            path: ".".to_string(),
            message: format!(
                "expected a nonempty root entry file: {}",
                candidates.join(", ")
            ),
        });
    }

    let link_report = links::check_links(root)?;
    let steps_dir = root.join("Steps");
    if steps_dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        let mut entries: Vec<_> = fs::read_dir(&steps_dir)
            .map_err(|e| Error::io(&steps_dir, e))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| Error::io(&steps_dir, e))?;
        entries.sort_by_key(|e| e.file_name());

        for entry in entries {
            let path = entry.path();
            if !entry.file_type().map_err(|e| Error::io(&path, e))?.is_dir() {
                continue;
            }
            let rel_step = to_slash(path.strip_prefix(root).unwrap_or(&path));
            let step_file = path.join("STEP.md");
            if !step_file.symlink_metadata().is_ok_and(|m| m.is_file()) {
                if !blueprint {
                    continue;
                }
                findings.push(Finding {
                    severity: Severity::Error,
                    path: rel_step.clone(),
                    message: "step folder is missing STEP.md contract".to_string(),
                });
                continue;
            }

            let step_text = fs::read_to_string(&step_file).map_err(|e| Error::io(&step_file, e))?;
            for required in ["## Inputs", "## Job", "## Output", "## Review"] {
                if !has_heading(&step_text, required) {
                    findings.push(Finding {
                        severity: Severity::Error,
                        path: format!("{rel_step}/STEP.md"),
                        message: format!("missing required section '{required}'"),
                    });
                }
            }

            let review_state =
                read_review_state(&path.join("REVIEW.md"), &rel_step, &mut findings)?;
            let contract = format!("{rel_step}/STEP.md");
            let mut bytes = step_text.len() as u64;
            for edge in &link_report.edges {
                if edge.from == contract && edge.relationship == "reads" {
                    let input = root.join(&edge.to);
                    let meta = fs::metadata(&input).map_err(|e| Error::io(&input, e))?;
                    if meta.is_file() {
                        bytes = bytes.saturating_add(meta.len());
                    } else if meta.is_dir() {
                        for rel in super::collect_files(&input)? {
                            if let Ok(m) = fs::metadata(input.join(rel))
                                && m.is_file()
                            {
                                bytes = bytes.saturating_add(m.len());
                            }
                        }
                    }
                }
            }
            let est_tokens = bytes.div_ceil(4) as usize;
            if est_tokens > MAX_STEP_TOKENS {
                findings.push(Finding {
                    severity: Severity::Warning,
                    path: format!("{rel_step}/STEP.md"),
                    message: format!(
                        "estimated context load is ~{est_tokens} tokens (recommended <= {MAX_STEP_TOKENS}); split the step or narrow its inputs"
                    ),
                });
            }

            steps.push(StepStatus {
                step_dir: rel_step,
                review_state,
                estimated_tokens: est_tokens,
            });
        }
    }

    for broken in &link_report.broken {
        findings.push(Finding {
            severity: Severity::Error,
            path: format!("{}:{}", broken.source_file, broken.line),
            message: format!("broken {} '{}'", broken.kind, broken.target),
        });
    }

    Ok(WalkReport {
        entry,
        findings,
        steps,
        links_checked: link_report.links_checked,
        broken_links: link_report.broken.len(),
    })
}

fn has_heading(text: &str, heading: &str) -> bool {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence && trimmed.eq_ignore_ascii_case(heading) {
            return true;
        }
    }
    false
}

fn read_review_state(
    review_path: &Path,
    rel_step: &str,
    findings: &mut Vec<Finding>,
) -> Result<String> {
    if !review_path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Ok("pending".to_string());
    }
    let text = fs::read_to_string(review_path).map_err(|e| Error::io(review_path, e))?;
    let first = text
        .strip_prefix('\u{feff}')
        .unwrap_or(&text)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let lower = first.to_ascii_lowercase();

    let verdict = lower
        .strip_prefix("status:")
        .unwrap_or(&lower)
        .split_whitespace()
        .next();
    if verdict == Some("pending") {
        Ok("pending".to_string())
    } else if verdict == Some("pass") {
        Ok("pass".to_string())
    } else if verdict == Some("fail") {
        findings.push(Finding {
            severity: Severity::Error,
            path: format!("{rel_step}/REVIEW.md"),
            message: format!("review gate failed: {first}"),
        });
        Ok(format!("fail ({first})"))
    } else {
        findings.push(Finding {
            severity: Severity::Warning,
            path: format!("{rel_step}/REVIEW.md"),
            message: "REVIEW.md first line should start with 'Status: pass' or 'Status: fail'"
                .to_string(),
        });
        Ok("unknown".to_string())
    }
}
