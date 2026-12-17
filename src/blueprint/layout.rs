// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Project folder scaffolding and non-destructive tree audits.

use super::{Error, Result, collect_files, first_heading, links, to_slash};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Human-centered folder layouts supported by Veebzy blueprints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum LayoutKind {
    Workflow,
    Records,
    ResearchBase,
    TeamMap,
    CodebaseMap,
}

impl LayoutKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Workflow => "Workflow",
            Self::Records => "Records",
            Self::ResearchBase => "Research Base",
            Self::TeamMap => "Team Map",
            Self::CodebaseMap => "Codebase Map",
        }
    }
}

/// Planned file or directory entry produced by `plan_scaffold`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedEntry {
    pub rel_path: PathBuf,
    pub content: Option<String>,
}

/// Plan the minimal folder and starter files for a new project blueprint.
pub fn plan_scaffold(kind: LayoutKind, project_name: &str) -> Vec<PlannedEntry> {
    let display_name = if project_name.trim().is_empty() {
        "My Project"
    } else {
        project_name.trim()
    };

    let mut entries = Vec::new();
    push_file(
        &mut entries,
        "README.md",
        render_project_readme(display_name, kind),
    );
    push_file(
        &mut entries,
        "BLUEPRINT.md",
        render_blueprint_doc(display_name, kind),
    );
    push_file(
        &mut entries,
        "Reference/README.md",
        format!(
            "# Reference\n\nStable rules, style guides, schemas, and examples for **{display_name}**.\n\nKeep files here stable across runs. Put run-specific drafts in working folders.\n"
        ),
    );
    push_file(
        &mut entries,
        "Templates/README.md",
        format!(
            "# Templates\n\nCopy a starter from this folder whenever you create a new run, step, or note for **{display_name}**.\n"
        ),
    );
    push_dir(&mut entries, "Archive");

    match kind {
        LayoutKind::Workflow => {
            push_file(&mut entries, "Templates/step.md", STEP_TEMPLATE.to_string());
            push_file(
                &mut entries,
                "Templates/review.md",
                REVIEW_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Steps/01-gather/STEP.md",
                render_step(
                    "01 Gather",
                    "Collect the raw inputs and facts needed for this run.",
                    "- Working: add this run's source files here\n- Reference: `../../Reference/README.md`",
                    "`Output/notes.md`",
                    "Confirm all required inputs are present and accurate before drafting.",
                ),
            );
            push_dir(&mut entries, "Steps/01-gather/Output");
            push_file(
                &mut entries,
                "Steps/02-draft/STEP.md",
                render_step(
                    "02 Draft",
                    "Turn the gathered notes from Step 01 (`notes.md`) into the deliverable.",
                    "- Working: `../01-gather/Output/`\n- Reference: `../../Reference/README.md`",
                    "`Output/deliverable.md`",
                    "Owner reviews the deliverable for accuracy, voice, and completeness.",
                ),
            );
            push_dir(&mut entries, "Steps/02-draft/Output");
        }
        LayoutKind::Records => {
            push_file(
                &mut entries,
                "Templates/record.md",
                RECORD_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Records/README.md",
                "# Records\n\nOne file (or subfolder) per item, copied from [Templates/record.md](../Templates/record.md).\n\nKeep each record's current status on its frontmatter `status:` line.\n".to_string(),
            );
        }
        LayoutKind::ResearchBase => {
            push_file(
                &mut entries,
                "Templates/source-note.md",
                SOURCE_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Templates/topic-note.md",
                TOPIC_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Templates/claim-note.md",
                CLAIM_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Reference/avoid-terms.txt",
                "# Add one phrase per line that should never appear in finished claims or scripts.\n".to_string(),
            );
            push_dir(&mut entries, "Sources");
            push_dir(&mut entries, "Topics");
            push_dir(&mut entries, "Claims");
            push_file(
                &mut entries,
                "Steps/01-ingest/STEP.md",
                render_step(
                    "01 Ingest",
                    "Summarize each raw transcript, interview, or document into `Sources/`.",
                    "- Working: raw source files added for this pass\n- Reference: `../../Templates/source-note.md`",
                    "One note per source under `../../Sources/`",
                    "Every source note links back to the original file and records date and speaker.",
                ),
            );
            push_dir(&mut entries, "Steps/01-ingest/Output");
            push_file(
                &mut entries,
                "Steps/02-verify/STEP.md",
                render_step(
                    "02 Verify Claims",
                    "Extract durable topics and quote-backed claims, then verify quotes against sources.",
                    "- Working: notes in `../../Sources/`\n- Reference: `../../Templates/claim-note.md`, `../../Reference/avoid-terms.txt`",
                    "Verified notes under `../../Topics/` and `../../Claims/`",
                    "Run `veebzy blueprint quotes .` and confirm zero quote mismatches or avoid-term hits.",
                ),
            );
            push_dir(&mut entries, "Steps/02-verify/Output");
        }
        LayoutKind::TeamMap => {
            push_file(
                &mut entries,
                "Templates/team-node.md",
                TEAM_NODE_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Teams/README.md",
                "# Teams\n\nOne note per team or role, listing what it `uses:` and `delivers:`.\n"
                    .to_string(),
            );
            push_file(
                &mut entries,
                "Processes/README.md",
                "# Processes\n\nOne note per recurring process, linking to the teams and data it touches.\n".to_string(),
            );
            push_file(
                &mut entries,
                "Data/README.md",
                "# Data\n\nOne note per shared data store, sheet, or system of record.\n"
                    .to_string(),
            );
        }
        LayoutKind::CodebaseMap => {
            push_file(
                &mut entries,
                "Templates/codebase-part.md",
                PART_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Templates/codebase-flow.md",
                FLOW_TEMPLATE.to_string(),
            );
            push_file(
                &mut entries,
                "Parts/README.md",
                "# Parts\n\nOne note per major module, service, or data store. Mirror critical services in `veebzy register` for live impact checks.\n".to_string(),
            );
            push_file(
                &mut entries,
                "Flows/README.md",
                "# Flows\n\nOne note per end-to-end user or data flow, linking every part it crosses.\n".to_string(),
            );
            push_file(
                &mut entries,
                "Steps/01-inventory/STEP.md",
                render_step(
                    "01 Inventory",
                    "List every major component and entry point in the target codebase.",
                    "- Working: target repository files\n- Reference: `../../Templates/codebase-part.md`",
                    "Component notes under `../../Parts/`",
                    "Every top-level module or service has a note with real file paths.",
                ),
            );
            push_dir(&mut entries, "Steps/01-inventory/Output");
            push_file(
                &mut entries,
                "Steps/02-map-flows/STEP.md",
                render_step(
                    "02 Map Flows",
                    "Trace key workflows across parts and export the dependency graph.",
                    "- Working: notes in `../../Parts/`\n- Reference: `../../Templates/codebase-flow.md`",
                    "Flow notes under `../../Flows/` and `Output/graph.json`",
                    "Run `veebzy blueprint links . --graph Steps/02-map-flows/Output/graph.json` and review impact paths.",
                ),
            );
            push_dir(&mut entries, "Steps/02-map-flows/Output");
        }
    }

    entries
}

