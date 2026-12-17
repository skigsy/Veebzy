// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use rusqlite::{Transaction, params};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Write},
};

const LIMIT: u64 = 16 * 1024 * 1024;
const RECEIPT: &str = "handoff.md";

pub struct StagedSnapshot {
    manifest: BTreeMap<String, String>,
    blobs: BTreeMap<String, Vec<u8>>,
    receipt_hash: String,
}

fn relative(raw: &str) -> Result<String> {
    let path = raw.replace('\\', "/");
    ensure!(
        !path.is_empty() && path.split('/').all(fsutil::safe_filename_part),
        "use a safe non-hidden relative path: {raw}"
    );
    Ok(path)
}

fn checked_in(base: &Path, rel: &str, display: &str) -> Result<PathBuf> {
    let base = base.canonicalize()?;
    let mut path = base.clone();
    for part in rel.split('/') {
        path.push(part);
        ensure!(!fsutil::is_link(&path)?, "linked path: {display}");
    }
    ensure!(
        path.canonicalize()?.starts_with(&base),
        "outside workspace: {display}"
    );
    Ok(path)
}

fn checked_path(root: &Path, adopted: &BTreeMap<String, PathBuf>, name: &str) -> Result<PathBuf> {
    if let Some((head, rest)) = name.split_once('/') {
        let lower = head.to_lowercase();
        if let Some(watch) = adopted.get(&lower)
            && !root.join(head).exists()
        {
            ensure!(!fsutil::is_link(watch)?, "linked path: {name}");
            return checked_in(watch, rest, name);
        }
    }
    checked_in(root, name, name)
}

/// Read, validate, and SHA-256 hash snapshot inputs on disk *outside* any SQLite write lock.
pub fn stage(
    root: &Path,
    adopted: &BTreeMap<String, PathBuf>,
    id: &str,
    inputs: &[String],
) -> Result<StagedSnapshot> {
    let mut remaining = LIMIT;
    let mut manifest = BTreeMap::new();
    let mut blobs = BTreeMap::new();
    let mut lower_keys = HashSet::new();
    let handoff = handoff::active(id);
    for (index, raw) in std::iter::once(&handoff).chain(inputs).enumerate() {
        let name = relative(raw)?;
        let key = if index == 0 {
            RECEIPT.into()
        } else {
            format!("inputs/{name}")
        };
        ensure!(
            lower_keys.insert(key.to_ascii_lowercase()),
            "duplicate or case-colliding input: {name}"
        );
        let file = if index == 0 {
            checked_in(root, &name, &name)
        } else {
            checked_path(root, adopted, &name)
        }
        .with_context(|| format!("snapshot {name}"))?;
        ensure!(file.is_file(), "expected a regular workspace file: {name}");
        let mut content = Vec::new();
        fs::File::open(file)?
            .take(remaining + 1)
            .read_to_end(&mut content)?;
        remaining = remaining
            .checked_sub(content.len() as u64)
            .context("snapshot exceeds 16 MiB")?;
        let hash = format!("{:x}", Sha256::digest(&content));
        blobs.entry(hash.clone()).or_insert(content);
        ensure!(
            manifest.insert(key, hash).is_none(),
            "duplicate input: {name}"
        );
    }
    let receipt_hash = manifest[RECEIPT].clone();
    Ok(StagedSnapshot {
        manifest,
        blobs,
        receipt_hash,
    })
}

/// Persist a staged snapshot inside an active SQLite write transaction.
pub fn store(tx: &Transaction, id: &str, staged: StagedSnapshot) -> Result<(i64, String)> {
    let revision: i64 = tx.query_row(
        "SELECT coalesce(max(revision),0)+1 FROM job_snapshots WHERE job=?",
        [id],
        |r| r.get(0),
    )?;
    for (hash, content) in staged.blobs {
        tx.execute(
            "INSERT INTO job_blobs(digest,content) VALUES(?,?) ON CONFLICT(digest) DO NOTHING",
            params![hash, content],
        )?;
    }
    tx.execute(
        "INSERT INTO job_snapshots(job,revision,manifest) VALUES(?,?,?)",
        params![id, revision, serde_json::to_string(&staged.manifest)?],
    )?;
    Ok((revision, staged.receipt_hash))
}

fn entries(manifest: &str) -> Result<BTreeMap<String, String>> {
    let files: BTreeMap<String, String> = serde_json::from_str(manifest)?;
    ensure!(files.contains_key(RECEIPT), "snapshot missing handoff");
    let mut lower = HashSet::new();
    for name in files.keys() {
        ensure!(
            relative(name)? == *name && (name == RECEIPT || name.starts_with("inputs/")),
            "invalid snapshot path"
        );
        ensure!(
            lower.insert(name.to_ascii_lowercase()),
            "case-colliding snapshot path: {name}"
        );
    }
    Ok(files)
}

pub fn list(db: &Connection, id: &str) -> Result<()> {
    let mut snapshots =
        db.prepare("SELECT revision,manifest FROM job_snapshots WHERE job=? ORDER BY revision")?;
    let mut size = db.prepare("SELECT length(content) FROM job_blobs WHERE digest=?")?;
    let mut rows = snapshots.query([id])?;
    let mut empty = true;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let manifest: String = row.get(1)?;
        let files = entries(&manifest)?;
        println!("Revision {revision}");
        empty = false;
        for (path, hash) in files {
            let bytes: i64 = size
                .query_row([hash], |r| r.get(0))
                .with_context(|| format!("missing snapshot content: {path}"))?;
            println!("  {bytes} bytes  {path}");
        }
    }
    if empty {
        println!("No snapshots for {id}");
    }
    Ok(())
}

pub fn recover(
    db: &Connection,
    root: &Path,
    id: &str,
    revision: i64,
    destination: &str,
) -> Result<()> {
    let manifest: String = db
        .query_row(
            "SELECT manifest FROM job_snapshots WHERE job=? AND revision=?",
            params![id, revision],
            |r| r.get(0),
        )
        .with_context(|| format!("missing snapshot for {id} revision {revision}"))?;
    let mut verified = Vec::new();
    for (path, hash) in entries(&manifest)? {
        let bytes: Vec<u8> = db
            .query_row(
                "SELECT content FROM job_blobs WHERE digest=?",
                [&hash],
                |r| r.get(0),
            )
            .with_context(|| format!("missing snapshot content: {path}"))?;
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == hash,
            "snapshot hash mismatch: {path}"
        );
        verified.push((path, bytes));
    }
    let root = root.canonicalize()?;
    let destination = relative(destination)?;
    if let Some((parent, _)) = destination.rsplit_once('/') {
        checked_in(&root, parent, &destination)?;
    }
    let dest = root.join(destination);
    fs::create_dir(&dest).context("choose a new recovery folder under an existing directory")?;
    for (name, bytes) in verified {
        let path = dest.join(name);
        fs::create_dir_all(path.parent().context("missing file parent")?)?;
        fs::File::create_new(&path)?.write_all(&bytes)?;
        println!("Recovered {}", path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_rejects_reserved_and_invalid_segments() {
        assert!(relative("Projects/CON/a.md").is_err());
        assert!(relative("Projects/nul.txt").is_err());
        assert!(relative("Projects/a?b.md").is_err());
        assert!(relative("Projects/ok.md").is_ok());
    }
}
