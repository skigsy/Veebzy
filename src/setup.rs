// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use anyhow::bail;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    env,
    io::{self, Write},
};

pub mod update;

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    attached: bool,
    name: String,
    level: String,
    projects: String,
    modules: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    storage: Vec<storage::Part>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automation: Option<automation::Policy>,
    pub sources: Vec<PathBuf>,
    pub retrieval: Option<Adapter>,
    #[serde(default)]
    pub work: work::Backend,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Adapter {
    pub command: Vec<String>,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            attached: false,
            name: "Veebzy".into(),
            level: "solo".into(),
            projects: "Projects".into(),
            modules: vec![],
            storage: vec![],
            apps: vec![],
            automation: None,
            sources: vec![],
            retrieval: None,
            work: work::Backend::default(),
        }
    }
}
#[derive(Deserialize)]
struct Pack {
    id: String,
    purpose: String,
    steps: Vec<String>,
}
fn packs() -> Result<Vec<Pack>> {
    Ok(serde_json::from_str(include_str!(
        "../assets/catalog.json"
    ))?)
}
pub fn catalog() -> Result<()> {
    for p in packs()? {
        println!("{:14} {}", p.id, p.purpose)
    }
    Ok(())
}

pub fn inspect(folder: Option<&Path>) -> Result<()> {
    println!(
        "{} / {} · {} logical CPUs",
        env::consts::OS,
        env::consts::ARCH,
        std::thread::available_parallelism()?
    );
    for tool in [
        "git", "cargo", "rustc", "node", "python", "codex", "claude", "gemini", "copilot",
        "cursor", "docker",
    ] {
        let found = harness::on_path(tool);
        println!("{tool}  {}", if found { "found" } else { "not on PATH" });
    }
    if let Some(dir) = folder {
        ensure!(dir.is_dir(), "expected an approved project directory");
        let mut count = 0;
        let mut projects = 0;
        for entry in fs::read_dir(dir)?.take(500) {
            let entry = entry?;
            if !entry.file_type()?.is_dir() || entry.file_name().to_string_lossy().starts_with('.')
            {
                continue;
            }
            count += 1;
            if MARKERS.iter().any(|f| entry.path().join(f).exists()) {
                projects += 1
            }
        }
        println!(
            "{count} folders, {projects} project markers among the first 500 entries. No documents opened."
        );
        if projects > 4 {
            println!("Consider team for shared changes, or operations for connected services.")
        }
    }
    Ok(())
}
pub fn ask(label: &str, default: &str) -> Result<String> {
    print!("{label} [{default}] ");
    io::stdout().flush()?;
    let mut line = String::new();
    ensure!(
        io::stdin().read_line(&mut line)? > 0,
        "input closed before setup"
    );
    Ok(if line.trim().is_empty() {
        default.into()
    } else {
        line.trim().into()
    })
}

fn review_backup() -> Result<()> {
    let originals = ask(
        "What could you not recreate? Include projects stored elsewhere",
        "projects, handoffs, settings and instructions",
    )?;
    let existing = ask(
        "What already backs this up on another device or with a provider?",
        "none",
    )?;
    if existing.eq_ignore_ascii_case("none") {
        let target = ask(
            "Where could an independent copy live? Name a disk or provider",
            "none",
        )?;
        if target.eq_ignore_ascii_case("none") {
            println!(
                "No independent backup yet. Another folder on the same disk is not protection against disk loss."
            );
        } else {
            println!(
                "Proposed destination for {originals}: {target}. Nothing has been copied or verified."
            );
        }
    } else {
        let last = ask("When did you last restore a sample?", "unknown")?;
        println!(
            "Keep {existing}. Check coverage for {originals} against the restore record ({last}). Only address missing items. Veebzy has not verified this copy."
        );
    }
    let backup = packs()?
        .into_iter()
        .find(|p| p.id == "backup")
        .context("missing backup guide")?;
    for step in backup.steps {
        println!("- {step}");
    }
    Ok(())
}

