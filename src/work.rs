// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use anyhow::bail;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::BTreeMap;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "backend", rename_all = "lowercase", deny_unknown_fields)]
pub enum Backend {
    Local {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        require_verify: bool,
    },
    Command {
        command: Vec<String>,
    },
}
impl Default for Backend {
    fn default() -> Self {
        Self::Local {
            require_verify: false,
        }
    }
}
#[derive(Subcommand, serde::Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Work {
    /// Execute a foreground command under a live claim (host only)
    Run {
        id: String,
        owner: String,
        /// Guard an external effect by stable key. Requires a JSON receipt from the adapter
        #[arg(long)]
        #[serde(skip_serializing_if = "Option::is_none")]
        once: Option<String>,
        /// Confirm that a previous unkeyed failure was checked and is safe to repeat
        #[arg(long, conflicts_with = "once")]
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        retry_safe: bool,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Resolve a pending effect via a trusted, read-only destination lookup (host only)
    Reconcile {
        id: String,
        owner: String,
        key: String,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Reserve all paths atomically or record a waiting request with all blockers. Creates Handoffs/ID.md
    Claim {
        id: String,
        owner: String,
        #[arg(required = true)]
        paths: Vec<String>,
        #[arg(long)]
        brief: String,
        #[arg(long)]
        after: Vec<String>,
        #[arg(long)]
        request_id: Option<String>,
        #[arg(long)]
        incident: Option<String>,
        #[arg(long)]
        external_ref: Option<String>,
    },
    /// Acquire a waiting request after blockers clear
    Start { id: String, owner: String },
    /// Check ownership immediately before writing
    Check {
        id: String,
        owner: String,
        path: String,
    },
    /// Record the handoff file with a short note and renew for 30 minutes
    Checkpoint {
        id: String,
        owner: String,
        note: String,
    },
    /// Save the active handoff and named workspace files as a new revision (local only)
    Snapshot {
        id: String,
        owner: String,
        #[arg(long = "input", value_name = "PATH")]
        inputs: Vec<String>,
    },
    /// List saved revisions with recovery paths and byte sizes (local only)
    Snapshots { id: String },
    /// Verify a saved revision and recover copies in a new workspace directory (local only)
    Recover {
        id: String,
        revision: i64,
        destination: String,
    },
    /// Release a verified scope while retaining other claims
    Release {
        id: String,
        owner: String,
        path: String,
        evidence: String,
        #[arg(long)]
        keep: Vec<String>,
    },
    /// Transfer a stopped writer's claim and handoff to another thread
    Transfer {
        id: String,
        owner: String,
        next: String,
        note: String,
        /// Confirm independent stop verification for expired or interrupted jobs
        #[arg(long)]
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        writer_stopped: bool,
    },
    /// Close with verification evidence once Handoffs/ID.md says what finished
    Done {
        id: String,
        owner: String,
        evidence: String,
        /// Registered or adopted system whose current passing verify satisfies hard proof;
        /// adds to any systems matched from the claimed paths
        #[arg(long, value_name = "SYSTEM")]
        #[serde(skip_serializing_if = "Option::is_none")]
        verify: Option<String>,
    },
    /// Retire a stopped or waiting request without satisfying dependencies
    Cancel {
        id: String,
        owner: String,
        reason: String,
    },
    /// Ask every blocker of your waiting claim for what you need. Grants nothing
    Request {
        id: String,
        owner: String,
        message: String,
    },
    /// Answer a request addressed to your job
    Reply {
        id: String,
        owner: String,
        requester: String,
        message: String,
    },
    /// Attach a note to any job without taking ownership
    Note {
        id: String,
        author: String,
        text: String,
    },
    /// Read requests, replies, ready notices and new notes for an owner
    Inbox { owner: String },
    /// Read a task, its handoff summary, changed files, requests and history
    Show { id: String },
    /// List live owners, waiting requests and expired holds
    Status,
}
pub fn scope(raw: &str) -> Result<String> {
    let path = raw.replace('\\', "/").to_lowercase();
    ensure!(
        path.split('/').all(|part| !part.is_empty()
            && part.trim() == part
            && !part.ends_with('.')
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || " ._-@+".contains(c))),
        "use a simple relative path without aliases"
    );
    Ok(path)
}
fn covers(parent: &str, child: &str) -> bool {
    child == parent
        || child
            .strip_prefix(parent)
            .is_some_and(|s| s.starts_with('/'))
}
fn paths(db: &Connection, id: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT path FROM scopes WHERE job=? ORDER BY path")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
pub fn adopted_dirs(db: &Connection) -> Result<BTreeMap<String, PathBuf>> {
    let mut map = BTreeMap::new();
    let mut stmt = db.prepare("SELECT id,watch FROM systems WHERE watch IS NOT NULL")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (id, watch) = row?;
        let dir = PathBuf::from(watch);
        if dir.is_dir() {
            map.insert(id.to_lowercase(), dir);
        }
    }
    Ok(map)
}
fn details(db: &Connection, id: &str) -> Result<String> {
    let base:String=db.query_row("SELECT id||' · '||owner||' · '||CASE WHEN state='active' AND deadline<=unixepoch() THEN 'expired (held)' ELSE state END||' · '||brief||coalesce(' · request '||request_id,'')||coalesce(' · incident '||incident,'')||coalesce(' · ref '||external_ref,'')||CASE WHEN state='active' THEN ' · expires '||datetime(deadline,'unixepoch')||' UTC' ELSE '' END FROM jobs WHERE id=?",[id],|r|r.get(0))?;
    let waiting:String=db.query_row("SELECT coalesce(group_concat(j.id||'/'||j.owner,', '),'') FROM blockers b JOIN jobs j ON j.id=b.blocker WHERE b.job=? AND EXISTS(SELECT 1 FROM jobs q WHERE q.id=b.job AND q.state='waiting')",[id],|r|r.get(0))?;
    let inbox:String=db.query_row("SELECT coalesce(group_concat(j.id||'/'||j.owner,', '),'') FROM blockers b JOIN jobs j ON j.id=b.job WHERE b.blocker=? AND j.state='waiting'",[id],|r|r.get(0))?;
    let mut line = format!(
        "{base} · {} · blocked by [{waiting}] · waiting on you [{inbox}]",
        paths(db, id)?.join(", ")
    );
    if let Some(status) = effect::summary(db, id)? {
        line.push_str(&format!(" · {status}"));
    }
    Ok(line)
}
pub(super) fn event(
    db: &Connection,
    id: &str,
    owner: &str,
    action: &str,
    note: &str,
    digest: Option<&str>,
) -> Result<()> {
    ensure!(
        !note.trim().is_empty(),
        "provide a handoff or verification reference"
    );
    db.execute(
        "INSERT INTO events(job,owner,action,note,digest) VALUES(?,?,?,?,?)",
        params![id, owner, action, note, digest],
    )?;
    Ok(())
}
/// An event that also records the handoff file's current SHA-256.
fn record(
    db: &Connection,
    root: &Path,
    id: &str,
    owner: &str,
    action: &str,
    note: &str,
) -> Result<()> {
    event(
        db,
        id,
        owner,
        action,
        note,
        handoff::digest(&root.join(handoff::active(id)))?.as_deref(),
    )
}
pub fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
/// Work IDs name a handoff file, so they must also be safe file names on Windows.
pub fn file_safe(id: &str) -> bool {
    let base = id
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !id.eq_ignore_ascii_case("README")
        && !matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.ends_with(|c: char| c.is_ascii_digit()))
}
fn activate(
    db: &Connection,
    root: &Path,
    adopted: &BTreeMap<String, PathBuf>,
    id: &str,
    precomputed: Option<handoff::FileState>,
) -> Result<bool> {
    let acquired = db.execute("UPDATE jobs SET state='active',deadline=unixepoch()+1800 WHERE id=?1 AND state='waiting' AND NOT EXISTS(SELECT 1 FROM blockers WHERE job=?1)",[id])? == 1;
    if acquired {
        let files = match precomputed {
            Some(files) => files,
            None => handoff::FileState::start(root, adopted, &paths(db, id)?),
        };
        save_files(db, id, &files)?;
    }
    Ok(acquired)
}
fn exists(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.prepare("SELECT 1 FROM jobs WHERE id=?")?.exists([id])?)
}
fn lines(db: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<Vec<String>> {
    Ok(db
        .prepare(sql)?
        .query_map(args, |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Whether the handoff file still matches the digest recorded at the last transition.
fn handoff_state(db: &Connection, file: &Path, id: &str) -> Result<String> {
    let recorded: Option<(String, String, String)> = db
        .query_row(
            "SELECT digest,action,datetime(at,'unixepoch') FROM events WHERE job=? AND digest IS NOT NULL ORDER BY rowid DESC LIMIT 1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(match (handoff::digest(file)?, recorded) {
        (None, _) => "handoff missing".into(),
        (Some(_), None) => "handoff not yet recorded".into(),
        (Some(live), Some((saved, _, _))) if live == saved => "handoff current".into(),
        (Some(_), Some((_, action, at))) => format!("handoff edited since {action} {at} UTC"),
    })
}
fn save_files(db: &Connection, id: &str, files: &handoff::FileState) -> Result<()> {
    db.execute(
        "UPDATE jobs SET file_state=? WHERE id=?",
        params![serde_json::to_string(files)?, id],
    )?;
    Ok(())
}

fn changes(
    db: &Connection,
    root: &Path,
    adopted: &BTreeMap<String, PathBuf>,
    id: &str,
    keep: &[String],
) -> Result<Option<handoff::FileState>> {
    let (state, saved): (String, Option<String>) =
        db.query_row("SELECT state,file_state FROM jobs WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    if state == "waiting" {
        return Ok(Some(handoff::FileState::default()));
    }
    let Some(saved) = saved else {
        return Ok(None);
    };
    let mut files: handoff::FileState = serde_json::from_str(&saved)?;
    if state == "active" {
        files.finish(root, adopted, &paths(db, id)?, keep);
    }
    Ok(Some(files))
}

fn show(db: &Connection, root: &Path, id: &str) -> Result<()> {
    ensure!(exists(db, id)?, "unknown work {id}");
    let adopted = adopted_dirs(db)?;
    println!("{}", details(db, id)?);
    let relative = handoff::relative(db, root, id)?;
    let file = root.join(&relative);
    println!("Handoff {relative} · {}", handoff_state(db, &file, id)?);
    if let Some(s) = handoff::read(&file)? {
        println!(
            "Finished: {}",
            s.finished.as_deref().unwrap_or("not written yet")
        );
        if let Some(next) = &s.next
            && effect::next_allowed(db, id, next)?
        {
            println!("Next: {next}");
        }
        if let Some(blocked) = s.blocked.filter(|b| Some(b) != s.next.as_ref()) {
            println!("Blocked: {blocked}");
        }
    }
    match changes(db, root, &adopted, id, &[])? {
        Some(files) => println!("{}", files.describe()),
        None => println!("Changed files unavailable (no recorded baseline)"),
    }
    for line in lines(
        db,
        "SELECT 'Asked '||r.recipient||'/'||j.owner||': '||r.body||coalesce(' · reply: '||r.reply,' · no reply yet') FROM requests r JOIN jobs j ON j.id=r.recipient WHERE r.sender=?1
         UNION ALL SELECT 'Request from '||r.sender||'/'||j.owner||': '||r.body||coalesce(' · replied: '||r.reply,' · unanswered') FROM requests r JOIN jobs j ON j.id=r.sender WHERE r.recipient=?1",
        [id],
    )? {
        println!("{line}");
    }
    for line in lines(
        db,
        "SELECT datetime(at,'unixepoch')||' UTC · '||owner||' · '||action||' · '||note FROM events WHERE job=? ORDER BY rowid",
        [id],
    )? {
        println!("{line}");
    }
    Ok(())
}

/// One line per open job, then the five most recently closed, for a new chat.
pub fn handoffs(db: &Connection, root: &Path) -> Result<()> {
    let adopted = adopted_dirs(db)?;
    let mut ids = lines(
        db,
        "SELECT id FROM jobs WHERE state IN ('active','waiting') ORDER BY rowid",
        [],
    )?;
    ids.extend(lines(
        db,
        "SELECT j.id FROM jobs j WHERE j.state IN ('done','cancelled') ORDER BY (SELECT max(rowid) FROM events WHERE job=j.id) DESC LIMIT 5",
        [],
    )?);
    for id in ids {
        let (owner, state): (String, String) = db.query_row(
            "SELECT owner,CASE WHEN state='active' AND deadline<=unixepoch() THEN 'expired (held)' ELSE state END FROM jobs WHERE id=?",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let file = root.join(handoff::relative(db, root, &id)?);
        let mut line = format!(
            "{id} · {owner} · {state} · {}",
            handoff_state(db, &file, &id)?
        );
        if let Some(s) = handoff::read(&file)? {
            if let Some(finished) = s.finished {
                line.push_str(&format!(" · finished: {finished}"));
            }
            match (s.blocked, s.next) {
                (Some(blocked), _) => line.push_str(&format!(" · {blocked}")),
                (None, Some(next)) if effect::next_allowed(db, &id, &next)? => {
                    line.push_str(&format!(" · next: {next}"))
                }
                _ => {}
            }
        }
        if let Some(files) = changes(db, root, &adopted, &id, &[])? {
            line.push_str(&files.brief());
        }
        println!("{line}");
    }
    Ok(())
}

fn inbox(db: &Connection, owner: &str) -> Result<()> {
    let mut found = lines(
        db,
        "SELECT 'request · '||r.sender||'/'||s.owner||' asks '||r.recipient||' · '||r.body||' · '||datetime(r.asked,'unixepoch')||' UTC · wants '||(SELECT group_concat(path,', ') FROM scopes WHERE job=r.sender)
         FROM requests r JOIN jobs me ON me.id=r.recipient JOIN jobs s ON s.id=r.sender
         WHERE me.owner=?1 AND me.state IN ('active','waiting') AND s.state='waiting' AND r.reply IS NULL ORDER BY r.asked",
        [owner],
    )?;
    found.extend(lines(
        db,
        "SELECT 'reply · '||r.recipient||'/'||o.owner||' to '||r.sender||' · '||r.reply
         FROM requests r JOIN jobs me ON me.id=r.sender JOIN jobs o ON o.id=r.recipient
         WHERE me.owner=?1 AND me.state='waiting' AND r.reply IS NOT NULL ORDER BY r.answered",
        [owner],
    )?);
    found.extend(lines(
        db,
        "SELECT 'ready · '||id||' · blockers cleared. Run work start '||id||' '||owner||', then check and reread the target'
         FROM jobs j WHERE owner=?1 AND state='waiting' AND NOT EXISTS(SELECT 1 FROM blockers WHERE job=j.id) ORDER BY rowid",
        [owner],
    )?);
    found.extend(lines(
        db,
        "SELECT 'note · '||e.owner||' on '||e.job||' · '||e.note FROM events e JOIN jobs j ON j.id=e.job
         WHERE j.owner=?1 AND j.state IN ('active','waiting') AND e.action='note' AND e.owner<>?1
         AND e.rowid>coalesce((SELECT max(rowid) FROM events WHERE job=e.job AND owner=?1),0) ORDER BY e.rowid",
        [owner],
    )?);
    if found.is_empty() {
        println!("Inbox empty for {owner}");
    }
    for line in found {
        println!("{line}");
    }
    Ok(())
}

fn external(root: &Path, command: &[String], cmd: &Work) -> Result<()> {
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
        thread,
        time::Instant,
    };
    let mut child = Command::new(command.first().context("empty work adapter")?)
        .args(&command[1..])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("start work adapter")?;
    let input = serde_json::to_string(cmd)?;
    if let Some(mut stdin) = child.stdin.take() {
        writeln!(stdin, "{input}")?;
    }
    let mut out_pipe = child.stdout.take().context("missing stdout")?;
    let mut err_pipe = child.stderr.take().context("missing stderr")?;
    let out_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out_pipe.read_to_end(&mut buf);
        buf
    });
    let err_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err_pipe.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = out_thread.join();
            let _ = err_thread.join();
            bail!("work adapter timed out after 120s");
        }
        thread::sleep(Duration::from_millis(20));
    };
    let stdout = out_thread.join().unwrap_or_default();
    let _stderr = err_thread.join().unwrap_or_default();
    ensure!(status.success(), "work adapter exited {status}");
    let result: serde_json::Value = serde_json::from_slice(&stdout)?;
    ensure!(
        result["ok"] == true,
        "{}",
        result["error"]
            .as_str()
            .unwrap_or("adapter declined request")
    );
    println!(
        "{}",
        result["output"]
            .as_str()
            .context("adapter response requires output")?
    );
    Ok(())
}

