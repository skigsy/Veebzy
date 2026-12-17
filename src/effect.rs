// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! A missing reply is not evidence that nothing happened.
use super::*;
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

pub fn pending(db: &Connection, job: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT key FROM effects WHERE job=? AND state='pending'",
            [job],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn unconfirmed_run(db: &Connection, job: &str) -> Result<bool> {
    Ok(db
        .prepare(
            "SELECT 1 FROM unconfirmed_runs u JOIN jobs j ON j.id=u.job
                    WHERE u.job=? AND j.state='active'",
        )?
        .exists([job])?)
}

pub fn summary(db: &Connection, job: &str) -> Result<Option<String>> {
    if let Some(key) = pending(db, job)? {
        return Ok(Some(format!(
            "STOP: {key} unconfirmed. Ignore the old next step; use work reconcile on the host."
        )));
    }
    let mut messages = Vec::new();
    if unconfirmed_run(db, job)? {
        messages.push("Check the destination before retrying an unconfirmed command.".to_owned());
    }
    if let Some(note) = db
        .query_row::<String, _, _>(
            "SELECT note FROM events WHERE job=? AND action='receipt' ORDER BY rowid DESC LIMIT 1",
            [job],
            |r| r.get(0),
        )
        .optional()?
    {
        messages.push(format!(
            "Latest receipt: {note}. Check work show {job} before acting on older instructions."
        ));
    }
    Ok((!messages.is_empty()).then(|| messages.join(" · ")))
}

fn digest(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn next_allowed(db: &Connection, job: &str, next: &str) -> Result<bool> {
    Ok(!unconfirmed_run(db, job)? && !db.prepare(
        "SELECT 1 FROM effects WHERE job=? AND (state='pending' OR (state='applied' AND next_hash=?))"
    )?.exists(params![job,digest(next)])?)
}

fn plain(
    root: &Path,
    db: &mut Connection,
    id: &str,
    owner: &str,
    command: &[String],
    retry_safe: bool,
) -> Result<()> {
    let hash = digest(serde_json::to_vec(command)?);
    ensure!(
        !db.prepare("SELECT 1 FROM effects WHERE job=? AND command_hash=?")?
            .exists([id, &hash])?,
        "this command was guarded; use its original --once key"
    );
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let fresh = tx.execute(
        "INSERT INTO unconfirmed_runs VALUES(?,?) ON CONFLICT DO NOTHING",
        [id, &hash],
    )? == 1;
    ensure!(
        fresh || retry_safe,
        "unconfirmed command. Verify the destination; only use --retry-safe if repetition is safe"
    );
    if !fresh {
        work::event(
            &tx,
            id,
            owner,
            "retry",
            "writer confirmed safe to repeat",
            None,
        )?;
    }
    tx.commit()?;
    let status = std::process::Command::new(&command[0])
        .args(&command[1..])
        .current_dir(root)
        .status()
        .context("could not confirm foreground command; inspect it before retrying")?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    work::event(&tx, id, owner, "run", &status.to_string(), None)?;
    if status.success() {
        tx.execute(
            "DELETE FROM unconfirmed_runs WHERE job=? AND command_hash=?",
            [id, &hash],
        )?;
    }
    tx.commit()?;
    ensure!(
        status.success(),
        "foreground command failed: {status}. Check for external effects before retrying"
    );
    Ok(())
}

#[derive(serde::Deserialize)]
struct Reply {
    key: String,
    state: String,
    receipt: String,
}

fn receipt(result: &std::process::Output, key: &str, lookup: bool) -> Result<Reply> {
    ensure!(result.status.success(), "adapter failed: {}", result.status);
    let reply: Reply = serde_json::from_slice(&result.stdout).context("expected a JSON receipt")?;
    ensure!(
        reply.key == key,
        "destination returned a different operation key"
    );
    ensure!(
        reply.state == "applied" || (lookup && reply.state == "absent"),
        "destination did not confirm the outcome"
    );
    ensure!(
        !reply.receipt.trim().is_empty()
            && reply.receipt.len() <= 512
            && !reply.receipt.chars().any(char::is_control),
        "expected a short receipt reference"
    );
    Ok(reply)
}

fn reserve(
    tx: &Connection,
    id: &str,
    owner: &str,
    key: &str,
    hash: &str,
    next_hash: Option<String>,
) -> Result<Option<String>> {
    ensure!(
        !tx.prepare("SELECT 1 FROM unconfirmed_runs WHERE job=? AND command_hash=?")?
            .exists([id, hash])?,
        "this command has an unconfirmed unkeyed run; inspect the destination first"
    );
    let changed = tx.execute(
        "INSERT INTO effects(key,job,command_hash,next_hash,state) VALUES(?,?,?,?,'pending')
         ON CONFLICT(key) DO UPDATE SET state='pending',receipt=NULL,next_hash=excluded.next_hash
         WHERE job=excluded.job AND command_hash=excluded.command_hash AND state='absent'",
        params![key, id, hash, next_hash],
    )?;
    if changed == 0 {
        let prior=tx.query_row(
            "SELECT receipt FROM effects WHERE key=? AND job=? AND command_hash=? AND state='applied'",
            [key,id,hash], |r|r.get(0),
        ).optional()?.context("operation key already bound to another job or command")?;
        return Ok(Some(prior));
    }
    work::event(tx, id, owner, "intent", key, None)?;
    Ok(None)
}

pub fn run(root: &Path, db: &mut Connection, cmd: &work::Work) -> Result<()> {
    use work::Work;
    let (id, owner, key, command, lookup) = match cmd {
        Work::Run {
            id,
            owner,
            once: None,
            command,
            retry_safe,
        } => {
            work::check_active_job(db, id, owner, cmd)?;
            return plain(root, db, id, owner, command, *retry_safe);
        }
        Work::Run {
            id,
            owner,
            once: Some(key),
            command,
            ..
        } => (id, owner, key, command, false),
        Work::Reconcile {
            id,
            owner,
            key,
            command,
        } => (id, owner, key, command, true),
        _ => unreachable!(),
    };
    ensure!(
        work::valid(key) && key.starts_with(|c: char| c.is_ascii_alphanumeric()),
        "use a stable, non-secret operation key starting with a letter or digit"
    );
    let hash = digest(serde_json::to_vec(command)?);
    let next_hash = if lookup {
        None
    } else {
        handoff::read(&root.join(handoff::active(id)))?
            .and_then(|s| s.next)
            .map(digest)
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    work::check_active_job(&tx, id, owner, cmd)?;
    if lookup {
        ensure!(
            pending(&tx, id)?.as_ref() == Some(key),
            "no matching pending operation on this job"
        );
        ensure!(
            !tx.prepare("SELECT 1 FROM effects WHERE key=? AND command_hash=?")?
                .exists([key, &hash])?,
            "use a separate read-only lookup, not the original action"
        );
    } else if let Some(prior) = reserve(&tx, id, owner, key, &hash, next_hash)? {
        println!("{key} already applied: {prior}");
        return Ok(());
    }
    // Commit before the process boundary. The job lock, not a SQLite write lock,
    // spans the command; unrelated agents can continue.
    tx.commit()?;
    let mode = if lookup { "lookup" } else { "apply" };
    let mut child = std::process::Command::new(&command[0]);
    child
        .args(&command[1..])
        .current_dir(root)
        .env("VEEBZY_OPERATION_KEY", key)
        .env("VEEBZY_OPERATION_MODE", mode)
        .env_remove("VEEBZY_TOKEN");
    let output = fsutil::output_with_timeout(&mut child, Duration::from_secs(60));
    let status = match &output {
        Ok(out) => out.status.to_string(),
        Err(_) => "no exit status".into(),
    };
    let reply = match output.and_then(|out| receipt(&out, key, lookup)) {
        Ok(reply) => reply,
        Err(err) => {
            work::event(
                db,
                id,
                owner,
                "unconfirmed",
                &format!("{key} {mode}: {status}"),
                None,
            )?;
            return Err(err).with_context(||format!("{key} unconfirmed. Do not repeat; use work reconcile {id} {owner} {key} with a trusted lookup"));
        }
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure!(
        tx.execute(
            "UPDATE effects SET state=?,receipt=? WHERE key=? AND job=? AND state='pending'",
            params![reply.state, reply.receipt, key, id]
        )? == 1,
        "operation changed while awaiting receipt"
    );
    let note = format!("{key} {}: {}", reply.state, reply.receipt);
    work::event(&tx, id, owner, "receipt", &note, None)?;
    tx.commit()?;
    println!("{note}");
    Ok(())
}
