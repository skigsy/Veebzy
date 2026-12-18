// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use automation::{Policy, Route, invoke};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use work::Work;

pub fn list(db: &Connection) -> Result<()> {
    let mut stmt = db.prepare(
        "SELECT job,signal,route,state,thread,run FROM dispatches
         WHERE state IN ('queued','running','uncertain','settling','archiving','held')
            OR rowid IN (SELECT rowid FROM dispatches ORDER BY rowid DESC LIMIT 100)
         ORDER BY rowid DESC",
    )?;
    for row in stmt.query_map([], |r| {
        Ok(json!({
            "job":r.get::<_,String>(0)?, "event":r.get::<_,i64>(1)?, "route":r.get::<_,String>(2)?,
            "state":r.get::<_,String>(3)?, "thread":r.get::<_,Option<String>>(4)?, "run":r.get::<_,Option<String>>(5)?
        }))
    })? {
        println!("{}",row?);
    }
    Ok(())
}

// A recovery supersedes its failure, but an unrelated job with the same name does not.
pub fn latest(db: &Connection, r: &Route) -> Result<Option<i64>> {
    let family = match r.event.as_str() {
        "failure" | "recovered" => "health",
        "completed" => "job",
        _ => "file",
    };
    let last:Option<(i64,String)>=db.query_row(
        "SELECT id,kind FROM signals WHERE source=? AND id>=(SELECT first_event FROM automation)
         AND CASE WHEN kind IN ('failure','recovered') THEN 'health' WHEN kind='completed' THEN 'job' ELSE 'file' END=?
         ORDER BY id DESC LIMIT 1",params![r.source,family],|row|Ok((row.get(0)?,row.get(1)?))).optional()?;
    let Some((id, kind)) = last else {
        return Ok(None);
    };
    if kind != r.event {
        return Ok(None);
    }
    if family == "health" {
        let expected = if kind == "failure" { "failed" } else { "ok" };
        let fresh:Option<bool>=db.query_row(
            "SELECT o.state=? AND o.at+s.minutes*60>unixepoch() FROM observations o JOIN systems s ON s.id=o.system
             WHERE o.system=? ORDER BY o.at DESC,o.id DESC LIMIT 1",params![expected,r.source],|row|row.get(0)).optional()?;
        if fresh != Some(true) {
            return Ok(None);
        }
    }
    Ok(Some(id))
}

pub fn queue(db: &Connection, r: &Route, event: i64, key: &str) -> Result<String> {
    ensure!(
        latest(db, r)? == Some(event),
        "event no longer current or outside the approved route"
    );
    db.execute("INSERT INTO dispatches(signal,route,job,policy,state)
                VALUES(?,?,'agent-'||lower(hex(randomblob(12))),?,'queued') ON CONFLICT(signal,route) DO NOTHING",
               params![event,r.id,key])?;
    Ok(db.query_row(
        "SELECT job FROM dispatches WHERE signal=? AND route=? AND policy=?",
        params![event, r.id, key],
        |row| row.get(0),
    )?)
}

fn set(db: &Connection, job: &str, state: &str) -> Result<()> {
    ensure!(
        db.execute("UPDATE dispatches SET state=? WHERE job=?", [state, job])? == 1,
        "missing dispatch"
    );
    println!("{job}: {state}");
    Ok(())
}

fn reserve(
    root: &Path,
    db: &mut Connection,
    r: &Route,
    job: &str,
    event: i64,
    available: bool,
) -> Result<bool> {
    let state: Option<String> = db
        .query_row(
            "SELECT state FROM jobs WHERE id=? AND owner=id AND request_id=id",
            [job],
            |row| row.get(0),
        )
        .optional()?;
    let stale = latest(db, r)? != Some(event);
    if matches!(state.as_deref(), Some("done" | "cancelled")) {
        set(db, job, "closed")?;
        return Ok(false);
    }
    if stale {
        if state.is_some() {
            work::run(
                db,
                root,
                Work::Cancel {
                    id: job.into(),
                    owner: job.into(),
                    reason: "event superseded before dispatch".into(),
                },
            )?;
        }
        set(db, job, "superseded")?;
        return Ok(false);
    }
    if !available {
        return Ok(false);
    }
    automation::checked_path(root, &r.scope)?;
    if state.is_none() {
        work::run(
            db,
            root,
            Work::Claim {
                id: job.into(),
                owner: job.into(),
                paths: vec![r.scope.clone()],
                brief: r.task.clone(),
                after: vec![],
                request_id: Some(job.into()),
                incident: Some(event.to_string()),
                external_ref: Some(r.id.clone()),
            },
        )?;
    } else if state.as_deref() == Some("waiting") {
        if db
            .prepare("SELECT 1 FROM blockers WHERE job=?")?
            .exists([job])?
        {
            return Ok(false);
        }
        work::run(
            db,
            root,
            Work::Start {
                id: job.into(),
                owner: job.into(),
            },
        )?;
    }
    if db
        .prepare("SELECT 1 FROM jobs WHERE id=? AND state='waiting'")?
        .exists([job])?
    {
        return Ok(false);
    }
    work::run(
        db,
        root,
        Work::Check {
            id: job.into(),
            owner: job.into(),
            path: r.scope.clone(),
        },
    )?;
    ensure!(
        automation::checked_path(root, &handoff::active(job))?.is_some_and(|f| f.is_file()),
        "missing dispatch handoff"
    );
    Ok(true)
}

fn verified(root: &Path, db: &Connection, job: &str) -> Result<bool> {
    let evidence: Option<(String, String)> = db.query_row(
        "SELECT e.digest,e.note FROM jobs j JOIN events e ON j.id=e.job WHERE j.id=? AND j.owner=j.id AND j.request_id=j.id
         AND j.state='done' AND e.action='done' AND e.digest IS NOT NULL",
        [job],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
    let Some((digest, note)) = evidence else {
        return Ok(false);
    };
    let Some(path) = automation::checked_path(root, &handoff::archived(job))? else {
        return Ok(false);
    };
    if note.trim().is_empty() || !path.is_file() {
        return Ok(false);
    }
    use sha2::{Digest, Sha256};
    let body = fs::read_to_string(path)?;
    let summary = handoff::summarize(&body);
    Ok(format!("{:x}", Sha256::digest(body.as_bytes())) == digest
        && summary.finished.is_some()
        && summary.blocked.is_none())
}

fn field<'a>(reply: &'a Value, name: &str) -> Result<&'a str> {
    reply[name]
        .as_str()
        .filter(|v| !v.trim().is_empty() && v.len() <= 512 && !v.chars().any(char::is_control))
        .with_context(|| format!("bridge requires {name}"))
}

struct Binding<'a> {
    job: &'a str,
    thread: &'a str,
    run: &'a str,
    route: &'a Route,
}
impl Binding<'_> {
    fn bind(&self, db: &Connection) -> Result<()> {
        ensure!(db.execute("UPDATE dispatches SET state='running',thread=?,run=? WHERE job=? AND state='uncertain'",
            [self.thread,self.run,self.job])?==1,"launch is not pending reconciliation");
        println!("{}: bound to {} / {}", self.job, self.thread, self.run);
        Ok(())
    }
    fn call(&self, root: &Path, p: &Policy, op: &str, revision: Option<&str>) -> Result<Value> {
        let payload = json!({"op":op,"request":self.job,"thread":self.thread,"run":self.run,
            "app":self.route.app,"revision":revision});
        let reply: Value = serde_json::from_slice(
            &invoke(root, &p.bridge, &payload).with_context(|| format!("bridge {op}"))?,
        )?;
        ensure!(
            field(&reply, "request")? == self.job
                && field(&reply, "thread")? == self.thread
                && field(&reply, "run")? == self.run,
            "bridge returned a different request, thread or run"
        );
        Ok(reply)
    }
    fn inspect(&self, root: &Path, db: &Connection, p: &Policy, previous: &str) -> Result<()> {
        let mut info = self.call(root, p, "read", None)?;
        let state = field(&info, "state")?;
        if previous == "archiving" {
            ensure!(
                state == "archived",
                "archive unconfirmed; inspect the exact thread before retrying"
            );
            return set(db, self.job, "archived");
        }
        if matches!(state, "running" | "waiting") && previous == "running" {
            return Ok(());
        }
        ensure!(
            matches!(state, "completed" | "failed" | "cancelled" | "archived"),
            "unexpected thread state; inspect before proceeding"
        );
        if state != "completed" || !verified(root, db, self.job)? {
            return set(db, self.job, "held");
        }
        let untouched = |v: &Value| {
            v["state"] == "completed"
                && v["owned"] == true
                && ["pinned", "joined", "pending", "current", "keep"]
                    .iter()
                    .all(|flag| v[flag] == false)
        };
        if !self.route.archive || !untouched(&info) {
            return set(db, self.job, "kept");
        }
        if info["settled"] == false && previous == "running" {
            let revision = field(&info, "revision")?;
            set(db, self.job, "settling")?;
            self.call(root, p, "settle", Some(revision))?;
            info = self.call(root, p, "read", None)?;
        }
        if !untouched(&info) || info["settled"] != true || !verified(root, db, self.job)? {
            return set(db, self.job, "kept");
        }
        let revision = field(&info, "revision")?;
        set(db, self.job, "archiving")?;
        self.call(root, p, "archive", Some(revision))?;
        let after = self.call(root, p, "read", None)?;
        ensure!(after["state"] == "archived", "archive was not confirmed");
        set(db, self.job, "archived")
    }
}

