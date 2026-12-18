// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::{process::Command, time::Instant};

/// The most text files one folder sweep reads.
const MAX_FILES: usize = 20_000;
/// Changed text held in memory before a sweep writes it in one transaction.
const BATCH: usize = 16 * 1024 * 1024;

/// Read a document. The digest covers the raw bytes for structured citation
/// verification. The text drops a UTF-8 byte order mark so offsets count from
/// the first visible character.
fn read(path: &Path) -> Result<(String, String)> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let file = fs::File::open(path)?;
    let meta = file.metadata()?;
    ensure!(meta.is_file(), "select a regular document");
    ensure!(meta.len() <= LIMIT, "select a document up to 4 MiB");
    let mut text = String::new();
    file.take(LIMIT + 1)
        .read_to_string(&mut text)
        .context("save the document as UTF-8")?;
    ensure!(text.len() as u64 <= LIMIT, "select a document up to 4 MiB");
    let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
    match text.strip_prefix('\u{feff}') {
        Some(rest) => Ok((rest.to_owned(), digest)),
        None => Ok((text, digest)),
    }
}
fn indexable(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        ["md", "markdown", "txt"]
            .iter()
            .any(|e| s.eq_ignore_ascii_case(e))
    })
}
fn utf8(path: &Path) -> Result<&str> {
    path.to_str().context("expected a UTF-8 path")
}
/// Replace one document's lines, or drop it when `found` is None. Returns
/// whether the document was indexed before.
fn store(tx: &Transaction, key: &str, found: Option<&(String, String)>) -> Result<bool> {
    tx.execute("DELETE FROM lines WHERE path=?", [key])?;
    let old = tx.execute("DELETE FROM documents WHERE path=?", [key])? == 1;
    if let Some((text, digest)) = found {
        tx.execute("INSERT INTO documents VALUES(?,?)", params![key, digest])?;
        let mut insert = tx.prepare_cached("INSERT INTO lines VALUES(?,?,?)")?;
        for (i, line) in text.lines().enumerate() {
            if !line.trim().is_empty() {
                insert.execute(params![line, key, i as i64 + 1])?;
            }
        }
    }
    Ok(old)
}
fn flush(db: &mut Connection, pending: &mut Vec<(String, Option<(String, String)>)>) -> Result<()> {
    let tx = db.transaction()?;
    for (key, found) in pending.drain(..) {
        store(&tx, &key, found.as_ref())?;
    }
    Ok(tx.commit()?)
}
/// Stored documents under a folder, with their digests.
fn under(db: &Connection, root: &Path) -> Result<HashMap<String, String>> {
    let mut stmt = db.prepare("SELECT path,digest FROM documents")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut found = HashMap::new();
    for row in rows {
        let (path, digest) = row?;
        if fsutil::path_starts_with(Path::new(&path), root) {
            found.insert(path, digest);
        }
    }
    Ok(found)
}
/// Collect indexable files, skipping hidden entries, build caches, links and
/// common dependency folders.
fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if dir.join("CACHEDIR.TAG").is_file() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).with_context(|| format!("read {}", dir.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let path = entry.path();
        if name_str.starts_with('.') || fsutil::should_skip_dir(&path, &name_str) {
            continue;
        }
        if fsutil::is_link(&path).unwrap_or(true) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(&path, files)?;
        } else if kind.is_file() && indexable(&path) {
            files.push(path);
            ensure!(
                files.len() <= MAX_FILES,
                "select a folder with at most {MAX_FILES} text files"
            );
        }
    }
    Ok(())
}
/// Sweep a folder: index new and changed files, keep unchanged ones, and drop
/// documents whose files were deleted. Rerun it to pick up later edits.
fn sweep(db: &mut Connection, root: &Path) -> Result<()> {
    let mut files = vec![];
    walk(root, &mut files)?;
    files.sort();
    let stored = under(db, root)?;
    let (mut indexed, mut unchanged, mut removed) = (0, 0, vec![]);
    let (mut seen, mut skipped) = (HashSet::new(), vec![]);
    let (mut pending, mut held) = (vec![], 0);
    for path in files {
        let Ok(key) = utf8(&path) else {
            skipped.push(format!("{}: expected a UTF-8 path", path.display()));
            continue;
        };
        seen.insert(key.to_owned());
        match read(&path) {
            Ok(found) if stored.get(key) == Some(&found.1) => unchanged += 1,
            Ok(found) => {
                indexed += 1;
                held += found.0.len();
                pending.push((key.to_owned(), Some(found)));
                if held > BATCH {
                    flush(db, &mut pending)?;
                    held = 0;
                }
            }
            Err(e) => {
                skipped.push(format!("{key}: {e:#}"));
                if stored.contains_key(key) {
                    pending.push((key.to_owned(), None));
                    removed.push(key.to_owned());
                }
            }
        }
    }
    for key in stored.keys().filter(|k| !seen.contains(*k)) {
        // Documents indexed one by one from skipped places stay while their file exists.
        if !fs::symlink_metadata(key).is_ok_and(|m| m.is_file()) {
            pending.push((key.clone(), None));
            removed.push(key.clone());
        }
    }
    flush(db, &mut pending)?;
    removed.sort();
    for key in &removed {
        println!("Removed {key}");
    }
    for line in &skipped {
        println!("Skipped {line}");
    }
    println!(
        "Indexed {indexed}, unchanged {unchanged}, removed {}, skipped {} under {}",
        removed.len(),
        skipped.len(),
        root.display()
    );
    Ok(())
}
fn index(db: &mut Connection, target: &Path) -> Result<()> {
    let raw = std::path::absolute(target)?;
    let meta = fs::symlink_metadata(&raw).with_context(|| format!("read {}", raw.display()))?;
    ensure!(
        !fsutil::is_link(&raw)?,
        "select the real file or folder directly"
    );
    let path = fsutil::normalized_path(&raw)?;
    if meta.is_dir() {
        return sweep(db, &path);
    }
    ensure!(
        indexable(&path),
        "select .md, .markdown or .txt, or a folder"
    );
    let key = utf8(&path)?;
    let found = read(&path)?;
    flush(db, &mut vec![(key.to_owned(), Some(found))])?;
    println!("Indexed {key}");
    Ok(())
}
/// Drop one document, or every document under a folder.
fn forget(db: &mut Connection, target: &Path) -> Result<()> {
    let path = fsutil::normalized_path(target)?;
    let key = utf8(&path)?;
    let mut keys: Vec<String> = under(db, &path)?.into_keys().collect();
    ensure!(
        !keys.is_empty(),
        "unknown document. Use the stored absolute path"
    );
    keys.sort();
    let mut pending = keys.iter().map(|k| (k.clone(), None)).collect();
    flush(db, &mut pending)?;
    match keys.as_slice() {
        [only] if only == key => println!("Removed {key}"),
        _ => println!("Removed {} documents under {key}", keys.len()),
    }
    Ok(())
}
/// Locate a line's trimmed text in a document. Offsets count Unicode scalar
/// values from the start of the text, end exclusive.
fn span(text: &str, line: usize) -> Option<(usize, usize, &str)> {
    let mut start = 0;
    for (i, raw) in text.split_inclusive('\n').enumerate() {
        if i + 1 == line {
            let body = raw
                .strip_suffix('\n')
                .map_or(raw, |b| b.strip_suffix('\r').unwrap_or(b));
            let quote = body.trim();
            let lead = body.len() - body.trim_start().len();
            let from = start + body[..lead].chars().count();
            return Some((from, from + quote.chars().count(), quote));
        }
        start += raw.chars().count();
    }
    None
}
fn sidecar(root: &Path, command: &[String], phrase: &str) -> Result<serde_json::Value> {
    let mut cmd = Command::new(command.first().context("empty retrieval command")?);
    cmd.args(&command[1..])
        .arg("--")
        .arg(phrase)
        .current_dir(root);
    let output = fsutil::output_with_timeout(&mut cmd, Duration::from_secs(30))?;
    ensure!(
        output.status.success(),
        "retrieval exited {}",
        output.status
    );
    let mut result: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    for e in result["evidence"]
        .as_array()
        .context("missing evidence array")?
    {
        ensure!(
            ["path", "revision", "source_hash", "match_status"]
                .iter()
                .all(|k| e[*k].is_string())
                && (e["match_status"] == "stale"
                    || (e["start"].is_u64() && e["end"].is_u64() && e["text"].is_string())),
            "invalid citation"
        );
    }
    result["backend"] = json!("command");
    Ok(result)
}
pub fn find(db: &Connection, root: &Path, phrase: &str, as_json: bool) -> Result<()> {
    ensure!(!phrase.trim().is_empty(), "enter a search phrase");
    if let Some(adapter) = setup::load(root)?.retrieval {
        match sidecar(root, &adapter.command, phrase) {
            Ok(result) => {
                if as_json {
                    println!("{result}");
                } else {
                    println!("Backend: command");
                    for e in result["evidence"].as_array().unwrap() {
                        let loc = e["line"]
                            .as_u64()
                            .or_else(|| e["start"].as_u64())
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| "?".into());
                        println!(
                            "{}:{loc} · {}",
                            e["path"].as_str().unwrap(),
                            if e["match_status"] == "stale" {
                                "stale"
                            } else {
                                e["text"].as_str().unwrap()
                            }
                        );
                    }
                }
                return Ok(());
            }
            Err(err) => eprintln!("Retrieval unavailable: {err}; using fts5"),
        }
    }
    let query = format!("\"{}\"", phrase.replace('"', "\"\""));
    let mut stmt=db.prepare("SELECT l.path,l.line,snippet(lines,0,'[',']','…',22),d.digest FROM lines l JOIN documents d ON d.path=l.path WHERE lines MATCH ? ORDER BY rank LIMIT 25")?;
    let mut rows = stmt.query([query])?;
    // The current text of each source whose digest still matches the index.
    let mut current: HashMap<String, Option<String>> = HashMap::new();
    let mut evidence = vec![];
    while let Some(r) = rows.next()? {
        let (file, line, body, digest): (String, i64, String, String) =
            (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let text = current.entry(file.clone()).or_insert_with(|| {
            read(Path::new(&file))
                .ok()
                .filter(|(_, hash)| *hash == digest)
                .map(|(text, _)| text)
        });
        let cited = text.as_deref().and_then(|t| span(t, line as usize));
        if !as_json {
            match cited {
                Some(_) => println!("{file}:{line} · {body}"),
                None => println!("{file}:{line} · stale or unavailable, reindex before citing"),
            }
            continue;
        }
        let (start, end, quote) =
            cited.map_or((None, None, None), |(s, e, q)| (Some(s), Some(e), Some(q)));
        evidence.push(json!({
            "path": file, "source_hash": digest, "revision": digest, "line": line,
            "start": start, "end": end, "text": quote,
            "match_status": if quote.is_some() { "evidence" } else { "stale" },
            "evidence_role": "candidate_context", "answer_support": "unverified",
        }));
    }
    if as_json {
        println!(
            "{}",
            json!({
                "backend":"fts5","schema_version": 1, "id_scheme": "veebzy-lines-v1", "evidence": evidence,
                "evidence_role": "candidate_context", "answer_support": "unverified",
            })
        );
    }
    Ok(())
}