fn push_dir(entries: &mut Vec<PlannedEntry>, path: &str) {
    entries.push(PlannedEntry {
        rel_path: PathBuf::from(path),
        content: None,
    });
}

fn push_file(entries: &mut Vec<PlannedEntry>, path: &str, body: String) {
    entries.push(PlannedEntry {
        rel_path: PathBuf::from(path),
        content: Some(body),
    });
}

/// Write a planned scaffold to `dest`. Never overwrites existing files.
pub fn apply_scaffold(dest: &Path, kind: LayoutKind, project_name: &str) -> Result<Vec<PathBuf>> {
    let plan = plan_scaffold(kind, project_name);
    if dest.is_dir() {
        let targets: Vec<_> = plan
            .iter()
            .map(|e| e.rel_path.to_str().expect("static layout path"))
            .collect();
        let collisions = find_rename_collisions(dest, &targets)?;
        if !collisions.is_empty() {
            return Err(Error::InvalidArgument(collisions.join("\n")));
        }
    }
    for entry in &plan {
        let full = dest.join(&entry.rel_path);
        for path in full.ancestors().take_while(|p| p.starts_with(dest)) {
            match path.symlink_metadata() {
                Ok(meta)
                    if crate::fsutil::is_link(path).unwrap_or(true)
                        || !meta.is_dir()
                        || (path == full && entry.content.is_some()) =>
                {
                    return Err(Error::AlreadyExists(path.to_path_buf()));
                }
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Error::io(path, e));
                }
                _ => {}
            }
        }
    }

    fs::create_dir_all(dest).map_err(|e| Error::io(dest, e))?;
    let mut created = Vec::new();
    for entry in plan {
        let full = dest.join(&entry.rel_path);
        match entry.content {
            None => {
                fs::create_dir_all(&full).map_err(|e| Error::io(&full, e))?;
            }
            Some(body) => {
                if let Some(parent) = full.parent() {
                    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
                }
                fs::File::create_new(&full)
                    .and_then(|mut f| f.write_all(body.as_bytes()))
                    .map_err(|e| Error::io(&full, e))?;
                created.push(entry.rel_path);
            }
        }
    }
    Ok(created)
}