pub fn reconcile(
    root: &Path,
    db: &Connection,
    p: &Policy,
    key: &str,
    job: &str,
    thread: &str,
    run: &str,
) -> Result<()> {
    ensure!(!p.local_workers, "local workers have no external thread");
    let id: String = db.query_row(
        "SELECT route FROM dispatches WHERE job=? AND policy=? AND state='uncertain'",
        [job, key],
        |r| r.get(0),
    )?;
    let route = p
        .routes
        .iter()
        .find(|r| r.id == id)
        .context("missing approved route")?;
    let binding = Binding {
        job,
        thread,
        run,
        route,
    };
    ensure!(
        binding.call(root, p, "read", None)?["owned"] == true,
        "unverified thread ownership"
    );
    binding.bind(db)
}

fn launch(root: &Path, p: &Policy, r: &Route, event: i64, job: &str) -> Result<Value> {
    let payload = json!({"op":if p.local_workers {"work"} else {"launch"},
        "app":r.app,"request":job,"job":job,"owner":job,"scope":r.scope,
        "task":r.task,"event":event,"kind":r.event,"source":r.source,
        "handoff":handoff::active(job),"cli":root.join(setup::binary()),
        "instructions":"Use cli with work check JOB OWNER PATH before writes. Stay in scope. For approved external actions use work run --once with a stable key and receipt adapter. Never repeat an unconfirmed action. Verify the result, write the handoff and use work done JOB OWNER EVIDENCE. If hard proof refuses the claim because no registered or adopted system matches its paths, add --verify NAME with a registered or adopted system whose current check passes. Report blockers instead of closing. Do not change policy."});
    let output = invoke(root, &p.bridge, &payload)?;
    if p.local_workers {
        return Ok(Value::Null);
    }
    let reply: Value = serde_json::from_slice(&output)?;
    ensure!(field(&reply, "request")? == job, "launch request mismatch");
    Ok(reply)
}

