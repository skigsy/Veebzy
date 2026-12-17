// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use std::io::Write;

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    clap::ValueEnum,
    serde::Deserialize,
    serde::Serialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Cache,
    Archive,
    Staging,
}

impl Part {
    fn folder(self) -> &'static str {
        match self {
            Self::Cache => "Build Cache",
            Self::Archive => "Archive",
            Self::Staging => "Backup Staging",
        }
    }

    fn purpose(self) -> &'static str {
        match self {
            Self::Cache => {
                "rebuildable outputs only; Veebzy skips CACHEDIR.TAG folders in scans. Check your backup tool's exclusions"
            }
            Self::Archive => "retired originals; include them in independent backups",
            Self::Staging => "temporary database snapshots and manifests; not a backup destination",
        }
    }
}

pub fn guidance(parts: &[Part]) -> String {
    if parts.is_empty() {
        return "No separate storage selected at setup.".into();
    }
    let mut text = String::from(
        "Run `veebzy doctor` to locate the separate folders selected at setup. Nothing moves automatically.\n",
    );
    for part in parts {
        text.push_str(&format!("\n- `{}`: {}.", part.folder(), part.purpose()));
    }
    text
}

fn sibling(root: &Path) -> Result<PathBuf> {
    let mut name = root
        .file_name()
        .context("choose a named workspace folder")?
        .to_owned();
    name.push(" Storage");
    Ok(root.with_file_name(name))
}

pub fn preview(root: &Path, parts: &[Part], sources: &[PathBuf]) -> Result<()> {
    let path = sibling(&std::path::absolute(root)?)?;
    setup::check_dir(&path)?;
    ensure!(
        !path.try_exists()?,
        "{} already exists. Keep it untouched; omit storage or choose a new workspace name.",
        path.display()
    );
    let parent = path
        .parent()
        .context("missing storage parent")?
        .canonicalize()?;
    ensure!(
        !sources
            .iter()
            .any(|src| fsutil::path_starts_with(&parent, src)),
        "choose a workspace and sibling storage outside indexed source folders"
    );
    println!("Create separate folders in {}:", path.display());
    for part in parts {
        println!("  {}: {}", part.folder(), part.purpose());
    }
    println!(
        "No files move. No backup or sync starts. Protect projects, handoffs, settings, instructions, skills and external originals on another device or with a backup provider. Include a fresh `veebzy snapshot FILE` copy, not the live database."
    );
    Ok(())
}

pub fn create(root: &Path, parts: &[Part]) -> Result<()> {
    let path = sibling(root)?;
    fs::create_dir(&path).with_context(|| format!("create new storage {}", path.display()))?;
    for part in parts {
        let folder = path.join(part.folder());
        fs::create_dir(&folder).with_context(|| format!("create {}", folder.display()))?;
        if *part == Part::Cache {
            fs::File::create_new(folder.join("CACHEDIR.TAG"))?
                .write_all(b"Signature: 8a477f597d28d172789f06886806bc55\n")?;
        }
    }
    Ok(())
}

pub fn report(root: &Path, parts: &[Part]) -> Result<()> {
    let path = sibling(&fsutil::normalized_path(root)?)?;
    setup::check_dir(&path)?;
    println!(
        "Local storage: {}. Independent backup not verified.",
        path.display()
    );
    for part in parts {
        let folder = path.join(part.folder());
        setup::check_dir(&folder)?;
        if !folder.try_exists()? {
            println!("Warning: missing {}", folder.display());
        } else if *part == Part::Cache && !folder.join("CACHEDIR.TAG").is_file() {
            println!(
                "Warning: missing CACHEDIR.TAG in {}. Scans may include build output.",
                folder.display()
            );
        } else {
            println!("  {}: {}", part.folder(), part.purpose());
        }
    }
    Ok(())
}