pub fn guide(base: &Path) -> Result<()> {
    println!(
        "What does a fresh agent need help with?\n\
         nothing   - the current result, evidence and next step are easy to find\n\
         decision  - agents use the wrong version of a result\n\
         links     - references may have broken after a move\n\
         backup    - review existing protection without creating a workspace\n\
         workspace - start from scratch or coordinate work across agents"
    );
    match ask("Choose the closest answer", "workspace")?
        .to_ascii_lowercase()
        .as_str()
    {
        "nothing" => {
            println!("No changes needed. Keep your existing workflow.");
            return Ok(());
        }
        "decision" => {
            let source = ask("Where is approval recorded?", "")?;
            ensure!(
                !source.is_empty(),
                "identify the approval source with its owner first"
            );
            println!(
                "Suggested sentence for your existing project instructions (nothing written):\n\
                 When resuming, follow the approval in {source} to the current result, its inputs and the next step rather than choosing the newest file.\n\
                 Ask a fresh agent to identify the result and cite the decision."
            );
            return Ok(());
        }
        "links" => {
            let folder = ask("Folder approved for a recursive Markdown check", "")?;
            ensure!(!folder.is_empty(), "specify an approved folder");
            return blueprint::Command::Links {
                dir: folder.into(),
                graph: None,
            }
            .run(base, None);
        }
        "backup" => return review_backup(),
        "workspace" => (),
        _ => bail!("choose nothing, decision, links, backup or workspace"),
    }
    println!(
        "Veebzy is a maintained foundation. Setup starts here; fit it to your tools, workflow and approval rules with your agent. If another tool owns claims, connect it before claiming work."
    );
    inspect(None)?;
    let name = ask(
        "What would you like to call your workspace? The default is Veebzy. Would you like to rename it?",
        "Veebzy",
    )?;
    let dest = PathBuf::from(ask("New local workspace path", &name)?);
    let src = ask(
        "Existing folder to inspect and list for later indexing by run-checks? Blank skips",
        "",
    )?;
    let mut sources = vec![];
    if !src.is_empty() {
        inspect(Some(Path::new(&src)))?;
        sources.push(PathBuf::from(src));
    }
    let level = ask(
        "How do you work? solo, team (parallel projects) or operations (connected services)",
        "solo",
    )?
    .to_ascii_lowercase();
    let projects = ask("Folder for new projects", "Projects")?;
    catalog()?;
    let chosen = ask(
        "Optional packs (checklists only), comma separated. Clear with none",
        recommend(&level),
    )?;
    let modules = if chosen.eq_ignore_ascii_case("none") {
        vec![]
    } else {
        chosen
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let apps = automation::choices(
        "What apps do you use? Codex, T3 Code, Orca, Claude Code, or your own names (comma separated)",
    )?;
    let automation = automation::guide(&apps)?;
    let mut plan = Plan {
        name,
        level,
        projects,
        modules,
        sources,
        apps,
        automation,
        ..Default::default()
    };
    install(&dest, plan.clone(), false, true)?;
    let mut confirm = ask(
        "Create this workspace? Type yes for this plan, or storage to review backups and choose separate folders first",
        "no",
    )?;
    if confirm.eq_ignore_ascii_case("storage") {
        review_backup()?;
        let chosen = ask(
            "Keep your layout with none, or choose sibling folders: cache (rebuildable), archive (originals), staging (temporary snapshots). Comma separated",
            "none",
        )?;
        if !chosen.eq_ignore_ascii_case("none") {
            for part in chosen.split(',') {
                plan.storage.push(
                    <storage::Part as clap::ValueEnum>::from_str(part.trim(), true)
                        .map_err(anyhow::Error::msg)?,
                );
            }
            install(&dest, plan.clone(), false, true)?;
        }
        confirm = ask("Create this workspace as shown? Type yes to proceed", "no")?;
    }
    if matches!(confirm.to_ascii_lowercase().as_str(), "y" | "yes") {
        install(&dest, plan, true, false)?
    } else {
        println!("Setup cancelled.");
    }
    Ok(())
}
pub fn init(root: &Path, storage: Vec<storage::Part>, apply: bool, preview: bool) -> Result<()> {
    use std::io::IsTerminal;
    let root = &std::path::absolute(root)?;
    let existing = root.try_exists()?;
    ensure!(
        !existing || storage.is_empty(),
        "--storage requires a new workspace. Keep the existing layout and backup process."
    );
    let label = root
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| valid_label(s))
        .unwrap_or("Veebzy");
    let plan = Plan {
        name: label.into(),
        storage,
        ..Plan::default()
    };
    let mut maps = vec![];
    let mut projects = vec![];
    if existing {
        attach(root, false, true)?;
        let folder = root.join("Projects");
        projects = scan(if folder.is_dir() { &folder } else { root })?;
        let mut candidates = vec![root.join("registry.json")];
        for item in fs::read_dir(root)? {
            let item = item?;
            if item.file_type()?.is_dir()
                && !item.file_name().to_string_lossy().starts_with('.')
                && item.file_name() != "node_modules"
                && !item.path().join("CACHEDIR.TAG").exists()
            {
                candidates.push(item.path().join("registry.json"));
            }
        }
        candidates.sort();
        for file in candidates {
            if !file.is_file() || fsutil::is_link(&file).unwrap_or(true) {
                continue;
            }
            match graph::parse(&file) {
                Ok(g) => {
                    let (nodes, edges) = g.counts();
                    println!(
                        "Import {}: {nodes} components, {edges} connections",
                        file.display()
                    );
                    maps.push(file);
                }
                Err(e) => println!("Skip incompatible {}: {e}", file.display()),
            }
        }
    } else {
        install(root, plan.clone(), false, true)?;
    }
    let mut names = HashSet::new();
    for dir in &projects {
        let name = dir.file_name().unwrap().to_string_lossy();
        ensure!(
            valid_label(&name),
            "invalid project folder name {name}. Attach and adopt individually with --name"
        );
        ensure!(
            names.insert(name.to_lowercase()),
            "ambiguous project {name}. Attach and adopt individually with --name"
        );
        println!("Adopt and index {} (owner: me)", dir.display());
    }
    println!(
        "{} projects, {} graphs. Detected harnesses: {}. No harness sync, checks or scheduling.",
        projects.len(),
        maps.len(),
        harness::detect(root).join(", ")
    );
    if preview
        || (!apply
            && (!io::stdin().is_terminal()
                || !matches!(
                    ask("Apply this plan? Type yes", "no")?
                        .to_ascii_lowercase()
                        .as_str(),
                    "y" | "yes"
                )))
    {
        println!("Preview only. Repeat with --apply to confirm.");
        return Ok(());
    }
    if existing {
        attach(root, true, false)?;
    } else {
        install(root, plan, true, false)?;
    }
    let mut db = connect(&root.join(DB), false)?;
    if !projects.is_empty() || !maps.is_empty() {
        let result = onboard(root, &mut db, projects, maps);
        graph::refresh(root, &mut db, result)?;
    }
    brief(root, &mut db)
}
fn onboard(
    root: &Path,
    db: &mut Connection,
    projects: Vec<PathBuf>,
    maps: Vec<PathBuf>,
) -> Result<()> {
    for path in projects {
        adopt(
            root,
            db,
            Adopt {
                path: Some(path),
                owner: Some("me".into()),
                scan: None,
                name: None,
                recovery: "No restore plan recorded yet. Ask the owner.".into(),
                minutes: 1440,
                check_cmd: None,
                apply: true,
            },
        )?;
    }
    for file in maps {
        graph::import(db, &file, true, false, None)?;
    }
    Ok(())
}
fn recommend(level: &str) -> &'static str {
    match level {
        "operations" => "monitoring,routines,backup,recovery,alerts,review",
        "team" => "backup,review",
        _ => "none",
    }
}
fn valid_label(s: &str) -> bool {
    let base = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    !s.is_empty()
        && s.len() <= 80
        && s.trim() == s
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c))
        && !matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.ends_with(|c: char| c.is_ascii_digit()))
}
pub fn binary() -> String {
    format!(".veebzy/bin/veebzy{}", env::consts::EXE_SUFFIX)
}
fn put(root: &Path, file: &str, body: &str) -> Result<()> {
    let target = root.join(file);
    fs::create_dir_all(target.parent().unwrap())?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?
        .write_all(body.as_bytes())?;
    Ok(())
}

