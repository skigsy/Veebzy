// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use serde_json::{Value, json};
use std::{net::SocketAddr, process::Command};

fn cli(root: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(env::current_exe()?);
    cmd.arg("-C").arg(root).args(args);
    let out = fsutil::output_with_timeout(&mut cmd, Duration::from_secs(30))?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?)
}
fn rows(db: &Connection, query: &str) -> Result<Vec<Value>> {
    let mut result = vec![];
    let mut stmt = db.prepare(query)?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        result.push(serde_json::from_str(&row.get::<_, String>(0)?)?);
    }
    Ok(result)
}
fn board(root: &Path, db: &Connection) -> Result<Value> {
    let local_work = matches!(setup::load(root)?.work, work::Backend::Local { .. });
    let mut data = {
        let tx = db.unchecked_transaction()?;
        let mut data = json!({"graph":graph::read(&tx)?,"health":rows(&tx,"SELECT json_object('id',s.id,'state',CASE WHEN o.at IS NULL THEN 'unknown' WHEN o.at+s.minutes*60<=unixepoch() THEN 'stale' ELSE o.state END,'evidence',o.evidence,'at',o.at)
            FROM systems s LEFT JOIN observations o ON o.id=(SELECT id FROM observations WHERE system=s.id ORDER BY at DESC,id DESC LIMIT 1)")?});
        if local_work {
            data["jobs"] = json!(rows(&tx,"SELECT json_object('id',j.id,'owner',owner,'state',state,'brief',brief,'seconds',deadline-unixepoch(),
                'paths',(SELECT group_concat(path,', ') FROM scopes WHERE job=j.id),
                'blockers',(SELECT group_concat(blocker,', ') FROM blockers WHERE job=j.id))
                FROM jobs j ORDER BY state IN ('active','waiting') DESC,j.rowid DESC")?);
            data["requests"] = json!(rows(
                &tx,
                "SELECT json_object('sender',sender,'recipient',recipient,'body',body) FROM requests JOIN jobs ON jobs.id=sender WHERE reply IS NULL AND state='waiting' ORDER BY asked DESC"
            )?);
        }
        tx.commit()?;
        data
    };
    // Run external work command outside any SQLite transaction.
    if !local_work {
        data["external"] = json!(cli(root, &["work", "status"])?);
    }
    Ok(data)
}
pub fn serve(root: &Path, bind: SocketAddr, db: &Connection) -> Result<()> {
    ensure!(bind.ip().is_loopback(), "dashboard requires loopback");
    net::listen(bind, |addr, h, body| {
        let host = addr.to_string();
        let hosts: Vec<&str> = h
            .lines()
            .filter_map(|l| l.split_once(':'))
            .filter(|(k, _)| k.eq_ignore_ascii_case("host"))
            .map(|(_, v)| v.trim())
            .collect();
        ensure!(
            hosts.len() == 1 && hosts[0] == host,
            "use the printed local address"
        );
        if h.starts_with("GET / HTTP/1.1\r\n") {
            return Ok(("text/html", include_str!("../assets/dashboard.html").into()));
        }
        let sec_fetch_ok = h
            .lines()
            .filter_map(|l| l.split_once(':'))
            .filter(|(k, _)| k.eq_ignore_ascii_case("sec-fetch-site"))
            .all(|(_, v)| {
                matches!(
                    v.trim().to_ascii_lowercase().as_str(),
                    "same-origin" | "none"
                )
            });
        ensure!(
            sec_fetch_ok
                && h.starts_with("POST /api HTTP/1.1\r\n")
                && h.lines()
                    .any(|l| l.eq_ignore_ascii_case("Content-Type: application/json")),
            "expected dashboard JSON"
        );
        let input: Value = serde_json::from_slice(body)?;
        let arg = || {
            input["value"]
                .as_str()
                .filter(|v| !v.trim().is_empty())
                .context("enter a value")
        };
        let result = match input["view"].as_str() {
            Some("board") => board(root, db)?,
            Some("find") => serde_json::from_str(&cli(root, &["find", "--json", "--", arg()?])?)?,
            Some("handoff") => json!(cli(root, &["handoff-read", "--", arg()?])?),
            Some("inbox") => json!(cli(root, &["work", "inbox", "--", arg()?])?),
            _ => anyhow::bail!("unknown view"),
        };
        Ok(("application/json", result.to_string()))
    })
}