/// Suggested role for a file found during an existing-folder audit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRole {
    Routing,
    StepContract,
    Reference,
    Working,
    Archive,
    Asset,
}

impl FileRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Routing => "routing",
            Self::StepContract => "step-contract",
            Self::Reference => "reference",
            Self::Working => "working",
            Self::Archive => "archive",
            Self::Asset => "asset",
        }
    }
}

/// One audited file with its inferred role and incoming internal referrers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditedFile {
    pub rel_path: String,
    pub role: FileRole,
    pub bytes: u64,
    pub title: Option<String>,
    pub referenced_by: Vec<String>,
}

/// Non-destructive inventory of an existing folder prior to reorganization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub files: Vec<AuditedFile>,
    /// Case-folded collisions that could overwrite files on Windows/macOS during a rename.
    pub case_collisions: Vec<(String, Vec<String>)>,
}

/// Inspect an existing folder tree without moving or modifying any file.
pub fn audit_tree(root: &Path) -> Result<AuditReport> {
    let rel_files = collect_files(root)?;
    let inbound = links::collect_inbound_references(root)?;

    let mut case_buckets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut files = Vec::with_capacity(rel_files.len());

    for rel in &rel_files {
        let full = root.join(rel);
        let slash = to_slash(rel);
        case_buckets
            .entry(slash.to_lowercase())
            .or_default()
            .push(slash.clone());

        let meta = fs::metadata(&full).map_err(|e| Error::io(&full, e))?;
        let is_md = rel
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));

        let title = if is_md {
            first_heading(&fs::read_to_string(&full).map_err(|e| Error::io(&full, e))?)
        } else {
            None
        };

        let role = classify_file(&slash, is_md);
        let mut refs: Vec<String> = inbound
            .get(&slash)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect();
        refs.sort();

        files.push(AuditedFile {
            rel_path: slash,
            role,
            bytes: meta.len(),
            title,
            referenced_by: refs,
        });
    }

    let case_collisions = case_buckets
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .collect();

    Ok(AuditReport {
        files,
        case_collisions,
    })
}

/// Check whether a list of proposed destination paths contains case-insensitive collisions
/// against each other or against existing files on disk.
pub fn find_rename_collisions(root: &Path, proposed_targets: &[&str]) -> Result<Vec<String>> {
    let existing = collect_files(root)?;
    let mut existing_lower: BTreeMap<String, String> = BTreeMap::new();
    for rel in existing {
        let s = to_slash(&rel);
        existing_lower.insert(s.to_lowercase(), s);
    }

    let mut seen_proposed: BTreeSet<String> = BTreeSet::new();
    let mut collisions = Vec::new();

    for target in proposed_targets {
        let normalized = target.replace('\\', "/");
        let lower = normalized.to_lowercase();
        if !seen_proposed.insert(lower.clone()) {
            collisions.push(format!("duplicate target (case-insensitive): {normalized}"));
            continue;
        }
        if let Some(existing_path) = existing_lower.get(&lower)
            && existing_path != &normalized
        {
            collisions.push(format!(
                "case collision: proposed '{normalized}' collides with existing '{existing_path}'"
            ));
        }
    }
    Ok(collisions)
}