const RECOVERY: &str = "Keep restore steps and rollback notes here. `veebzy enable recovery` adds the guide in Mainframe. `veebzy snapshot Recovery/backup.sqlite` saves the database only.";
const ROUTINES: &str = "Keep schedules, owners and check receipts here. `veebzy enable routines` adds the guide in Mainframe. `veebzy run-checks --emit-feed Routines/health.md` writes a health report.";

fn folders<'a>(root: &Path, plan: &'a Plan) -> Result<Vec<(&'a str, &'static str)>> {
    ensure!(valid_label(&plan.projects), "invalid projects folder");
    let mut dirs = vec![
        (
            plan.projects.as_str(),
            "Start new projects here. `veebzy adopt PATH OWNER --apply` adds a card without moving the project. See Mainframe/map.md for source roots.",
        ),
        (
            handoff::DIR,
            "`veebzy work claim` creates ID.md here. Write the result, checks and next step there. `veebzy work done` and `veebzy work cancel` move it to done/.",
        ),
        (
            "Mainframe",
            "Open map.md for systems, dependencies and source roots. `veebzy register`, `veebzy import --apply` and `veebzy adopt --apply` update it. `veebzy enable NAME` adds a guide.",
        ),
    ];
    if !plan.attached || root.join("Skills").try_exists()? {
        dirs.push(("Skills", "Each skill has a folder with a SKILL.md. `veebzy setup` installs starter skills in new workspaces. `veebzy attach` discovers yours without replacing them."));
    }
    for (dir, body) in [("Recovery", RECOVERY), ("Routines", ROUTINES)] {
        if plan.level != "solo"
            || plan.modules.iter().any(|id| id.eq_ignore_ascii_case(dir))
            || root.join(dir).try_exists()?
        {
            dirs.push((dir, body));
        }
    }
    for (dir, _) in &dirs {
        check_dir(&root.join(dir))?;
    }
    Ok(dirs)
}

