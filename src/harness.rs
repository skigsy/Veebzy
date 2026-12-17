// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use serde_json::json;
use std::io::Write;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Harnesses {
    harnesses: Vec<String>,
}
const TARGETS: [(&str, &str); 5] = [
    ("codex", "AGENTS.md"),
    ("claude", "CLAUDE.md"),
    ("gemini", "GEMINI.md"),
    ("copilot", ".github/copilot-instructions.md"),
    ("cursor", ".cursor/rules/veebzy.mdc"),
];
const SETUP_POINTER: &str =
    "Read the workspace root AGENTS.md and soul.md before working. Use their skill index.\n";

fn is_default_setup_rule(name: &str, body: &str) -> bool {
    let normalized = body.replace("\r\n", "\n");
    if name == "cursor" {
        normalized == format!("---\nalwaysApply: true\n---\n{SETUP_POINTER}")
    } else {
        normalized == SETUP_POINTER
    }
}

pub fn on_path(tool: &str) -> bool {
    let path = env::var_os("PATH").unwrap_or_default();
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    env::split_paths(&path).any(|dir| {
        suffixes
            .iter()
            .any(|ext| dir.join(format!("{tool}{ext}")).is_file())
    })
}

pub fn detect(root: &Path) -> Vec<String> {
    TARGETS
        .into_iter()
        .filter(|(name, file)| {
            if on_path(name) {
                return true;
            }
            let path = root.join(file);
            if !path.is_file() {
                return false;
            }
            // Ignore untouched pointer files that `veebzy setup` wrote itself.
            match fs::read_to_string(&path) {
                Ok(body) => !is_default_setup_rule(name, &body),
                Err(_) => false,
            }
        })
        .map(|(name, _)| name.into())
        .collect()
}
pub fn sync(root: &Path, apply: bool, doctor: bool) -> Result<()> {
    let config = root.join(".veebzy/harnesses.json");
    let configured = config.try_exists()?;
    if doctor && !configured {
        return Ok(());
    }
    let names = if configured {
        serde_json::from_slice::<Harnesses>(&fs::read(&config)?)?.harnesses
    } else {
        let apps = setup::load(root)?.apps;
        if apps.is_empty() { detect(root) } else { apps }
    };
    let skills = setup::discovered(root)?;
    let mut pointer = String::from(
        "Read the workspace root AGENTS.md and soul.md when present. Run veebzy brief.\n",
    );
    for path in &skills {
        pointer.push_str(&format!("- {path}\n"));
    }
    let abs = std::path::absolute(root)?;
    let server = json!({"command":abs.join(setup::binary()),"args":["-C",abs,"mcp"]});
    let mut files = vec![];
    for (index, app) in names.iter().enumerate() {
        let lower = app.to_ascii_lowercase();
        let name = match lower.as_str() {
            "claude code" => "claude",
            "github copilot" => "copilot",
            other => other,
        };
        let target = TARGETS.iter().find(|(id, _)| *id == name);
        // User-supplied app labels are never paths or executable names.
        let folder = if target.is_some() {
            name.to_owned()
        } else {
            format!("app-{}", index + 1)
        };
        if !doctor {
            println!("{app}: .veebzy/harnesses/{folder}");
        }
        let header = if name == "cursor" {
            "---\nalwaysApply: true\n---\n"
        } else {
            ""
        };
        let marker = format!("{header}<!-- veebzy:managed -->\n");
        let rule_body = format!("{marker}{pointer}");
        let snippet = if name == "codex" {
            format!(
                "[mcp_servers.veebzy]\ncommand = {}\nargs = {}\n",
                server["command"], server["args"]
            )
        } else {
            serde_json::to_string_pretty(&json!({"mcpServers":{"veebzy":server}}))?
        };
        let ext = if name == "codex" { "toml" } else { "json" };
        files.push((format!(".veebzy/harnesses/{folder}/mcp.{ext}"), snippet));
        files.push((
            format!(".veebzy/harnesses/{folder}/skills.md"),
            pointer.clone(),
        ));
        let Some(&(_, rule)) = target else { continue };
        let path = root.join(rule);
        if path.try_exists()? {
            let existing = fs::read_to_string(&path)?;
            if existing.starts_with(&marker) && existing != rule_body {
                println!(
                    "Harness drift: keep edited {rule}; compare .veebzy/harnesses/{name}/skills.md"
                );
            } else if !doctor && existing != rule_body && !is_default_setup_rule(name, &existing) {
                println!("Keep owner rules {rule}");
            }
        } else {
            files.push((rule.to_string(), rule_body));
        }
    }
    if !configured {
        files.push((
            ".veebzy/harnesses.json".into(),
            serde_json::to_string_pretty(&json!({"harnesses":names}))?,
        ));
    }
    if !doctor {
        println!("Harnesses: {}", names.join(", "));
    }
    for (path, body) in files {
        let target = root.join(&path);
        if target.try_exists()? && fs::read_to_string(&target)? == body {
            continue;
        }
        println!("Harness drift: {path}");
        if apply {
            let mut current = root.to_path_buf();
            for part in Path::new(&path).components() {
                current.push(part);
                if fsutil::is_link(&current).unwrap_or(false) {
                    anyhow::bail!("refusing linked harness path {path}")
                }
            }
            fs::create_dir_all(target.parent().unwrap())?;
            let mut file = fs::OpenOptions::new()
                .create_new(!path.starts_with(".veebzy/"))
                .create(true)
                .write(true)
                .truncate(true)
                .open(target)?;
            file.write_all(body.as_bytes())?;
        }
    }
    Ok(())
}
