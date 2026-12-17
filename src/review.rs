// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::fmt::Write;

#[derive(clap::Args, Default)]
#[group(multiple = false)]
pub struct Options {
    /// Record this review. Only complete reviews advance the comparison point
    #[arg(long)]
    save: bool,
    /// Print the most recent saved report
    #[arg(long)]
    last: bool,
    /// Suppress this proposal until another incident changes its evidence
    #[arg(long)]
    decline: Option<String>,
}

impl Options {
    pub fn readonly(&self) -> bool {
        !self.save && self.decline.is_none()
    }
}

pub fn run(db: &mut Connection, options: Options) -> Result<()> {
    if options.last {
        let body: String = db
            .query_row(
                "SELECT body FROM reviews ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .context("no saved review yet")?;
        print!("{body}");
        return Ok(());
    }
    audit(db, options, None)
}

pub fn brief(db: &Connection) -> Result<()> {
    if let Some(header) = db
        .query_row(
            "SELECT substr(body,1,instr(body,char(10))-1) FROM reviews ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?
    {
        println!("{header} · veebzy review --last");
    }
    Ok(())
}

pub fn due(db: &mut Connection) -> Result<()> {
    let friday: Option<String> = db
        .query_row(
            "SELECT day FROM (SELECT date('now','localtime','-6 days','weekday 5') day)
         WHERE day >= (SELECT enrolled FROM automation)
         AND NOT EXISTS(SELECT 1 FROM reviews WHERE friday=day AND complete=1)",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if friday.is_some() {
        audit(
            db,
            Options {
                save: true,
                ..Default::default()
            },
            friday,
        )?;
    }
    Ok(())
}

fn audit(db: &mut Connection, options: Options, friday: Option<String>) -> Result<()> {
    let tx = db.transaction_with_behavior(if options.readonly() {
        TransactionBehavior::Deferred
    } else {
        TransactionBehavior::Immediate
    })?;
    let (stamp,last,cut,checks,jobs):(String,i64,i64,i64,i64)=tx.query_row(
        "SELECT datetime('now'),coalesce((SELECT last_event FROM reviews WHERE complete=1 ORDER BY id DESC LIMIT 1),0),
         coalesce((SELECT max(id) FROM signals),0),
         (SELECT count(*) FROM observations WHERE at>=unixepoch('now','-30 days')),
         (SELECT count(*) FROM events WHERE action='done' AND at>=unixepoch('now','-30 days'))",[],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    let mut findings = String::new();
    let mut complete = !tx
        .prepare("SELECT 1 FROM automation WHERE incomplete=1")?
        .exists([])?;
    if !complete {
        writeln!(
            findings,
            "Incomplete collection: inspect run-checks errors."
        )?;
    }
    let mut health = tx.prepare(
        "SELECT s.id,o.state='failed' AND o.at+s.minutes*60>unixepoch() FROM systems s LEFT JOIN observations o ON o.id=(
            SELECT id FROM observations WHERE system=s.id ORDER BY at DESC,id DESC LIMIT 1)
         WHERE o.id IS NULL OR o.state<>'ok' OR o.at+s.minutes*60<=unixepoch() ORDER BY s.id",
    )?;
    for row in health.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<bool>>(1)?))
    })? {
        let (system, failed) = row?;
        if failed == Some(true) {
            writeln!(
                findings,
                "Currently failing: {system}. Inspect `veebzy history {system}`."
            )?;
        } else {
            complete = false;
            writeln!(findings, "Missing, unknown or stale check: {system}")?;
        }
    }
    drop(health);
    let mut issues=tx.prepare(
        "SELECT 'Expired hold: '||id FROM jobs WHERE state='active' AND deadline<=unixepoch()
         UNION ALL SELECT 'Unconfirmed hook delivery: '||id FROM signals WHERE delivery='uncertain'
         UNION ALL SELECT 'Check agent receipt: '||job FROM dispatches WHERE state IN ('uncertain','settling','archiving','held')
         UNION ALL SELECT 'Missing watched file: '||path FROM watches WHERE digest IS NULL
         UNION ALL SELECT kind||': '||source||' ('||count(*)||')' FROM signals WHERE id>? GROUP BY kind,source")?;
    for row in issues.query_map([last], |r| r.get::<_, String>(0))? {
        writeln!(findings, "{}", row?)?;
    }
    drop(issues);
    // A dozen failed polls during one outage are one incident. Unknown is not recovery.
    let mut repeats = tx.prepare(
        "WITH transitions AS (
          SELECT id,system,state,at,lag(state) OVER (PARTITION BY system ORDER BY at,id) AS prior
          FROM observations WHERE state IN ('ok','failed'))
         SELECT system,count(*),max(id) FROM transitions
         WHERE state='failed' AND prior IS NOT 'failed' AND at>=unixepoch('now','-7 days')
         GROUP BY system HAVING count(*)>1 ORDER BY system",
    )?;
    let mut declined = false;
    for row in repeats.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })? {
        let (system, count, receipt) = row?;
        let basis = format!("{:x}", Sha256::digest(format!("repeat:{system}:{receipt}")));
        let key = &basis[..16];
        writeln!(
            findings,
            "{system}: {count} incidents in 7 days; latest failure #{receipt}."
        )?;
        if options.decline.as_deref() == Some(key) {
            tx.execute("INSERT INTO declined(basis) VALUES(?)", [key])?;
            declined = true;
        }
        if !tx
            .prepare("SELECT 1 FROM declined WHERE basis=?")?
            .exists([key])?
        {
            writeln!(
                findings,
                "Proposal {key} Compare {system} failure receipts and dependency changes. Add a regression check for a confirmed cause, replay failure and recovery, then review the rule with its owner."
            )?;
        }
    }
    drop(repeats);
    if options.decline.is_some() {
        ensure!(declined, "unknown or outdated proposal; run review again");
        tx.commit()?;
        println!("Declined for the current evidence. No rules changed.");
        return Ok(());
    }
    let status = if complete {
        "Complete"
    } else {
        "Incomplete; last complete baseline retained"
    };
    let body = format!(
        "Weekly review · {stamp} UTC · {status}\n{} new events since #{last}; 30 days: {checks} checks, {jobs} completed jobs.\n{findings}",
        cut - last
    );
    if options.save {
        tx.execute(
            "INSERT OR REPLACE INTO reviews(friday,complete,last_event,body) VALUES(?,?,?,?)",
            params![friday, complete, cut, body],
        )?;
    }
    tx.commit()?;
    if friday.is_none() || !findings.is_empty() {
        print!("{body}")
    }
    Ok(())
}