pub fn check_dir(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Ok(meta) => ensure!(
            !fsutil::is_link(path)? && meta.is_dir(),
            "expected a local directory: {}",
            path.display()
        ),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

fn describe(root: &Path, dir: &str, body: &str) -> Result<()> {
    let folder = root.join(dir);
    check_dir(&folder)?;
    fs::create_dir_all(&folder)?;
    match fs::File::create_new(folder.join("README.md")) {
        Ok(mut file) => writeln!(file, "# {dir}\n\n{body}")?,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

pub fn prepare_output(root: &Path, file: &Path) -> Result<()> {
    let file = std::path::absolute(file)?;
    for (dir, body) in [("Recovery", RECOVERY), ("Routines", ROUTINES)] {
        if file.parent() == Some(std::path::absolute(root)?.join(dir).as_path()) {
            describe(root, dir, body)?;
        }
    }
    Ok(())
}

fn layout(root: &Path, plan: &Plan, db: &mut Connection) -> Result<()> {
    for (dir, body) in folders(root, plan)? {
        describe(root, dir, body)?;
    }
    graph::write_map(root, db)
}
/// The instruction templates one release shipped.
struct Templates {
    soul: &'static str,
    start: &'static str,
    skills: &'static str,
    index: &'static str,
}
const CURRENT: Templates = Templates {
    soul: include_str!("../assets/soul.md"),
    start: include_str!("../assets/start.md"),
    skills: include_str!("../assets/skills.json"),
    index: "Read soul.md first. Open START_HERE.md for commands. For Veebzy updates, follow [.veebzy/UPDATE.md](.veebzy/UPDATE.md) before any upgrade. Use {folder} for new projects. Each job keeps its handoff in Handoffs. Current profile is {level}.",
};
/// Earlier releases' templates, byte for byte. Upgrade refreshes a file only
/// when it still matches one of these renderings or the recorded digest.
const RELEASES: &[Templates] = &[
    Templates {
        soul: include_str!("../assets/releases/0.1.0/soul.md"),
        start: include_str!("../assets/releases/0.1.0/start.md"),
        skills: include_str!("../assets/releases/0.1.0/skills.json"),
        index: "Read soul.md first. Open START_HERE.md for commands. Use {folder} for new projects. Current profile is {level}.",
    },
    Templates {
        soul: include_str!("../assets/releases/0.2.0/soul.md"),
        start: include_str!("../assets/releases/0.2.0/start.md"),
        skills: include_str!("../assets/releases/0.2.0/skills.json"),
        index: "Read soul.md first. Open START_HERE.md for commands. Use {folder} for new projects. Each job keeps its handoff in Handoffs. Current profile is {level}.",
    },
];
/// Digests of the instruction files this release wrote, by path.
const MANIFEST: &str = ".veebzy/instructions.json";
const UPDATES: &str = ".veebzy/updates";
fn skills() -> Result<BTreeMap<String, Vec<String>>> {
    Ok(serde_json::from_str(CURRENT.skills)?)
}

macro_rules! blueprint_files {
    ($($file:literal),+ $(,)?) => {
        &[$((concat!("Skills/project-blueprint/", $file),
             include_str!(concat!("../assets/skills/project-blueprint/", $file)))),+]
    };
}
const BLUEPRINT_FILES: &[(&str, &str)] = blueprint_files![
    "SKILL.md",
    "guides/codebase-map.md",
    "guides/layouts.md",
    "guides/principles.md",
    "guides/research-base.md",
    "templates/avoid-terms.txt",
    "templates/blueprint.md",
    "templates/claim-note.md",
    "templates/codebase-flow.md",
    "templates/codebase-part.md",
    "templates/project-readme.md",
    "templates/record.md",
    "templates/review.md",
    "templates/setup-questions.md",
    "templates/source-note.md",
    "templates/step.md",
    "templates/team-node.md",
    "templates/topic-note.md",
];
fn advice(level: &str) -> &'static str {
    match level {
        "team" => {
            "Start by assigning a different owner ID to each thread. List the shared files before splitting the work."
        }
        "operations" => {
            "Map each source of truth, its dependents and recovery instructions. Record one check before relying on a status."
        }
        _ => {
            "Start with one project. Index one approved note and try finding it from a fresh chat."
        }
    }
}
/// Every instruction file a release writes for this workspace, in order.
fn render(t: &Templates, plan: &Plan) -> Result<Vec<(String, String)>> {
    let skills: BTreeMap<String, Vec<String>> = serde_json::from_str(t.skills)?;
    let mut files = vec![("soul.md".to_string(), t.soul.to_string())];
    let intro = t
        .index
        .replace("{folder}", &plan.projects)
        .replace("{level}", &plan.level);
    let mut index = format!("# {}\n\n{intro}\n\n", plan.name);
    for (id, lines) in &skills {
        let path = format!("Skills/{id}/SKILL.md");
        index.push_str(&format!("- {} Read [{}]({path}).\n", lines[0], id));
        if id == "project-blueprint" {
            files.extend(
                BLUEPRINT_FILES
                    .iter()
                    .map(|&(path, body)| (path.to_string(), body.to_string())),
            );
            continue;
        }
        let body = format!(
            "---\nname: {id}\ndescription: {}\n---\n\n{}\n",
            lines[0],
            lines[1..].join("\n\n")
        );
        files.push((path, body));
    }
    files.push(("AGENTS.md".into(), index));
    let pointer =
        "Read the workspace root AGENTS.md and soul.md before working. Use their skill index.\n";
    for f in ["CLAUDE.md", "GEMINI.md", ".github/copilot-instructions.md"] {
        files.push((f.into(), pointer.into()));
    }
    files.push((
        ".cursor/rules/veebzy.mdc".into(),
        format!("---\nalwaysApply: true\n---\n{pointer}"),
    ));
    let start = t
        .start
        .replace("{map_link}", "[Mainframe/map.md](Mainframe/map.md)")
        .replace("{bin}", &binary())
        .replace("{folder}", &plan.projects)
        .replace("{storage}", &storage::guidance(&plan.storage))
        .replace("{name}", &plan.name)
        .replace("{profile}", advice(&plan.level));
    files.push(("START_HERE.md".into(), start));
    Ok(files)
}
/// Line endings don't count as an edit.
fn fingerprint(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.replace("\r\n", "\n")))
}
fn record(root: &Path, files: &[(String, String)]) -> Result<()> {
    let digests: BTreeMap<&str, String> = files
        .iter()
        .map(|(path, body)| (path.as_str(), fingerprint(body)))
        .collect();
    fs::write(root.join(MANIFEST), serde_json::to_string_pretty(&digests)?)?;
    Ok(())
}
pub fn install(root: &Path, mut plan: Plan, apply: bool, announce: bool) -> Result<()> {
    ensure!(!plan.attached, "use attach for an existing folder");
    automation::validate(&plan)?;
    ensure!(
        valid_label(&plan.name) && valid_label(&plan.projects),
        "choose a simple name and one folder label"
    );
    ensure!(
        ["solo", "team", "operations"].contains(&plan.level.as_str()),
        "unknown level"
    );
    ensure!(
        ![
            "skills",
            "handoffs",
            "routines",
            "recovery",
            "mainframe",
            "agents.md",
            "soul.md",
            "claude.md",
            "gemini.md",
            "start_here.md"
        ]
        .contains(&plan.projects.to_ascii_lowercase().as_str()),
        "reserved projects folder"
    );
    ensure!(
        root.symlink_metadata().is_err(),
        "destination exists. Open it with doctor or choose a fresh path"
    );
    let parent = root.parent().context("choose a new folder")?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    ensure!(parent.is_dir(), "choose an existing local parent directory");
    local(parent)?;
    let all = packs()?;
    plan.modules.sort();
    plan.modules.dedup();
    for m in &plan.modules {
        ensure!(all.iter().any(|p| p.id == *m), "unknown pack {m}")
    }
    for src in &mut plan.sources {
        ensure!(src.is_dir(), "source is not a directory");
        *src = fs::canonicalize(&src)?;
    }
    plan.storage.sort();
    plan.storage.dedup();
    if !plan.storage.is_empty() {
        storage::preview(root, &plan.storage, &plan.sources)?;
    }
    let json = serde_json::to_string_pretty(&plan)?;
    if announce {
        println!(
            "{} · {} · Rust + SQLite WAL · new folder {} · suggested packs {}",
            plan.name,
            plan.level,
            root.display(),
            recommend(&plan.level)
        );
        println!(
            "Create {} with folder READMEs, Mainframe/map.md, local CLI, agent instructions, .veebzy/UPDATE.md, .veebzy/build.json and database. Fit this foundation to your own tools and approvals. Sources remain in place. No services start.",
            folders(root, &plan)?
                .iter()
                .map(|(dir, _)| *dir)
                .collect::<Vec<_>>()
                .join(", ")
        );
        if !plan.sources.is_empty() {
            println!(
                "Setup lists source folders without adopting or indexing them. Running run-checks later indexes their Markdown and text files."
            );
        }
        println!("{json}");
        if !plan.apps.is_empty() {
            println!(
                "Use sync-harnesses to preview connection snippets. App names do not authorize launches."
            );
        }
        if plan.automation.is_some() {
            println!(
                "No scheduled task or agent starts. Review `veebzy automation plan` before enabling commands."
            );
        }
    }
    if !apply {
        return Ok(());
    }
    fs::create_dir(root)?;
    if let Err(e) = populate(root, &plan, &json, all) {
        bail!(
            "setup stopped in newly created {}. Inspect before retrying in a fresh folder. {e:#}",
            root.display()
        )
    }
    Ok(())
}
fn populate(root: &Path, plan: &Plan, json: &str, all: Vec<Pack>) -> Result<()> {
    update::install_binary(root)?;
    put(root, ".gitignore", "/.veebzy/\n")?;
    put(root, ".veebzy/config.json", json)?;
    let files = render(&CURRENT, plan)?;
    for (path, body) in &files {
        put(root, path, body)?;
    }
    record(root, &files)?;
    for p in all.into_iter().filter(|p| plan.modules.contains(&p.id)) {
        write_pack(root, p)?;
    }
    let mut db = connect(&root.join(DB), true)?;
    layout(root, plan, &mut db)?;
    if let Some(policy) = &plan.automation
        && policy.hook.is_empty()
        && policy.bridge.is_empty()
    {
        automation::enroll(root, &mut db, plan)?;
    }
    if !plan.storage.is_empty() {
        storage::create(root, &plan.storage)?;
    }
    doctor(root, &db)?;
    if !plan.sources.is_empty() {
        projects(root, &db)?;
    }
    Ok(())
}
fn write_pack(root: &Path, p: Pack) -> Result<()> {
    put(
        root,
        &format!("Mainframe/{}.md", p.id),
        &format!(
            "# {}\n\n{}\n\n- [ ] {}\n",
            p.id,
            p.purpose,
            p.steps.join("\n- [ ] ")
        ),
    )
}
pub fn enable(root: &Path, id: &str) -> Result<()> {
    let pack = packs()?
        .into_iter()
        .find(|p| p.id == id)
        .context("unknown pack. See catalog")?;
    check_dir(&root.join("Mainframe"))?;
    match id {
        "recovery" => describe(root, "Recovery", RECOVERY)?,
        "routines" => describe(root, "Routines", ROUTINES)?,
        _ => {}
    }
    write_pack(root, pack)?;
    println!("Added Mainframe/{id}.md. No services started.");
    Ok(())
}
pub fn discovered(root: &Path) -> Result<Vec<String>> {
    let mut found = vec![];
    let skills = root.join("Skills");
    if skills.try_exists()? {
        for entry in fs::read_dir(skills)? {
            let entry = entry?;
            let path = entry.path().join("SKILL.md");
            if entry.file_type()?.is_dir() && path.try_exists()? {
                ensure!(
                    !fs::read_to_string(&path)?.trim().is_empty(),
                    "empty skill {}",
                    path.display()
                );
                found.push(format!(
                    "Skills/{}/SKILL.md",
                    entry.file_name().to_string_lossy()
                ));
            }
        }
    }
    found.sort();
    Ok(found)
}
pub fn attach(root: &Path, apply: bool, announce: bool) -> Result<()> {
    let root = &fsutil::normalized_path(root)?;
    ensure!(root.is_dir(), "attach requires an existing directory");
    local(root)?;
    ensure!(
        !root.join(".veebzy").try_exists()?,
        "already attached or partial state; inspect .veebzy"
    );
    let label = root
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Veebzy");
    let plan = Plan {
        attached: true,
        name: label.into(),
        ..Plan::default()
    };
    let mut managed = BTreeMap::new();
    for path in discovered(root)?
        .into_iter()
        .chain(render(&CURRENT, &plan)?.into_iter().map(|(p, _)| p))
    {
        if root.join(&path).is_file() {
            managed.insert(path, "owner-managed");
        }
    }
    let ignore = root.join(".gitignore");
    let body = if ignore.try_exists()? {
        ensure!(
            ignore.symlink_metadata()?.is_file(),
            "expected a regular .gitignore"
        );
        fs::read_to_string(&ignore)?
    } else {
        String::new()
    };
    let append = !body.lines().any(|l| l == "/.veebzy/");
    if announce {
        let dirs = folders(root, &plan)?;
        println!(
            "Attach {}: create .veebzy with the local CLI, build.json and UPDATE.md, add missing folder READMEs in {} and Mainframe/map.md if absent; preserve {} owner-managed files; append ignore rule: {append}. No services start.",
            root.display(),
            dirs.iter()
                .map(|(dir, _)| *dir)
                .collect::<Vec<_>>()
                .join(", "),
            managed.len()
        );
    }
    if !apply {
        return Ok(());
    }
    fs::create_dir(root.join(".veebzy"))?;
    if append {
        let mut out = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(ignore)?;
        if !body.is_empty() && !body.ends_with('\n') {
            writeln!(out)?;
        }
        writeln!(out, "/.veebzy/")?;
    }
    update::install_binary(root)?;
    put(root, CONFIG, &serde_json::to_string_pretty(&plan)?)?;
    put(root, MANIFEST, &serde_json::to_string_pretty(&managed)?)?;
    let mut db = connect(&root.join(DB), true)?;
    layout(root, &plan, &mut db)?;
    doctor(root, &db)
}
pub fn doctor(root: &Path, db: &Connection) -> Result<()> {
    let plan = load(root)?;
    automation::status(root, db, &plan)?;
    harness::sync(root, false, true)?;
    ensure!(root.join(binary()).is_file(), "missing workspace binary");
    let count = if plan.attached {
        discovered(root)?.len()
    } else {
        for path in ["AGENTS.md", "soul.md", "START_HERE.md"] {
            ensure!(root.join(path).is_file(), "missing {path}")
        }
        let skills = skills()?;
        for id in skills.keys() {
            ensure!(
                root.join(format!("Skills/{id}/SKILL.md")).is_file(),
                "missing skill {id}"
            )
        }
        let missing: Vec<_> = BLUEPRINT_FILES
            .iter()
            .filter_map(|(path, _)| (!root.join(path).is_file()).then_some(*path))
            .collect();
        if !missing.is_empty() {
            println!(
                "Warning: missing optional Blueprint files: {}. Review update-plan --instructions before approving an upgrade.",
                missing.join(", ")
            );
        }
        skills.len()
    };
    for id in &plan.modules {
        ensure!(
            root.join(format!("Mainframe/{id}.md")).is_file(),
            "missing pack {id}"
        )
    }
    for src in &plan.sources {
        ensure!(src.is_dir(), "missing source {}", src.display())
    }
    if !plan.storage.is_empty() {
        storage::report(root, &plan.storage)?;
    }
    ensure!(
        root.join(&plan.projects).is_dir(),
        "missing projects directory"
    );
    ensure!(
        root.join(handoff::DIR).is_dir(),
        "missing {} directory. Review update-plan before approving an upgrade",
        handoff::DIR
    );
    let mode: String = db.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
    ensure!(
        mode == "wal" && db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? == "ok",
        "database check failed"
    );
    println!(
        "Ready · {} · SQLite {mode} · {} skills · {} packs",
        plan.name,
        count,
        packs()?
            .iter()
            .filter(|p| root.join(format!("Mainframe/{}.md", p.id)).is_file())
            .count()
    );
    if root.join(".veebzy/UPDATE.md").is_file() {
        println!("For updates or rollback, follow .veebzy/UPDATE.md. Review before applying.");
    }
    Ok(())
}