pub fn tick(root: &Path, db: &mut Connection, p: &Policy, key: &str) -> Result<()> {
    if p.routes.is_empty() {
        return Ok(());
    }
    for r in &p.routes {
        if r.automatic
            && let Some(event) = latest(db, r)?
        {
            queue(db, r, event, key)?;
        }
    }
    let rows = db
        .prepare(
            "SELECT job,route,signal,state,thread,run FROM dispatches
        WHERE policy=? AND state IN ('running','settling','archiving','queued') ORDER BY state='queued',rowid",
        )?
        .query_map([key], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut batch = vec![];
    let mut errors = vec![];
    for (job, id, event, state, thread, run) in &rows {
        let route = p
            .routes
            .iter()
            .find(|r| r.id == *id)
            .context("missing approved route")?;
        if state != "queued" {
            let binding = Binding {
                job,
                thread: thread.as_deref().context("missing thread")?,
                run: run.as_deref().context("missing run")?,
                route,
            };
            if let Err(e) = binding.inspect(root, db, p, state) {
                errors.push(format!("{job}: {e:#}"))
            }
            continue;
        }
        let busy: u32 = db.query_row(
            "SELECT count(*) FROM dispatches WHERE state IN ('running','uncertain')",
            [],
            |r| r.get(0),
        )?;
        let available = busy + (batch.len() as u32) < p.parallel;
        match reserve(root, db, route, job, *event, available) {
            Ok(true) => batch.push((job, route, *event)),
            Ok(false) => (),
            Err(e) => errors.push(format!("{job}: {e:#}")),
        }
    }
    // Commit all launch intents before starting processes. Never replay a lost reply.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (job, route, event) in &batch {
        ensure!(latest(&tx,route)?==Some(*event) && tx.prepare(
            "SELECT 1 FROM jobs j JOIN scopes s ON j.id=s.job WHERE j.id=? AND j.owner=j.id AND j.state='active'
             AND j.deadline>unixepoch() AND s.path=?")?.exists(params![job,work::scope(&route.scope)?])?,
            "dispatch eligibility changed for {job}; recheck before launch");
        tx.execute("UPDATE dispatches SET state='uncertain' WHERE job=?", [job])?;
    }
    tx.commit()?;
    std::thread::scope(|scope| -> Result<()> {
        let launches = batch
            .into_iter()
            .map(|(job, r, event)| (job, r, scope.spawn(move || launch(root, p, r, event, job))))
            .collect::<Vec<_>>();
        for (job, route, handle) in launches {
            let outcome = handle
                .join()
                .map_err(|_| anyhow::anyhow!("bridge worker stopped"))?
                .and_then(|reply| {
                    if p.local_workers {
                        ensure!(
                            verified(root, db, job)?,
                            "missing verified local completion"
                        );
                        set(db, job, "completed")
                    } else {
                        Binding {
                            job,
                            thread: field(&reply, "thread")?,
                            run: field(&reply, "run")?,
                            route,
                        }
                        .bind(db)
                    }
                });
            if let Err(e) = outcome {
                errors.push(format!("{job}: uncertain launch; {e:#}"))
            }
        }
        Ok(())
    })?;
    ensure!(errors.is_empty(), "{}", errors.join("; "));
    Ok(())
}