const DOWNSTREAM: &str = "WITH RECURSIVE affected(id) AS (
 SELECT consumer FROM edges WHERE provider=?1
 UNION SELECT consumer FROM edges JOIN affected ON provider=affected.id
) SELECT id FROM affected ORDER BY id";

fn rows(db: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<()> {
    let mut stmt = db.prepare(sql)?;
    for r in stmt.query_map(args, |r| r.get::<_, String>(0))? {
        println!("{}", r?)
    }
    Ok(())
}

pub fn report(db: &Connection) -> Result<Vec<[String; 7]>> {
    let mut stmt = db.prepare("SELECT s.id,s.owner,
    CASE WHEN o.at IS NULL THEN 'unknown' WHEN o.at+s.minutes*60<=unixepoch() THEN 'stale (last '||o.state||')' ELSE o.state END,
    coalesce(datetime(o.at,'unixepoch')||' UTC '||o.evidence,'no proof'),
    coalesce((SELECT group_concat(provider||CASE WHEN relationship='' THEN '' ELSE ' ('||relationship||')' END,', ') FROM edges WHERE consumer=s.id),''),
    s.recovery,trim(s.group_name||' '||s.kind||' '||s.status||' '||s.summary)
    FROM systems s LEFT JOIN observations o ON o.id=(SELECT id FROM observations WHERE system=s.id ORDER BY at DESC,id DESC LIMIT 1) ORDER BY s.id")?;
    Ok(stmt
        .query_map([], |r| {
            Ok([
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ])
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn run(db: &mut Connection, action: Action) -> Result<()> {
    use Action::*;
    match action {
        Brief => {
            println!("Recent checkpoints and notes");
            rows(
                db,
                "SELECT job||' · '||owner||' · '||action||' · '||note FROM events WHERE action IN ('checkpoint','transfer','done','cancelled','release','note','request','reply') ORDER BY rowid DESC LIMIT 10",
                [],
            )?;
            println!("System health");
            run(db, Report)?;
        }
        Index { path } => index(db, &path)?,
        Forget { path } => forget(db, &path)?,
        Probe => {
            let mut stmt=db.prepare("SELECT id,watch FROM systems WHERE watch IS NOT NULL AND check_cmd IS NULL ORDER BY id")?;
            let targets = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);
            for (id, path) in targets {
                let (state, evidence) = match fs::metadata(&path) {
                    Ok(_) => ("ok", format!("path present {path}")),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        ("failed", format!("path missing {path}"))
                    }
                    Err(e) => ("unknown", format!("{path} {e}")),
                };
                pulse::record(db, &id, state, &evidence, None, pulse::Kind::Probe)?;
                println!("{id} · {state}");
            }
        }
        Register {
            id,
            owner,
            recovery,
            minutes,
            needs,
            watch,
            check_cmd,
        } => {
            if let Some(cmd) = &check_cmd {
                pulse::argv(cmd)?;
            }
            let watch = watch
                .map(std::path::absolute)
                .transpose()?
                .map(|p| p.to_string_lossy().into_owned());
            ensure!(
                minutes > 0
                    && !id.trim().is_empty()
                    && !owner.trim().is_empty()
                    && !recovery.trim().is_empty(),
                "supply a name, owner, restore plan and positive interval"
            );
            let tx = db.transaction()?;
            tx.execute("INSERT INTO observations(system,state,evidence,kind) SELECT id,'unknown','Watch target changed. Probe again.','manual' FROM systems WHERE id=? AND watch IS NOT ?",params![id,watch])?;
            tx.execute("INSERT INTO systems(id,owner,recovery,minutes,watch) VALUES(?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET owner=excluded.owner,recovery=excluded.recovery,minutes=excluded.minutes,watch=excluded.watch",params![id,owner,recovery,minutes,watch])?;
            tx.execute("DELETE FROM edges WHERE consumer=?", [&id])?;
            if let Some(cmd) = check_cmd {
                tx.execute(
                    "UPDATE systems SET check_cmd=?,checked_at=NULL WHERE id=?",
                    params![cmd, id],
                )?;
            }
            for dep in needs {
                tx.execute(
                    "INSERT INTO edges(consumer,provider) VALUES(?,?)",
                    [&id, &dep],
                )
                .context("register each upstream provider first and list it once")?;
            }
            ensure!(
                !tx.prepare(DOWNSTREAM)?
                    .query_map([&id], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
                    .contains(&id),
                "dependency cycle"
            );
            tx.commit()?;
            println!("Registered {id}");
        }
        Verify { id, command } => {
            let watch: Option<String> = db
                .query_row("SELECT watch FROM systems WHERE id=?", [&id], |r| r.get(0))
                .optional()?
                .context("unknown service. Register or adopt it first")?;
            // An adopted project's checks run in its folder.
            let dir = match watch.map(PathBuf::from) {
                Some(p) if p.is_dir() => p,
                _ => env::current_dir()?,
            };
            let shown = command.join(" ");
            let started = Instant::now();
            let status = Command::new(&command[0])
                .args(&command[1..])
                .current_dir(&dir)
                .status();
            let took = format!(
                "in {:.1}s in {}",
                started.elapsed().as_secs_f64(),
                dir.display()
            );
            let (state, evidence) = match status {
                Ok(s) if s.success() => ("ok", format!("`{shown}` exit 0 {took}")),
                Ok(s) => (
                    "failed",
                    match s.code() {
                        Some(code) => format!("`{shown}` exit {code} {took}"),
                        None => format!("`{shown}` stopped by a signal {took}"),
                    },
                ),
                Err(e) => ("unknown", format!("`{shown}` did not start: {e}")),
            };
            pulse::record(db, &id, state, &evidence, None, pulse::Kind::Verify)?;
            println!("{id} · {state}");
            ensure!(state == "ok", "check {state}. The result is recorded");
        }
        Report => {
            for [id, owner, state, proof, needs, recovery, details] in report(db)? {
                println!("{}",format!("{id} · {owner} · {state} · {proof} · needs [{needs}] · restore {recovery}  {details}").trim_end());
            }
        }
        Impact { id } => {
            ensure!(
                db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM systems WHERE id=?)",
                    [&id],
                    |r| r.get::<_, bool>(0)
                )?,
                "unknown service"
            );
            rows(
                db,
                &format!(
                    "SELECT s.id||rtrim('  '||s.group_name||' '||s.kind||' '||s.status||' '||s.summary)||coalesce((SELECT ' · '||group_concat(relationship,', ') FROM edges WHERE consumer=s.id AND relationship<>''),'') FROM systems s WHERE s.id IN ({DOWNSTREAM}) AND s.id<>?1 ORDER BY s.id"
                ),
                [id],
            )?;
        }
        History { id } => rows(
            db,
            "SELECT datetime(at,'unixepoch')||' UTC · '||system||' · '||state||' · '||evidence FROM observations WHERE ?1 IS NULL OR system=?1 ORDER BY id DESC LIMIT 100",
            [id],
        )?,
        Snapshot { file } => {
            snapshot(db, &file)?;
            println!(
                "Verified database snapshot {}. Back up files separately.",
                file.display()
            );
        }
        _ => unreachable!(),
    }
    Ok(())
}