pub(super) fn check_active_job(
    db: &Connection,
    id: &str,
    owner: &str,
    cmd: &Work,
) -> Result<String> {
    use Work::*;
    let (state, live): (String, bool) = db
        .query_row(
            "SELECT state, deadline>unixepoch() FROM jobs WHERE id=? AND owner=?",
            [id, owner],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("unknown work or wrong owner")?;
    ensure!(
        matches!(state.as_str(), "waiting" | "active"),
        "ticket closed"
    );
    if !matches!(
        cmd,
        Start { .. } | Cancel { .. } | Request { .. } | Reply { .. }
    ) {
        ensure!(
            state == "active",
            "waiting for ownership. Run work start when ready"
        )
    }
    if !live
        && !matches!(
            cmd,
            Checkpoint { .. }
                | Start { .. }
                | Cancel { .. }
                | Request { .. }
                | Reply { .. }
                | Transfer {
                    writer_stopped: true,
                    ..
                }
        )
    {
        bail!("expired hold. Confirm the writer and checkpoint, or transfer with --writer-stopped")
    }
    if let Some(key) = effect::pending(db, id)?
        && !matches!(
            cmd,
            Reconcile { .. }
                | Transfer {
                    writer_stopped: true,
                    ..
                }
                | Checkpoint { .. }
                | Snapshot { .. }
                | Request { .. }
                | Reply { .. }
        )
    {
        bail!("{key} unconfirmed: reconcile on the host or transfer with --writer-stopped")
    }
    if matches!(
        cmd,
        Transfer {
            writer_stopped: false,
            ..
        }
    ) && effect::unconfirmed_run(db, id)?
    {
        bail!(
            "unconfirmed command: verify the writer stopped before transfer with --writer-stopped"
        );
    }
    Ok(state)
}

fn verify_hint(system: &str) -> Option<String> {
    if system
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        Some(format!("veebzy verify {system} -- COMMAND"))
    } else if system
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_. ".contains(c))
    {
        Some(format!("veebzy verify \"{system}\" -- COMMAND"))
    } else {
        None
    }
}

