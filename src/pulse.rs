// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    process::Command,
};

#[derive(clap::Args)]
pub struct Observe {
    #[arg(required_unless_present = "batch")]
    id: Option<String>,
    #[arg(required_unless_present = "batch")]
    state: Option<String>,
    #[arg(required_unless_present = "batch")]
    evidence: Option<String>,
    #[arg(long,conflicts_with_all=["id","state","evidence"])]
    batch: Option<PathBuf>,
}
#[derive(serde::Deserialize)]
struct Receipt {
    id: String,
    state: String,
    evidence: String,
    at: Option<i64>,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Manual,
    Probe,
    Verify,
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Probe => "probe",
            Self::Verify => "verify",
        }
    }
}

pub fn record(
    db: &Connection,
    id: &str,
    state: &str,
    evidence: &str,
    at: Option<i64>,
    kind: Kind,
) -> Result<()> {
    ensure!(
        matches!(state, "ok" | "failed" | "unknown") && !evidence.trim().is_empty(),
        "provide ok, failed or unknown and a check receipt"
    );
    ensure!(db.execute("INSERT INTO observations(system,state,evidence,at,kind) SELECT ?,?,?,coalesce(?4,unixepoch()),?5 WHERE ?4 IS NULL OR ?4 BETWEEN 0 AND unixepoch()",params![id,state,evidence,at,kind.name()]).with_context(||format!("record {id}"))?==1,"expected Unix seconds, not in the future");
    Ok(())
}
pub fn observe(db: &mut Connection, input: Observe) -> Result<()> {
    if let Some(file) = input.batch {
        let mut raw = String::new();
        if file == Path::new("-") {
            std::io::stdin().read_to_string(&mut raw)?;
        } else {
            raw = fs::read_to_string(file)?;
        }
        let batch: Vec<Receipt> = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        let tx = db.transaction()?;
        for item in &batch {
            record(
                &tx,
                &item.id,
                &item.state,
                &item.evidence,
                item.at,
                Kind::Manual,
            )?;
        }
        tx.commit()?;
        println!("Recorded {} observations", batch.len());
    } else {
        let id = input.id.context("missing id")?;
        let state = input.state.context("missing state")?;
        record(
            db,
            &id,
            &state,
            &input.evidence.context("missing evidence")?,
            None,
            Kind::Manual,
        )?;
        println!("{id} · {state}");
    }
    Ok(())
}
pub fn argv(cmd: &str) -> Result<Vec<String>> {
    let trimmed = cmd.trim();
    let args: Vec<String> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed)?
    } else {
        parse_quoted_args(trimmed)?
    };
    ensure!(
        args.first().is_some_and(|s| !s.trim().is_empty()),
        "expected a check executable"
    );
    Ok(args)
}
fn parse_quoted_args(input: &str) -> Result<Vec<String>> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut in_token = false;
    for ch in input.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                in_token = true;
            }
            None if ch.is_whitespace() => {
                if in_token {
                    args.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            None => {
                cur.push(ch);
                in_token = true;
            }
        }
    }
    ensure!(
        quote.is_none(),
        "unclosed quote in check command; use a JSON array for exact arguments"
    );
    if in_token {
        args.push(cur);
    }
    Ok(args)
}
pub fn lock(root: &Path) -> Result<fs::File> {
    let guard = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(".veebzy/checks.lock"))?;
    guard.try_lock().context("checks already running")?;
    Ok(guard)
}
pub fn checks(root: &Path, db: &mut Connection, feed: Option<&Path>) -> Result<()> {
    let _guard = lock(root)?;
    records::run(db, Action::Probe)?;
    let due=db.prepare("SELECT id,check_cmd FROM systems WHERE check_cmd IS NOT NULL AND (checked_at IS NULL OR checked_at+minutes*60<=unixepoch()) ORDER BY id")?
        .query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut failed = false;
    let mut incomplete = false;
    for (id, cmd) in due {
        println!("Checking {id}");
        match argv(&cmd) {
            Ok(command) => {
                if let Err(err) = records::run(
                    db,
                    Action::Verify {
                        id: id.clone(),
                        command,
                    },
                ) {
                    failed = true;
                    eprintln!("{id}: {err:#}");
                }
            }
            Err(err) => {
                failed = true;
                incomplete = true;
                eprintln!("{id}: invalid check_cmd: {err:#}");
            }
        }
        db.execute(
            "UPDATE systems SET checked_at=unixepoch() WHERE id=? AND check_cmd=?",
            [id, cmd],
        )?;
    }
    for path in setup::load(root)?.sources {
        if let Err(err) = records::run(db, Action::Index { path }) {
            failed = true;
            incomplete = true;
            eprintln!("Index: {err:#}");
        }
    }
    automation::tick(root, db, incomplete)?;
    if let Some(file) = feed {
        let mut cmd = Command::new(env::current_exe()?);
        cmd.arg("-C").arg(root).arg("report");
        let report = fsutil::output_with_timeout(&mut cmd, Duration::from_secs(30))?;
        ensure!(
            report.status.success(),
            "report failed: {}",
            String::from_utf8_lossy(&report.stderr)
        );
        let mut snapshot = String::from("# System health\n\n");
        for line in String::from_utf8(report.stdout)?.lines() {
            snapshot.push_str(&format!("- {line}\n"));
        }
        ensure!(
            file.extension().is_some_and(|e| e == "md"),
            "use a .md feed path"
        );
        let canon_root = root.canonicalize()?;
        let parent = file.parent().context("missing feed folder")?;
        ensure!(
            !fsutil::is_link(parent)? && parent.canonicalize()?.starts_with(&canon_root),
            "feed path must stay inside the workspace"
        );
        if file.try_exists()? {
            ensure!(!fsutil::is_link(file)?, "refusing linked feed path");
        }
        fsutil::write_atomic(file, snapshot.as_bytes())?;
    }
    ensure!(!failed, "one or more checks or sweeps failed");
    Ok(())
}