fn classify_file(slash_path: &str, is_md: bool) -> FileRole {
    let lower = slash_path.to_ascii_lowercase();
    let file_name = lower.rsplit('/').next().unwrap_or(&lower);

    if lower.starts_with("archive/")
        || lower.contains("/archive/")
        || lower.starts_with("_archive/")
    {
        return FileRole::Archive;
    }
    if matches!(file_name, "blueprint.md" | "index.md")
        || super::ENTRY_FILES
            .iter()
            .any(|name| name.eq_ignore_ascii_case(file_name))
    {
        return FileRole::Routing;
    }
    if matches!(file_name, "step.md" | "review.md" | "context.md") {
        return FileRole::StepContract;
    }
    if lower.starts_with("reference/")
        || lower.starts_with("templates/")
        || lower.starts_with("setup/")
        || lower.starts_with("_shared/")
        || lower.starts_with("_templates/")
    {
        return FileRole::Reference;
    }
    if is_md || lower.ends_with(".txt") || lower.ends_with(".csv") || lower.ends_with(".json") {
        FileRole::Working
    } else {
        FileRole::Asset
    }
}

fn render_project_readme(name: &str, kind: LayoutKind) -> String {
    let layout_label = kind.title();
    let start_line = match kind {
        LayoutKind::Workflow => {
            "- Start a run in [Steps/01-gather/STEP.md](Steps/01-gather/STEP.md)."
        }
        LayoutKind::Records => {
            "- Add or update an entry in [Records/README.md](Records/README.md)."
        }
        LayoutKind::ResearchBase => {
            "- Ingest a new source in [Steps/01-ingest/STEP.md](Steps/01-ingest/STEP.md)."
        }
        LayoutKind::TeamMap => {
            "- Update teams in [Teams/README.md](Teams/README.md) or processes in [Processes/README.md](Processes/README.md)."
        }
        LayoutKind::CodebaseMap => {
            "- Inventory modules in [Steps/01-inventory/STEP.md](Steps/01-inventory/STEP.md)."
        }
    };

    format!(
        "# {name}\n\n\
         Layout: **{layout_label}**\n\n\
         ## Where things live\n\n\
         - [BLUEPRINT.md](BLUEPRINT.md) — Folder layout, rules, and review gates.\n\
         - [Reference/README.md](Reference/README.md) — Stable rules, style guides, and schemas.\n\
         - [Templates/README.md](Templates/README.md) — Starter files to copy for new work.\n\
         {start_line}\n\n\
         ## Quick checks\n\n\
         - Verify links and step contracts: `veebzy blueprint check .`\n\
         - Preview the optional folder index: `veebzy blueprint index .`\n\
         - Follow the project's existing ownership, review and handoff process.\n"
    )
}

fn render_blueprint_doc(name: &str, kind: LayoutKind) -> String {
    let layout_label = kind.title();
    format!(
        "# {name} Blueprint\n\n\
         Layout: **{layout_label}**\n\n\
         ## Purpose\n\n\
         Describe the repeating unit of work and what finished output leaves this folder.\n\n\
         ## Rules\n\n\
         1. Keep `README.md` short (under ~60 lines) so any person or agent can orient in one read.\n\
         2. Keep stable rules in `Reference/` and per-run artifacts in `Output/` or dedicated folders.\n\
         3. Never advance past a step until its `REVIEW.md` says `Status: pass` (or the owner approves).\n\
         4. Store every fact in one place and link to it with relative paths.\n\
         5. Run `veebzy blueprint check .` after structural changes.\n"
    )
}

fn render_step(title: &str, job: &str, inputs: &str, output: &str, review: &str) -> String {
    format!(
        "# Step {title}\n\n\
         ## Inputs\n\n\
         {inputs}\n\n\
         ## Job\n\n\
         {job}\n\n\
         ## Output\n\n\
         - Write to {output}\n\n\
         ## Review\n\n\
         - {review}\n\
         - Record the outcome in `REVIEW.md` beside this step (`Status: pass` or `Status: fail — <reason>`).\n"
    )
}

macro_rules! template {
    ($file:literal) => {
        include_str!(concat!(
            "../../assets/skills/project-blueprint/templates/",
            $file
        ))
    };
}
const STEP_TEMPLATE: &str = template!("step.md");
const REVIEW_TEMPLATE: &str = template!("review.md");
const RECORD_TEMPLATE: &str = template!("record.md");
const SOURCE_TEMPLATE: &str = template!("source-note.md");
const TOPIC_TEMPLATE: &str = template!("topic-note.md");
const CLAIM_TEMPLATE: &str = template!("claim-note.md");
const TEAM_NODE_TEMPLATE: &str = template!("team-node.md");
const PART_TEMPLATE: &str = template!("codebase-part.md");
const FLOW_TEMPLATE: &str = template!("codebase-flow.md");