/// Hard-proof closure: every registered or adopted system matching a claimed
/// scope, plus any system named with `--verify`, needs a current passing verify
/// observation recorded during this job's ownership. Health observations from
/// probes or manual observes never satisfy or replace the latest verify.
fn require_verified_closure(
    db: &Connection,
    id: &str,
    explicit: Option<&str>,
    workspace_requires: bool,
) -> Result<()> {
    let scopes = paths(db, id)?;
    let systems: Vec<String> = lines(db, "SELECT id FROM systems ORDER BY id", [])?;
    let mut matched = std::collections::BTreeSet::new();
    for scope in &scopes {
        for system in &systems {
            let lower = system.to_lowercase();
            if *scope == lower
                || scope
                    .strip_prefix(&lower)
                    .is_some_and(|rest| rest.starts_with('/'))
            {
                matched.insert(system.clone());
            }
        }
    }
    if let Some(name) = explicit {
        let name = name.trim();
        ensure!(
            !name.is_empty(),
            "provide a verify system name for --verify"
        );
        ensure!(
            systems.iter().any(|system| system == name),
            "unknown verify system {name}. Register or adopt it first, or check the exact name with veebzy report"
        );
        matched.insert(name.to_owned());
    }
    ensure!(
        !matched.is_empty(),
        "hard proof is on (work.require_verify), but no registered or adopted system covers the claimed paths: {}. Adopt or register the project, pass --verify NAME to work done with a registered or adopted system, or remove work.require_verify from .veebzy/config.json",
        scopes.join(", ")
    );
    let (start, started): (Option<i64>, Option<String>) = db.query_row(
        "SELECT max(at), datetime(max(at),'unixepoch') FROM events WHERE job=? AND action IN ('claimed','start')",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let start = start.context("missing ownership start for hard proof")?;
    let started = started.unwrap_or_default();
    let mut problems = Vec::new();
    let mut fixes = Vec::new();
    let mut manual_fixes = Vec::new();
    for system in &matched {
        let latest: Option<(String, String, i64, i64, bool, String)> = db
            .query_row(
                "SELECT o.state, o.evidence, o.at, s.minutes, o.at + s.minutes*60 > unixepoch(), datetime(o.at,'unixepoch')
                 FROM observations o JOIN systems s ON s.id=o.system
                 WHERE o.system=? AND o.kind='verify'
                 ORDER BY o.at DESC, o.id DESC LIMIT 1",
                [system],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((state, evidence, at, minutes, current, when)) = latest else {
            match verify_hint(system) {
                Some(hint) => fixes.push(hint),
                None => manual_fixes.push(system.clone()),
            }
            problems.push(format!("{system}: no verify recorded"));
            continue;
        };
        let reason = if state != "ok" {
            format!("latest verify is {state} at {when} UTC ({evidence})")
        } else if at < start {
            format!("latest ok verify predates this job's ownership start at {started} UTC")
        } else if !current {
            format!("latest ok verify is stale for its {minutes}-minute check window")
        } else {
            continue;
        };
        match verify_hint(system) {
            Some(hint) => fixes.push(hint),
            None => manual_fixes.push(system.clone()),
        }
        problems.push(format!("{system}: {reason}"));
    }
    let reason = if workspace_requires {
        "hard proof is on (work.require_verify)"
    } else {
        "hard proof is on for this job via --verify"
    };
    let disable = if workspace_requires {
        " Remove work.require_verify from .veebzy/config.json only if this workspace no longer wants hard proof."
    } else {
        ""
    };
    let mut advice = String::new();
    if !fixes.is_empty() {
        advice.push_str(&format!("Run {}, then retry.", fixes.join(" and ")));
    }
    if !manual_fixes.is_empty() {
        if !advice.is_empty() {
            advice.push(' ');
        }
        advice.push_str(&format!(
            "For {}, pass the exact system ID from `veebzy report` to `veebzy verify` with COMMAND; the ID contains shell-special characters.",
            manual_fixes.join(", ")
        ));
    }
    ensure!(
        problems.is_empty(),
        "{reason}, so work done stays blocked:\n  {}\n{advice}{disable}",
        problems.join("\n  ")
    );
    Ok(())
}

pub fn run(db: &mut Connection, root: &Path, cmd: Work) -> Result<()> {
    use Work::*;
    let explicit_verify = match &cmd {
        Done { verify, .. } => verify.clone(),
        _ => None,
    };
    if let Some(name) = &explicit_verify {
        ensure!(
            !name.trim().is_empty(),
            "provide a verify system name for --verify"
        );
    }
    let work = setup::load(root)?.work;
    let require_verify = matches!(
        work,
        Backend::Local {
            require_verify: true
        }
    );
    if let Backend::Command { command } = work {
        ensure!(
            !matches!(
                cmd,
                Run { once: Some(_), .. }
                    | Run {
                        retry_safe: true,
                        ..
                    }
                    | Reconcile { .. }
                    | Transfer {
                        writer_stopped: true,
                        ..
                    }
            ),
            "guarded actions and interrupted transfers require the local work ledger"
        );
        ensure!(
            !matches!(cmd, Snapshot { .. } | Snapshots { .. } | Recover { .. }),
            "job snapshots require a local work ledger"
        );
        ensure!(
            !db.prepare("SELECT 1 FROM jobs WHERE state IN ('active','waiting')")?
                .exists([])?,
            "resolve local claims before switching backends"
        );
        return external(root, &command, &cmd);
    }

    // Read-only commands use deferred reads (never BEGIN IMMEDIATE) and keep disk I/O lock-free.
    match &cmd {
        Status => {
            for job in lines(
                db,
                "SELECT id FROM jobs WHERE state IN ('active','waiting') ORDER BY rowid",
                [],
            )? {
                println!("{}", details(db, &job)?)
            }
            return Ok(());
        }
        Show { id } => return show(db, root, id),
        Snapshots { id } => {
            ensure!(exists(db, id)?, "unknown work {id}");
            return evidence::list(db, id);
        }
        Recover {
            id,
            revision,
            destination,
        } => {
            return evidence::recover(db, root, id, *revision, destination);
        }
        Inbox { owner } => return inbox(db, owner),
        Check { id, owner, path } => {
            check_active_job(db, id, owner, &cmd)?;
            let requested = scope(path)?;
            ensure!(
                paths(db, id)?.iter().any(|p| covers(p, &requested)),
                "path outside claim"
            );
            println!("{}", details(db, id)?);
            return Ok(());
        }
        _ => {}
    }

    let lock_path = match &cmd {
        Run { id, .. }
        | Reconcile { id, .. }
        | Snapshot { id, .. }
        | Transfer { id, .. }
        | Release { id, .. }
        | Cancel { id, .. }
        | Done { id, .. } => {
            ensure!(valid(id) && file_safe(id), "invalid work id");
            Some(root.join(format!(".veebzy/run-{id}.lock")))
        }
        _ => None,
    };
    let mut lock_guard = if let Some(ref p) = lock_path {
        let lock = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(p)?;
        lock.try_lock().context("foreground job still running")?;
        Some(lock)
    } else {
        None
    };

    if matches!(cmd, Run { .. } | Reconcile { .. }) {
        return effect::run(root, db, &cmd);
    }

    let adopted = adopted_dirs(db)?;

    // Perform potentially large disk reads/hashing *before* opening BEGIN IMMEDIATE.
    let pre_staged_snapshot = if let Snapshot { id, owner, inputs } = &cmd {
        check_active_job(db, id, owner, &cmd)?;
        Some(evidence::stage(root, &adopted, id, inputs)?)
    } else {
        None
    };
    let pre_claim_baseline = if let Claim {
        paths: raw_paths, ..
    } = &cmd
    {
        let normalized = raw_paths
            .iter()
            .map(|p| scope(p))
            .collect::<Result<Vec<_>>>()?;
        Some(handoff::FileState::start(root, &adopted, &normalized))
    } else {
        None
    };
    let pre_start_baseline = if let Start { id, owner } = &cmd {
        check_active_job(db, id, owner, &cmd)?;
        Some(handoff::FileState::start(root, &adopted, &paths(db, id)?))
    } else {
        None
    };
    let pre_finished_files = match &cmd {
        Release {
            id,
            owner,
            path,
            keep,
            ..
        } => {
            check_active_job(db, id, owner, &cmd)?;
            let p = scope(path)?;
            let mut retained = paths(db, id)?;
            retained.retain(|s| s != &p);
            for child in keep {
                retained.push(scope(child)?);
            }
            changes(db, root, &adopted, id, &retained)?
        }
        Done { id, owner, .. } | Cancel { id, owner, .. } => {
            check_active_job(db, id, owner, &cmd)?;
            changes(db, root, &adopted, id, &[])?
        }
        _ => None,
    };

    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut scaffold_after_commit: Option<(String, String)> = None;
    let mut archive_after_commit: Option<String> = None;

    let id = match &cmd {
        Note { id, author, text } => {
            ensure!(valid(author), "use a short author ID");
            ensure!(exists(&tx, id)?, "unknown work {id}");
            let seen = tx
                .prepare(
                    "SELECT 1 FROM events WHERE job=? AND owner=? AND action='note' AND note=?",
                )?
                .exists(params![id, author, text])?;
            if !seen {
                event(&tx, id, author, "note", text, None)?;
            }
            id
        }
        Claim {
            id,
            owner,
            paths: raw_paths,
            brief,
            after,
            request_id,
            incident,
            external_ref,
        } => {
            ensure!(!brief.trim().is_empty(), "provide a brief");
            ensure!(
                valid(id) && valid(owner),
                "use short unique thread and work IDs"
            );
            ensure!(
                file_safe(id),
                "start the work ID with a letter or digit and avoid README and device names such as con or nul"
            );
            ensure!(
                !tx.prepare("SELECT 1 FROM jobs WHERE lower(id)=lower(?)")?
                    .exists([id])?,
                "ID already registered. Work IDs ignore case. Read work show before resuming"
            );
            ensure!(
                [request_id, incident, external_ref]
                    .into_iter()
                    .flatten()
                    .all(|v| !v.trim().is_empty()),
                "empty work metadata"
            );
            setup::check_dir(&root.join(handoff::DIR))?;
            tx.execute(
                "INSERT INTO jobs(id,owner,brief,state,request_id,incident,external_ref) VALUES(?,?,?,'waiting',?,?,?)",
                params![id, owner, brief, request_id, incident, external_ref],
            )
            .context("ID already registered. Read work show before resuming")?;
            for path in raw_paths {
                tx.execute("INSERT INTO scopes VALUES(?,?)", params![id, scope(path)?])?;
            }
            for dependency in after {
                ensure!(id != dependency, "self dependency");
                tx.execute("INSERT INTO needs VALUES(?,?)", [id, dependency])
                    .context("prerequisites must already exist")?;
            }
            let state = if activate(&tx, root, &adopted, id, pre_claim_baseline)? {
                "claimed"
            } else {
                "requested"
            };
            let initial_digest = handoff::initial_digest(root, id, brief)?;
            event(
                &tx,
                id,
                owner,
                state,
                &format!("{brief} · paths {raw_paths:?} · after {after:?}"),
                Some(&initial_digest),
            )?;
            scaffold_after_commit = Some((id.clone(), brief.clone()));
            id
        }
        Start { id, owner }
        | Checkpoint { id, owner, .. }
        | Snapshot { id, owner, .. }
        | Release { id, owner, .. }
        | Transfer { id, owner, .. }
        | Done { id, owner, .. }
        | Cancel { id, owner, .. }
        | Request { id, owner, .. }
        | Reply { id, owner, .. } => {
            let state = check_active_job(&tx, id, owner, &cmd)?;
            match &cmd {
                Start { .. } => {
                    ensure!(
                        activate(&tx, root, &adopted, id, pre_start_baseline)?,
                        "cannot start · {}",
                        details(&tx, id)?
                    );
                    event(&tx, id, owner, "start", "acquired", None)?;
                }
                Checkpoint { note, .. } => {
                    tx.execute("UPDATE jobs SET deadline=unixepoch()+1800 WHERE id=?", [id])?;
                    record(&tx, root, id, owner, "checkpoint", note)?;
                }
                Snapshot { inputs, .. } => {
                    let staged = pre_staged_snapshot.context("missing staged snapshot")?;
                    let (revision, digest) = evidence::store(&tx, id, staged)?;
                    let note = format!(
                        "revision {revision} · handoff and {} input(s)",
                        inputs.len()
                    );
                    event(&tx, id, owner, "snapshot", &note, Some(&digest))?;
                    tx.commit()?;
                    println!(
                        "Saved {note}. Recover with: veebzy work recover {id} {revision} NEW_FOLDER"
                    );
                    return Ok(());
                }
                Transfer {
                    next,
                    note,
                    writer_stopped,
                    ..
                } => {
                    ensure!(!note.trim().is_empty(), "provide a handoff");
                    ensure!(valid(next) && owner != next, "supply a different thread ID");
                    tx.execute(
                        "UPDATE jobs SET owner=?,deadline=unixepoch()+1800 WHERE id=?",
                        [next, id],
                    )?;
                    if *writer_stopped {
                        // A takeover is not a checkpoint of the interrupted writer's draft.
                        event(
                            &tx,
                            id,
                            owner,
                            "transfer",
                            &format!("{next} · writer stopped · {note}"),
                            None,
                        )?;
                    } else {
                        record(
                            &tx,
                            root,
                            id,
                            owner,
                            "transfer",
                            &format!("{next} · {note}"),
                        )?;
                    }
                }
                Release {
                    path,
                    evidence,
                    keep,
                    ..
                } => {
                    let p = scope(path)?;
                    if let Some(files) = pre_finished_files {
                        save_files(&tx, id, &files)?;
                    }
                    ensure!(
                        tx.execute("DELETE FROM scopes WHERE job=? AND path=?", [id, &p])? == 1,
                        "scope not held"
                    );
                    for child in keep {
                        let child = scope(child)?;
                        ensure!(
                            covers(&p, &child) && child != p,
                            "retain a strict child only"
                        );
                        tx.execute("INSERT INTO scopes VALUES(?,?)", [id, &child])?;
                    }
                    ensure!(!paths(&tx, id)?.is_empty(), "use done for the final path");
                    ensure!(!evidence.trim().is_empty(), "provide evidence");
                    event(
                        &tx,
                        id,
                        owner,
                        "release",
                        &format!("{p} · retained {keep:?} · {evidence}"),
                        None,
                    )?;
                }
                Done { evidence, .. }
                | Cancel {
                    reason: evidence, ..
                } => {
                    let done = matches!(cmd, Done { .. });
                    if done {
                        ensure!(
                            handoff::read(&root.join(handoff::active(id)))?
                                .is_some_and(|s| s.finished.is_some()),
                            "write what finished at the top of {} before closing. Put checks under ## Verification and the next action under ## Next",
                            handoff::active(id)
                        );
                        if require_verify || explicit_verify.is_some() {
                            require_verified_closure(
                                &tx,
                                id,
                                explicit_verify.as_deref(),
                                require_verify,
                            )?;
                        }
                    }
                    handoff::archive_check(root, id)?;
                    let state = if done { "done" } else { "cancelled" };
                    if let Some(files) = pre_finished_files {
                        save_files(&tx, id, &files)?;
                    }
                    tx.execute("UPDATE jobs SET state=? WHERE id=?", [state, id])?;
                    record(&tx, root, id, owner, state, evidence)?;
                    archive_after_commit = Some(id.clone());
                }
                Request { message, .. } => {
                    ensure!(
                        state == "waiting",
                        "send requests from a waiting claim. Your claim already holds its paths"
                    );
                    ensure!(!message.trim().is_empty(), "say what you need");
                    let blockers: Vec<String> = lines(
                        &tx,
                        "SELECT DISTINCT b.blocker||'/'||j.owner FROM blockers b JOIN jobs j ON j.id=b.blocker WHERE b.job=? ORDER BY 1",
                        [id],
                    )?;
                    ensure!(
                        !blockers.is_empty(),
                        "nothing blocks this claim. Run work start"
                    );
                    tx.execute(
                        "INSERT INTO requests(sender,recipient,body) SELECT DISTINCT ?1,blocker,?2 FROM blockers WHERE job=?1
                         ON CONFLICT(sender,recipient) DO UPDATE SET
                         reply=CASE WHEN body=excluded.body THEN reply END,
                         answered=CASE WHEN body=excluded.body THEN answered END,
                         body=excluded.body, asked=unixepoch()",
                        params![id, message],
                    )?;
                    event(
                        &tx,
                        id,
                        owner,
                        "request",
                        &format!("asked {}: {message}", blockers.join(", ")),
                        None,
                    )?;
                }
                Reply {
                    requester, message, ..
                } => {
                    ensure!(!message.trim().is_empty(), "write a reply");
                    ensure!(
                        tx.execute(
                            "UPDATE requests SET reply=?1, answered=unixepoch() WHERE sender=?2 AND recipient=?3",
                            params![message, requester, id],
                        )? == 1,
                        "no request from {requester} to {id}. Read work inbox {owner}"
                    );
                    event(
                        &tx,
                        id,
                        owner,
                        "reply",
                        &format!("to {requester}: {message}"),
                        None,
                    )?;
                }
                _ => unreachable!(),
            }
            id
        }
        _ => unreachable!(),
    };
    let receipt = details(&tx, id)?;
    let pre_archive_state = matches!(
        cmd,
        Checkpoint { .. } | Transfer { .. } | Done { .. } | Cancel { .. }
    )
    .then(|| handoff_state(&tx, &root.join(handoff::active(id)), id))
    .transpose()?;
    tx.commit()?;

    if let Some((job_id, brief)) = scaffold_after_commit {
        handoff::scaffold(root, &job_id, &brief)?;
    }
    if let Some(job_id) = archive_after_commit {
        handoff::archive(root, &job_id)?;
        drop(lock_guard.take());
        if let Some(p) = lock_path {
            let _ = fs::remove_file(p);
        }
    }

    println!("{receipt}");
    let final_state = if matches!(cmd, Claim { .. }) {
        Some(handoff_state(db, &root.join(handoff::active(id)), id)?)
    } else {
        pre_archive_state
    };
    if let Some(state) = final_state {
        println!("Handoff {} · {state}", handoff::relative(db, root, id)?);
    }
    Ok(())
}