fn children(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut result = vec![];
    for item in fs::read_dir(dir)? {
        let item = item?;
        if item.file_type()?.is_dir() {
            result.push(item.path());
        }
    }
    result.sort();
    Ok(result)
}
pub fn import(root: &Path, db: &mut Connection, dir: &Path) -> Result<()> {
    let dir = std::path::absolute(dir)?;
    let mut files = vec![];
    let flat = if dir.join("Handoffs").is_dir() {
        dir.join("Handoffs")
    } else {
        dir.clone()
    };
    if flat.file_name().is_some_and(|s| s == "Handoffs") || !dir.join("runs").is_dir() {
        let mut folders = vec![flat.clone()];
        let done = flat.join("done");
        if done.is_dir() && !fsutil::is_link(&done).unwrap_or(true) {
            folders.push(done);
        }
        for folder in folders {
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                let path = entry.path();
                if entry.file_type()?.is_file()
                    && path.extension().is_some_and(|x| x == "md")
                    && !entry.file_name().eq_ignore_ascii_case("README.md")
                {
                    files.push((
                        path.file_stem().unwrap().to_string_lossy().into_owned(),
                        path,
                    ));
                }
            }
        }
    }
    let staged = if dir.join("runs").is_dir() {
        dir.join("runs")
    } else {
        dir
    };
    for run in children(&staged)? {
        let stages = run.join("stages");
        if !stages.is_dir() {
            continue;
        }
        let outputs: Vec<_> = children(&stages)?
            .into_iter()
            .map(|p| p.join("outputs/handoff.md"))
            .filter(|p| p.is_file())
            .collect();
        for path in &outputs {
            let mut id = run.file_name().unwrap().to_string_lossy().into_owned();
            if outputs.len() > 1 {
                id.push_str(&format!(
                    "-{}",
                    path.ancestors()
                        .nth(2)
                        .unwrap()
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                ));
            }
            files.push((id, path.clone()));
        }
    }
    files.sort();
    for (id, mut path) in files {
        ensure!(
            work::valid(&id) && work::file_safe(&id),
            "invalid handoff id {id}"
        );
        let body = fs::read_to_string(&path)?;
        let Some(brief) = handoff::summarize(&body).finished else {
            println!("Skipped unfinished {id}");
            continue;
        };
        let target = root.join(handoff::archived(&id));
        let live = root.join(handoff::active(&id));
        let digest = format!("{:x}", Sha256::digest(&body));
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: Option<String> = tx
            .query_row("SELECT state FROM jobs WHERE id=?", [&id], |r| r.get(0))
            .optional()?;
        if let Some(state) = existing {
            let current = root.join(handoff::relative(&tx, root, &id)?);
            if current.try_exists()? && path.canonicalize()? == current.canonicalize()? {
                // A workspace scan also sees the snapshots created by the previous import.
                continue;
            }
            ensure!(
                state == "done" && handoff::digest(&current)?.as_ref() == Some(&digest),
                "job conflict: {id}"
            );
        } else {
            handoff::archive_dir(root)?;
            if live.try_exists()? {
                ensure!(
                    path.canonicalize()? == live.canonicalize()?,
                    "different handoff exists for {id}"
                );
                handoff::archive(root, &id)?;
                path = std::path::absolute(&target)?;
            } else if target.try_exists()? {
                ensure!(
                    fs::read_to_string(&target)? == body,
                    "different handoff exists for {id}"
                );
            } else {
                fs::File::create_new(&target)?.write_all(body.as_bytes())?;
            }
            tx.execute(
                "INSERT INTO jobs(id,owner,brief,state) VALUES(?,'import',?,'done')",
                params![id, brief],
            )?;
            tx.execute(
                "INSERT INTO events(job,owner,action,note,digest) VALUES(?,'import','done',?,?)",
                params![id, brief, digest],
            )?;
        }
        tx.commit()?;
        records::run(db, Action::Index { path })?;
        println!("Completed handoff {id}");
    }
    Ok(())
}