/// Shallow signs that a folder is a project.
const MARKERS: [&str; 7] = [
    "STATUS.md",
    ".git",
    "Cargo.toml",
    "package.json",
    "pyproject.toml",
    "go.mod",
    "AGENTS.md",
];
const CONFIG: &str = ".veebzy/config.json";
pub fn load(root: &Path) -> Result<Plan> {
    Ok(serde_json::from_slice(&fs::read(root.join(CONFIG))?)?)
}
/// Checks suggested by a project's files. Veebzy never runs them on its own.
fn checks(dir: &Path) -> Vec<&'static str> {
    let npm = if cfg!(windows) {
        "npm.cmd test"
    } else {
        "npm test"
    };
    [
        ("Cargo.toml", "cargo test --locked"),
        ("package.json", npm),
        ("pyproject.toml", "python -m pytest"),
        ("go.mod", "go test ./..."),
    ]
    .into_iter()
    .filter(|(file, _)| dir.join(file).is_file())
    .map(|(_, check)| check)
    .collect()
}
fn listed(items: &[&str]) -> String {
    if items.is_empty() {
        "none".into()
    } else {
        items.join(", ")
    }
}

#[derive(clap::Args, Clone)]
pub struct Adopt {
    #[arg(long)]
    check_cmd: Option<String>,
    #[arg(long,default_value_t=1440,value_parser=clap::value_parser!(u32).range(1..))]
    minutes: u32,
    /// The project's folder. It stays where it is
    #[arg(required_unless_present = "scan")]
    path: Option<PathBuf>,
    /// Discover projects below this directory, default owner: me
    #[arg(long,conflicts_with_all=["path","name","owner"])]
    scan: Option<PathBuf>,
    /// Who answers for the project
    owner: Option<String>,
    /// Name for its card and the system map. Defaults to the folder name
    #[arg(long)]
    name: Option<String>,
    /// How to restore the project if it breaks
    #[arg(long, default_value = "No restore plan recorded yet. Ask the owner.")]
    recovery: String,
    /// Index the folder, register it, write its card and list it as a source
    #[arg(long)]
    pub apply: bool,
}
/// Make an existing project useful to a fresh chat without moving or editing
/// it: a card in the projects folder, a system-map entry watching the folder,
/// indexed notes and a listed source. Rerunning keeps what is already there.
pub fn adopt(root: &Path, db: &mut Connection, a: Adopt) -> Result<()> {
    if let Some(dir) = &a.scan {
        for path in scan(dir)? {
            let next = Adopt {
                scan: None,
                path: Some(path),
                owner: Some("me".into()),
                ..a.clone()
            };
            adopt(root, db, next)?;
        }
        return Ok(());
    }
    let path = a.path.context("supply a project folder")?;
    let requested = a.owner.context("supply the project owner")?;
    let meta = fs::symlink_metadata(&path).with_context(|| format!("read {}", path.display()))?;
    ensure!(
        !fsutil::is_link(&path)? && meta.is_dir(),
        "select the project's real folder"
    );
    let dir = fsutil::normalized_path(&path)?;
    let name = match a.name {
        Some(name) => name,
        None => dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    };
    ensure!(
        valid_label(&name) && !name.eq_ignore_ascii_case("README"),
        "choose a simple name other than README with --name"
    );
    ensure!(!requested.trim().is_empty(), "name the project's owner");
    let watch = dir.to_string_lossy().into_owned();
    let registered: Option<(Option<String>, String)> = db
        .query_row("SELECT watch,owner FROM systems WHERE id=?", [&name], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    if let Some((other, _)) = &registered {
        ensure!(
            other.as_deref() == Some(watch.as_str()),
            "{name} is already on the system map for something else. Choose another --name"
        );
    }
    // A registered project keeps its owner. Register changes it.
    let owner = registered.as_ref().map_or(requested.as_str(), |(_, o)| o);
    let mut plan = load(root)?;
    let card = format!("{}/{name}.md", plan.projects);
    let arg = if name.contains(' ') {
        format!("\"{name}\"")
    } else {
        name.clone()
    };
    let markers: Vec<&str> = MARKERS
        .into_iter()
        .filter(|m| dir.join(m).exists())
        .collect();
    let docs: Vec<&str> = blueprint::ENTRY_FILES
        .into_iter()
        .filter(|d| dir.join(d).is_file())
        .collect();
    let checks = checks(&dir);
    let commands: Vec<String> = match checks.as_slice() {
        [] => vec![format!("veebzy verify {arg} -- COMMAND")],
        found => found
            .iter()
            .map(|c| format!("veebzy verify {arg} -- {c}"))
            .collect(),
    };
    println!("{name} · {} · owner {owner}", dir.display());
    println!("Markers: {}", listed(&markers));
    println!("Read first: {}", listed(&docs));
    println!("Suggested checks, not run:");
    if let Some(cmd) = &a.check_cmd {
        println!(
            "Opt-in check every {} minutes: {:?}",
            a.minutes,
            pulse::argv(cmd)?
        );
    }
    for c in &commands {
        println!("  {c}");
    }
    if !a.apply {
        println!(
            "Add --apply to index its Markdown and text files, register {name} on the system map watching this folder, write {card} and list the folder in {CONFIG}. The project's own files stay untouched."
        );
        return Ok(());
    }
    records::run(db, Action::Index { path: dir.clone() })?;
    if registered.is_some() {
        if let Some(cmd) = &a.check_cmd {
            db.execute(
                "UPDATE systems SET check_cmd=?,minutes=?,checked_at=NULL WHERE id=?",
                rusqlite::params![cmd, a.minutes, name],
            )?;
        }
        println!(
            "{name} is already registered. Kept its owner {owner} and restore plan. Use register to change them"
        );
    } else {
        records::run(
            db,
            Action::Register {
                id: name.clone(),
                owner: requested.clone(),
                recovery: a.recovery.clone(),
                minutes: a.minutes,
                check_cmd: a.check_cmd,
                needs: vec![],
                watch: Some(dir.clone()),
            },
        )?;
    }
    if root.join(&card).exists() {
        println!("Kept {card}");
    } else {
        let mut body = format!(
            "# {name}\n\n{name} lives at `{}`. Veebzy references it in place. Owner: {owner}.\n\n## Read first\n\n",
            dir.display()
        );
        for d in &docs {
            body.push_str(&format!("- `{}`\n", dir.join(d).display()));
        }
        if docs.is_empty() {
            body.push_str("No recognized entry file. Ask the owner where decisions live.\n");
        }
        body.push_str(&format!(
            "\n## Checks\n\nSuggested from the project's files and not yet run. Each run records its exit code as evidence for {name} in `veebzy report`.\n\n```sh\n{}\n```\n",
            commands.join("\n")
        ));
        body.push_str(&format!(
            "\n## Search\n\nIts Markdown and text files are indexed. Rerun `veebzy index \"{}\"` after edits, then use `veebzy find \"phrase\"`.\n\n## Work\n\nFollow the project's existing ownership and approval rules. If Veebzy manages claims, claim `{name}` or a path under it, such as `{name}/docs`, and keep notes in the job's handoff.\n\n## Restore\n\n{}\n",
            dir.display(),
            a.recovery
        ));
        put(root, &card, &body)?;
        println!("Wrote {card}");
    }
    let real = fs::canonicalize(&dir)?;
    if !plan
        .sources
        .iter()
        .any(|s| fs::canonicalize(s).is_ok_and(|s| s == real))
    {
        plan.sources.push(dir.clone());
        fs::write(root.join(CONFIG), serde_json::to_string_pretty(&plan)?)?;
        println!("Listed {} in {CONFIG}", dir.display());
    }
    Ok(())
}
pub fn scan(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = vec![];
    if dir.join("CACHEDIR.TAG").exists() {
        return Ok(paths);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let child = entry.path();
        if !entry.file_type()?.is_dir()
            || fsutil::is_link(&child).unwrap_or(true)
            || name_str.starts_with('.')
            || fsutil::should_skip_dir(&child, &name_str)
        {
            continue;
        }
        if MARKERS.iter().any(|m| child.join(m).exists()) {
            paths.push(child);
        } else {
            paths.extend(scan(&child)?);
        }
    }
    paths.sort();
    Ok(paths)
}
/// Show project cards and distinguish sources that have not been adopted.
pub fn projects(root: &Path, db: &Connection) -> Result<()> {
    let plan = load(root)?;
    let mut stmt =
        db.prepare("SELECT id,watch FROM systems WHERE watch IS NOT NULL ORDER BY id")?;
    let mut adopted = HashSet::new();
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (id, watch) = row?;
        let card = format!("{}/{id}.md", plan.projects);
        if valid_label(&id) && root.join(&card).is_file() {
            println!("{id} · {watch} · read {card}");
            adopted.insert(fsutil::strip_verbatim(PathBuf::from(watch)));
        }
    }
    if adopted.is_empty() && plan.sources.is_empty() {
        println!("None adopted. Preview one with adopt PATH OWNER");
    }
    for source in plan.sources.into_iter().map(fsutil::strip_verbatim) {
        if !adopted.contains(&source) {
            println!(
                "Source only · {} · preview adoption with veebzy adopt PATH OWNER",
                source.display()
            );
        }
    }
    Ok(())
}