pub fn schedule(root: &Path, remove: bool, apply: bool) -> Result<()> {
    let root = std::path::absolute(root)?;
    let exe = root.join(setup::binary());
    ensure!(exe.is_file(), "missing workspace CLI");
    let name = format!(
        "veebzy-{}",
        &format!(
            "{:x}",
            Sha256::digest(root.canonicalize()?.as_os_str().as_encoded_bytes())
        )[..16]
    );
    let action = if remove { "Remove" } else { "Install" };
    println!(
        "{action} {name}: {:?} -C {:?} run-checks every 5 minutes ({})",
        exe,
        root,
        env::consts::OS
    );
    if !apply {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let mut task = Command::new("schtasks.exe");
        if remove {
            task.args(["/Delete", "/TN", &name, "/F"]);
        } else {
            let root_s = root.to_str().context("expected UTF-8 root")?;
            let exe_s = exe.to_str().context("expected UTF-8 binary")?;
            ensure!(
                !root_s.contains(['\n', '\r', '"', '%', '<', '>', '&', '|', '^'])
                    && !exe_s.contains(['\n', '\r', '"', '%', '<', '>', '&', '|', '^']),
                "choose a simple task path without shell metacharacters"
            );
            let cmd = format!("\"{exe_s}\" -C \"{root_s}\" run-checks");
            ensure!(
                cmd.len() <= 260,
                "scheduled task command exceeds Windows Task Scheduler 260-character /TR limit"
            );
            task.args([
                "/Create", "/SC", "MINUTE", "/MO", "5", "/TN", &name, "/TR", &cmd, "/IT",
            ]);
        }
        ensure!(task.status()?.success(), "Task Scheduler failed");
    }
    #[cfg(unix)]
    {
        let home = PathBuf::from(env::var_os("HOME").context("missing HOME")?);
        let run = |tool: &str, args: &[&str]| -> Result<()> {
            ensure!(
                Command::new(tool).args(args).status()?.success(),
                "{tool} failed"
            );
            Ok(())
        };
        let root = root.to_str().context("expected UTF-8 root")?;
        let exe = exe.to_str().context("expected UTF-8 binary")?;
        ensure!(
            !root.contains(['\n', '\r', '"', '\\', '%', '$', '<', '>', '&']),
            "choose a simple task path"
        );
        if cfg!(target_os = "macos") {
            let path = home
                .join("Library/LaunchAgents")
                .join(format!("{name}.plist"));
            let file = path.to_str().context("expected UTF-8 path")?;
            if remove {
                run("launchctl", &["unload", file])?;
                fs::remove_file(path)?;
            } else {
                fs::create_dir_all(path.parent().unwrap())?;
                write!(
                    fs::File::create_new(&path)?,
                    r#"<plist version="1.0"><dict><key>Label</key><string>{name}</string><key>ProgramArguments</key><array><string>{exe}</string><string>-C</string><string>{root}</string><string>run-checks</string></array><key>StartInterval</key><integer>300</integer></dict></plist>"#
                )?;
                run("launchctl", &["load", file])?;
            }
        } else {
            let dir = home.join(".config/systemd/user");
            let timer = format!("{name}.timer");
            let service = dir.join(format!("{name}.service"));
            if remove {
                run("systemctl", &["--user", "disable", "--now", &timer])?;
                fs::remove_file(service)?;
                fs::remove_file(dir.join(timer))?;
                run("systemctl", &["--user", "daemon-reload"])?;
            } else {
                fs::create_dir_all(&dir)?;
                writeln!(
                    fs::File::create_new(service)?,
                    "[Service]\nType=oneshot\nExecStart=\"{exe}\" -C \"{root}\" run-checks"
                )?;
                writeln!(
                    fs::File::create_new(dir.join(&timer))?,
                    "[Timer]\nOnStartupSec=5min\nOnUnitActiveSec=5min\n[Install]\nWantedBy=timers.target"
                )?;
                run("systemctl", &["--user", "daemon-reload"])?;
                run("systemctl", &["--user", "enable", "--now", &timer])?;
            }
        }
    }
    Ok(())
}
