// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Prepare the same change set for review and execution. Never execute a plan supplied as data.
use super::*;
use serde_json::json;

const GUIDE: &str = include_str!("../../UPDATE.md");
const NOTES: &str = include_str!("../../RELEASES.md");
const PROCEDURE: &str = ".veebzy/UPDATE.md";
const BUILD: &str = ".veebzy/build.json";
const BACKUPS: &str = ".veebzy/backups";
const MAP: &str = "Mainframe/map.md";
const STAMP: &str = ".veebzy/map.sha256";

#[derive(clap::Args, Serialize)]
pub struct Options {
    /// Include optional stock instruction refresh and separate suggestions for owner files
    #[arg(long)]
    instructions: bool,
    /// Leave this managed instruction and its suggestion alone (repeatable)
    #[arg(long, requires = "instructions", value_name = "PATH")]
    skip: Vec<String>,
    /// Bind an additional approved workspace file to the review without modifying it
    #[arg(long, value_name = "PATH")]
    include: Vec<String>,
}

fn sha(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn file_hash(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Build {
    version: String,
    schema: i64,
    release: String,
    sha256: String,
    guide_sha256: String,
    notes_sha256: String,
}

fn build() -> Result<Build> {
    let version = env!("CARGO_PKG_VERSION");
    let release = NOTES
        .lines()
        .next()
        .context("missing release notes")?
        .trim_start_matches("# ");
    ensure!(
        release.starts_with(&format!("Veebzy {version} "))
            && release.ends_with(&format!("schema {VERSION}")),
        "update RELEASES.md for version {version} schema {VERSION}"
    );
    Ok(Build {
        version: version.into(),
        schema: VERSION,
        release: release.into(),
        sha256: file_hash(&env::current_exe()?)?,
        guide_sha256: sha(GUIDE),
        notes_sha256: sha(NOTES),
    })
}

pub fn release(guide: bool) -> Result<()> {
    if guide {
        print!("{GUIDE}");
    } else {
        println!(
            "```json\n{}\n```\n\n{NOTES}",
            serde_json::to_string_pretty(&build()?)?
        );
    }
    Ok(())
}

pub(super) fn install_binary(root: &Path) -> Result<()> {
    let current = build()?;
    fs::create_dir_all(root.join(".veebzy/bin"))?;
    fs::copy(env::current_exe()?, root.join(binary()))?;
    ensure!(
        file_hash(&root.join(binary()))? == current.sha256,
        "installed executable differs from this build"
    );
    put(root, BUILD, &serde_json::to_string_pretty(&current)?)?;
    put(root, PROCEDURE, GUIDE)
}

#[derive(Serialize, PartialEq)]
struct FileState {
    sha256: String,
    #[serde(flatten)]
    access: Access,
}

#[derive(Serialize, PartialEq)]
struct Access {
    readonly: bool,
    #[cfg(unix)]
    mode: u32,
    #[cfg(unix)]
    uid: u32,
    #[cfg(unix)]
    gid: u32,
    #[cfg(windows)]
    access_sha256: String,
}

#[cfg(windows)]
mod security {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    const OWNER_GROUP_DACL: u32 = 7;
    const DACL: u32 = 4;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn GetFileSecurityW(
            name: *const u16,
            info: u32,
            descriptor: *mut u8,
            size: u32,
            needed: *mut u32,
        ) -> i32;
        fn SetFileSecurityW(name: *const u16, info: u32, descriptor: *const u8) -> i32;
    }

    fn name(path: &Path) -> io::Result<Vec<u16>> {
        Ok(path
            .canonicalize()?
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect())
    }

    pub fn descriptor(path: &Path) -> io::Result<Vec<u8>> {
        let path = name(path)?;
        let mut size = 0;
        // Windows returns the required size of the self-relative security descriptor.
        unsafe {
            GetFileSecurityW(
                path.as_ptr(),
                OWNER_GROUP_DACL,
                std::ptr::null_mut(),
                0,
                &mut size,
            )
        };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut bytes = vec![0; size as usize];
        if unsafe {
            GetFileSecurityW(
                path.as_ptr(),
                OWNER_GROUP_DACL,
                bytes.as_mut_ptr(),
                size,
                &mut size,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        bytes.truncate(size as usize);
        Ok(bytes)
    }

    pub fn copy_acl(source: &Path, target: &Path) -> io::Result<()> {
        let mut bytes = descriptor(source)?;
        if bytes != descriptor(target)? {
            let path = name(target)?;
            // SetFileSecurity clears SE_DACL_AUTO_INHERITED (0x0400) unless
            // SE_DACL_AUTO_INHERIT_REQ (0x0100) accompanies it in Control.
            if bytes[3] & 0x04 != 0 {
                bytes[3] |= 0x01;
            }
            // Only the newly created, still empty copy receives the original DACL.
            if unsafe { SetFileSecurityW(path.as_ptr(), DACL, bytes.as_ptr()) } == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}

fn access(path: &Path) -> Result<Access> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    let meta = path.symlink_metadata()?;
    Ok(Access {
        readonly: meta.permissions().readonly(),
        #[cfg(unix)]
        mode: meta.mode(),
        #[cfg(unix)]
        uid: meta.uid(),
        #[cfg(unix)]
        gid: meta.gid(),
        #[cfg(windows)]
        access_sha256: sha(security::descriptor(path)?),
    })
}

#[cfg(unix)]
fn linked(file: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(file.metadata()?.nlink() > 1)
}

#[cfg(windows)]
fn linked(path: &Path) -> io::Result<bool> {
    use std::os::windows::io::AsRawHandle;
    // std's Windows MetadataExt::number_of_links is still unstable.
    #[repr(C)]
    #[derive(Default)]
    struct StandardInfo {
        allocation: i64,
        end: i64,
        links: u32,
        deleting: u8,
        directory: u8,
    }
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(
            handle: *mut std::ffi::c_void,
            class: i32,
            info: *mut StandardInfo,
            size: u32,
        ) -> i32;
    }
    let file = fs::File::open(path)?;
    let mut info = StandardInfo::default();
    // FileStandardInfo (1) fills this structure while the handle is live.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            1,
            &mut info,
            size_of::<StandardInfo>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(info.links > 1)
}

fn state(root: &Path, path: &str) -> Result<Option<FileState>> {
    let Some(file) = automation::checked_path(root, path)? else {
        return Ok(None);
    };
    ensure!(
        file.symlink_metadata()?.is_file(),
        "expected a regular file: {path}"
    );
    Ok(Some(FileState {
        sha256: file_hash(&file)?,
        access: access(&file)?,
    }))
}

// Even SQLite's read-only WAL connections may create -shm. Use immutable only on
// a stopped, checkpointed database; never ignore uncheckpointed transactions.
fn readonly_db(root: &Path) -> Result<Connection> {
    for suffix in ["-wal", "-shm", "-journal"] {
        ensure!(
            automation::checked_path(root, &format!("{DB}{suffix}"))?.is_none(),
            "defer: database sidecar {DB}{suffix} present; stop clients and confirm a clean close, never delete it"
        );
    }
    let file = automation::checked_path(root, DB)?.context("missing workspace database")?;
    ensure!(file.is_file(), "expected a regular database");
    let path = file
        .to_str()
        .context("expected a UTF-8 path")?
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    #[cfg(windows)]
    let path = format!("/{}", path.replace('\\', "/"));
    let db = Connection::open_with_flags(
        format!("file:{path}?immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;
    db.pragma_update(None, "query_only", true)?;
    db.pragma_update(None, "temp_store", "MEMORY")?;
    ensure!(
        db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? == "ok",
        "database check failed"
    );
    Ok(db)
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Change {
    Write { sha256: String },
    Migrate { to: i64 },
    Archive { job: String },
    GenerateMap,
    RemoveIdenticalSuggestion,
}

#[derive(Serialize)]
struct Review<'a> {
    workspace: PathBuf,
    options: &'a Options,
    installed: Option<Build>,
    candidate: Build,
    schema: i64,
    migrations: Vec<i64>,
    inputs: BTreeMap<String, Option<FileState>>,
    changes: BTreeMap<String, Change>,
    recommendations: Vec<String>,
    blockers: Vec<String>,
    verification: &'static str,
    rollback: &'static str,
    #[serde(skip)]
    writes: BTreeMap<String, Vec<u8>>,
    #[serde(skip)]
    refreshed: Vec<String>,
    #[serde(skip)]
    kept: Vec<String>,
}

impl Review<'_> {
    fn digest(&self) -> Result<String> {
        Ok(sha(serde_json::to_vec(self)?))
    }

    fn observe(&mut self, path: &str) -> Result<Option<String>> {
        let input = state(&self.workspace, path)?;
        let digest = input.as_ref().map(|s| s.sha256.clone());
        self.inputs.insert(path.into(), input);
        Ok(digest)
    }

    fn write(&mut self, path: &str, bytes: Vec<u8>) -> Result<()> {
        let digest = sha(&bytes);
        if self.observe(path)?.as_ref() != Some(&digest) {
            self.changes
                .insert(path.into(), Change::Write { sha256: digest });
            self.writes.insert(path.into(), bytes);
        }
        Ok(())
    }

    fn instructions(&mut self, plan: &Plan) -> Result<()> {
        let mut recorded: BTreeMap<String, String> = if self.observe(MANIFEST)?.is_some() {
            serde_json::from_slice(&fs::read(self.workspace.join(MANIFEST))?)?
        } else {
            self.recommendations.push("Unknown instruction baseline: only exact historical templates qualify for refresh.".into());
            BTreeMap::new()
        };
        let mut shipped = HashSet::new();
        for t in RELEASES {
            for (path, body) in render(t, plan)? {
                shipped.insert((path, fingerprint(&body)));
            }
        }
        let files = render(&CURRENT, plan)?;
        for skip in &self.options.skip {
            ensure!(
                files.iter().any(|(p, _)| p == &skip.replace('\\', "/")),
                "unknown instruction to skip: {skip}"
            );
        }
        let mut changed_manifest = false;
        for (path, body) in files {
            let have = if self.observe(&path)?.is_some() {
                Some(fingerprint(&fs::read_to_string(
                    self.workspace.join(&path),
                )?))
            } else {
                None
            };
            let suggestion = format!("{UPDATES}/{path}");
            let staged = self.observe(&suggestion)?;
            let selected = self.options.instructions
                && !self
                    .options
                    .skip
                    .iter()
                    .any(|s| s.replace('\\', "/") == path);
            let wanted = fingerprint(&body);
            let current = have.as_ref() == Some(&wanted);
            let custom = plan.attached
                || have.as_ref().is_some_and(|v| {
                    !current
                        && recorded.get(&path) != Some(v)
                        && !shipped.contains(&(path.clone(), v.clone()))
                });
            if custom {
                self.recommendations.push(format!(
                    "Adapt {path}: {}. Keep the original; compare the candidate separately.",
                    if plan.attached {
                        "attached workspace"
                    } else {
                        "local or unrecognized edits"
                    }
                ));
                if selected && !current {
                    self.kept.push(path.clone());
                    if staged.is_none() {
                        self.write(&suggestion, body.into_bytes())?;
                    } else if staged != Some(sha(&body)) {
                        self.blockers.push(format!(
                            "Conflict: {suggestion} differs; --skip {path} or resolve separately."
                        ));
                    }
                }
                continue;
            }
            if !current {
                let reason = if have.is_none() {
                    "missing; confirm it was not deliberately removed"
                } else {
                    "matches the shipped baseline"
                };
                let action = if selected { "Adopt" } else { "Skip" };
                self.recommendations
                    .push(format!("{action} {path}: {reason}."));
                if have.is_none()
                    && !selected
                    && (matches!(path.as_str(), "soul.md" | "AGENTS.md" | "START_HERE.md")
                        || path.ends_with("/SKILL.md"))
                {
                    self.blockers.push(format!("Missing required {path}: review --instructions or restore it before upgrading."));
                }
            }
            if !selected {
                continue;
            }
            if !current {
                self.write(&path, body.as_bytes().to_vec())?;
                self.refreshed.push(path.clone());
            }
            if staged == Some(sha(&body)) {
                self.changes
                    .insert(suggestion, Change::RemoveIdenticalSuggestion);
            }
            if recorded.get(&path) != Some(&wanted) {
                recorded.insert(path, wanted);
                changed_manifest = true;
            }
        }
        if changed_manifest {
            self.write(MANIFEST, serde_json::to_vec_pretty(&recorded)?)?;
        }
        Ok(())
    }

    fn layout(&mut self, plan: &Plan, db: &Connection) -> Result<()> {
        for (dir, body) in folders(&self.workspace, plan)? {
            let path = format!("{dir}/README.md");
            if self.observe(&path)?.is_none() {
                self.write(&path, format!("# {dir}\n\n{body}\n").into_bytes())?;
            }
        }
        if self.observe(MAP)?.is_none() {
            if self.observe(STAMP)?.is_some() {
                self.blockers.push(
                    "Conflict: map missing but fingerprint exists. Inspect before rebuilding."
                        .into(),
                );
            }
            for target in [MAP, STAMP] {
                self.changes.insert(target.into(), Change::GenerateMap);
            }
        }
        let mut jobs = db.prepare("SELECT id,brief,state FROM jobs ORDER BY id")?;
        let mut rows = jobs.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            if !work::valid(&id) || !work::file_safe(&id) {
                continue;
            }
            let active = handoff::active(&id);
            let closed = matches!(row.get::<_, String>(2)?.as_str(), "done" | "cancelled");
            if closed {
                let Some(digest) = self.observe(&active)? else {
                    continue;
                };
                let archive = handoff::archived(&id);
                if self.observe(&archive)?.is_none() {
                    self.changes.insert(active, Change::Archive { job: id });
                    self.changes
                        .insert(archive, Change::Write { sha256: digest });
                } else {
                    self.blockers.push(format!("Conflict: both {active} and {archive} exist; reconcile the closed handoff separately."));
                }
            } else {
                self.recommendations.push(format!("Defer while job {id} has a writer. Check ownership and receipts before resuming."));
                if self.observe(&active)?.is_none() {
                    self.write(
                        &active,
                        handoff::template_body(&id, &row.get::<_, String>(1)?).into_bytes(),
                    )?;
                }
            }
        }
        Ok(())
    }
}

fn prepare<'a>(root: &Path, options: &'a Options) -> Result<Review<'a>> {
    let root = fsutil::strip_verbatim(root.canonicalize()?);
    local(&root)?;
    check_dir(&root.join(BACKUPS))?;
    let db = readonly_db(&root)?;
    let from = version(&db)?;
    ensure!(
        (1..=VERSION).contains(&from),
        "unsupported or newer database version {from}; defer"
    );
    let mut r = Review {
        workspace: root.clone(),
        options,
        installed: None,
        candidate: build()?,
        schema: from,
        migrations: ((from + 1)..=VERSION).collect(),
        inputs: BTreeMap::new(),
        changes: BTreeMap::new(),
        recommendations: vec![],
        blockers: vec![],
        verification: "Verify hashes, doctor, the owner's known handoff, decision, approval boundary and next safe step. Never replay the job.",
        rollback: "Stop all writers. Use the verified .veebzy/backups/<plan SHA256>/original tree and plan.json. Check for newer receipts before restoring. Follow UPDATE.md.",
        writes: BTreeMap::new(),
        refreshed: vec![],
        kept: vec![],
    };
    for path in [DB, CONFIG] {
        r.observe(path)?
            .with_context(|| format!("missing {path}"))?;
    }
    let plan = load(&root)?;
    automation::validate(&plan)?;
    if plan.automation.is_some()
        || !plan.apps.is_empty()
        || plan.retrieval.is_some()
        || matches!(plan.work, work::Backend::Command { .. })
    {
        r.recommendations.push(format!(
            "Skip connector and permission changes: {} app(s), automation {}, search adapter {}, external work {}. Check their approved read paths separately.",
            plan.apps.len(),
            plan.automation.is_some(),
            plan.retrieval.is_some(),
            matches!(plan.work,work::Backend::Command{..})
        ));
    }
    if from >= 7 && db.prepare(
        "SELECT 1 FROM dispatches WHERE state IN ('queued','running','uncertain','settling','archiving','held')"
    )?.exists([])? {
        r.blockers.push("Defer: unresolved agent dispatch. Inspect automation threads without relaunching.".into());
    }
    if from >= 8
        && db
            .prepare(
                "SELECT 1 FROM effects WHERE state='pending' UNION ALL
         SELECT 1 FROM unconfirmed_runs u JOIN jobs j ON j.id=u.job WHERE j.state='active'",
            )?
            .exists([])?
    {
        r.blockers.push("Defer: unconfirmed command or external action. Inspect destination evidence; never retry as an update check.".into());
    }
    if from < VERSION {
        r.changes.insert(DB.into(), Change::Migrate { to: VERSION });
        r.recommendations.push(format!(
            "Adopt all required migrations for schema {VERSION} together, or defer the release."
        ));
    }
    let bin = binary();
    let installed = r
        .observe(&bin)?
        .context("missing installed binary; establish the current build before updating")?;
    if r.observe(BUILD)?.is_some() {
        match serde_json::from_slice::<Build>(&fs::read(root.join(BUILD))?) {
            Ok(known) => {
                if installed != known.sha256
                    || from != known.schema
                    || (installed == r.candidate.sha256 && known != r.candidate)
                {
                    r.blockers.push("Conflict: installed binary or schema disagrees with build.json. Identify the local build first.".into());
                }
                r.installed = Some(known);
            }
            Err(error) => r.blockers.push(format!(
                "Unknown build.json format ({error}); verify the installed build before continuing."
            )),
        }
    } else {
        r.recommendations.push("Unknown legacy build: compare the installed executable SHA-256 in inputs with independent release evidence. Defer if unverified.".into());
    }
    if installed != r.candidate.sha256 {
        r.recommendations.push("Adopt the candidate executable only if its release changes fit the owner's workflow. A different hash does not establish a newer version.".into());
        let exe = fs::read(env::current_exe()?)?;
        ensure!(
            sha(&exe) == r.candidate.sha256,
            "candidate changed during review"
        );
        r.write(&bin, exe)?;
        let previous = format!(".veebzy/bin/veebzy-previous{}", env::consts::EXE_SUFFIX);
        if r.observe(&previous)?.is_none() {
            r.changes
                .insert(previous, Change::Write { sha256: installed });
        } else {
            r.recommendations.push(format!("Skip {previous}: already exists; roll back from this plan's backup, not a stale copy."));
        }
    }
    let guide = r.observe(PROCEDURE)?;
    if guide.is_some()
        && guide.as_ref() != Some(&r.candidate.guide_sha256)
        && guide.as_ref() != r.installed.as_ref().map(|b| &b.guide_sha256)
    {
        r.blockers.push("Conflict: local UPDATE.md edits. Preserve them and review the candidate procedure separately.".into());
    } else {
        r.write(PROCEDURE, GUIDE.as_bytes().to_vec())?;
    }
    if r.inputs[BUILD].is_none() || r.installed.as_ref().is_some_and(|b| b != &r.candidate) {
        r.write(BUILD, serde_json::to_vec_pretty(&r.candidate)?)?;
    }
    r.observe(".veebzy/harnesses.json")?;
    r.instructions(&plan)?;
    r.layout(&plan, &db)?;
    for path in &options.include {
        let path = path.replace('\\', "/");
        let key = work::scope(&path)?;
        ensure!(
            !r.changes.keys().any(|p| p.to_lowercase() == key),
            "--include is for unchanged evidence, not an update target: {path}"
        );
        r.observe(&path)?
            .with_context(|| format!("unknown additional file: {path}"))?;
        r.recommendations.push(format!("Keep {path}: owner-selected evidence. Check its rule or receipt against the proposed changes."));
    }
    for path in r.changes.keys() {
        if let Some(input) = &r.inputs[path] {
            if input.access.readonly {
                r.blockers.push(format!(
                    "Conflict: read-only {path}; leave permissions intact."
                ));
            }
            if linked(&root.join(path))? {
                r.blockers.push(format!(
                    "Conflict: {path} has a hard link; changing it may affect another file."
                ));
            }
        }
    }
    if r.changes.is_empty() {
        r.recommendations.push("Skip: no selected changes.".into());
    }
    Ok(r)
}

pub fn review(root: &Path, options: &Options, show: Option<&str>) -> Result<()> {
    let r = prepare(root, options)?;
    if let Some(path) = show {
        let (_, text) = render(&CURRENT, &load(&r.workspace)?)?
            .into_iter()
            .find(|(p, _)| p == &path.replace('\\', "/"))
            .context("unknown instruction path")?;
        print!("{text}");
    } else {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"sha256":r.digest()?,"plan":r}))?
        );
    }
    Ok(())
}

fn verified_copy(source: &Path, target: &Path, expected: &FileState) -> Result<()> {
    let mut input = fs::File::open(source)?;
    let mut output = fs::File::create_new(target)?;
    #[cfg(windows)]
    security::copy_acl(source, target)?;
    output.set_permissions(input.metadata()?.permissions())?;
    ensure!(
        access(target)? == expected.access,
        "cannot preserve permissions on {}",
        target.display()
    );
    io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    drop(output);
    ensure!(
        file_hash(target)? == expected.sha256 && access(target)? == expected.access,
        "copy mismatch: {}",
        target.display()
    );
    Ok(())
}

fn backup(review: &Review, approved: &str) -> Result<PathBuf> {
    let root = &review.workspace;
    let parent = root.join(BACKUPS);
    check_dir(&parent)?;
    fs::create_dir_all(&parent)?;
    let dir = parent.join(approved);
    let create = &mut fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(create, 0o700);
    create
        .create(&dir)
        .context("backup already exists or is unavailable; inspect it before proceeding")?;
    let original = dir.join("original");
    for (path, expected) in &review.inputs {
        let Some(expected) = expected else { continue };
        if !review.changes.contains_key(path)
            && ![DB, CONFIG, BUILD, PROCEDURE, MANIFEST].contains(&path.as_str())
            && path != &binary()
        {
            continue;
        }
        let target = original.join(path);
        fs::create_dir_all(target.parent().context("missing backup parent")?)?;
        verified_copy(&root.join(path), &target, expected)?;
    }
    let bytes = serde_json::to_vec(review)?;
    put(&dir, "plan.json", std::str::from_utf8(&bytes)?)?;
    ensure!(
        file_hash(&dir.join("plan.json"))? == approved,
        "backup manifest changed"
    );
    // Restore from the verified copy, not the live database. Exercise the same
    // migrations before the first live write, including same-schema upgrades.
    let trial = dir.join("restore-test.sqlite");
    snapshot(&readonly_db(&original)?, &trial)?;
    let mut restored = open(&trial, false)?;
    ensure!(
        migrate(&mut restored)? == review.schema && version(&restored)? == VERSION,
        "restore version mismatch"
    );
    ensure!(
        restored.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok"
            && !restored.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "restore check failed"
    );
    drop(restored);
    fs::remove_file(trial)?;
    Ok(dir)
}

fn apply(review: &Review, dir: &Path) -> Result<()> {
    let root = &review.workspace;
    let previous = format!(".veebzy/bin/veebzy-previous{}", env::consts::EXE_SUFFIX);
    if review.changes.contains_key(&previous) {
        verified_copy(
            &dir.join("original").join(binary()),
            &root.join(&previous),
            review.inputs[&binary()]
                .as_ref()
                .context("missing original binary")?,
        )?;
    }
    ensure!(
        state(root, DB)? == review.inputs[DB],
        "database changed before apply"
    );
    let mut db = open(&root.join(DB), false)?;
    if review.schema < VERSION {
        let from = migrate(&mut db)?;
        println!("Database version {from} to {VERSION}");
    } else {
        println!("Database already at version {VERSION}");
    }
    for (path, bytes) in &review.writes {
        let target = root.join(path);
        ensure!(
            state(root, path)? == review.inputs[path],
            "changed before writing {path}"
        );
        let mut file = if review.inputs[path].is_some() {
            // Keep the owner's file identity, ACLs and executable mode.
            ensure!(!linked(&target)?, "hard link added to {path}");
            fs::OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(&target)?
        } else {
            fs::create_dir_all(target.parent().context("missing output directory")?)?;
            fs::File::create_new(&target)?
        };
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    if review.changes.contains_key(MAP) {
        ensure!(
            state(root, MAP)?.is_none() && state(root, STAMP)?.is_none(),
            "map changed before generation"
        );
        graph::write_map(root, &mut db)?;
    }
    for (path, change) in &review.changes {
        match change {
            Change::Archive { job } => {
                ensure!(
                    state(root, path)? == review.inputs[path]
                        && state(root, &handoff::archived(job))?.is_none(),
                    "handoff changed: {path}"
                );
                handoff::archive(root, job)?;
                ensure!(
                    state(root, &handoff::archived(job))? == review.inputs[path],
                    "archived handoff or permissions changed: {path}"
                );
            }
            Change::RemoveIdenticalSuggestion => {
                ensure!(
                    state(root, path)? == review.inputs[path],
                    "suggestion changed: {path}"
                );
                fs::remove_file(root.join(path))?;
            }
            _ => {}
        }
    }
    doctor(root, &db)?;
    ensure!(
        version(&db)? == VERSION && !db.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "database verification failed"
    );
    drop(db);
    let mut applied = BTreeMap::new();
    for (path, before) in &review.inputs {
        let after = state(root, path)?;
        let Some(change) = review.changes.get(path) else {
            ensure!(after == *before, "unexpected change to {path}");
            continue;
        };
        if let (Some(old), Some(new)) = (before, &after) {
            ensure!(old.access == new.access, "permissions changed for {path}");
        }
        match change {
            Change::Write { sha256 } => ensure!(
                after.as_ref().is_some_and(|v| v.sha256 == *sha256),
                "verification failed for {path}"
            ),
            Change::Migrate { .. } | Change::GenerateMap => {
                ensure!(after.is_some(), "missing generated {path}")
            }
            Change::Archive { .. } | Change::RemoveIdenticalSuggestion => {
                ensure!(after.is_none(), "unexpected {path}")
            }
        }
        applied.insert(path, after);
    }
    let receipt = serde_json::to_string_pretty(&applied)?;
    put(dir, "applied.json", &receipt)?;
    println!("applied.json SHA-256: {}", sha(receipt));
    for path in &review.kept {
        println!("Kept your edits to {path}. Compare {UPDATES}/{path}");
    }
    if !review.refreshed.is_empty() {
        println!(
            "Refreshed {} instruction file(s): {}",
            review.refreshed.len(),
            review.refreshed.join(", ")
        );
    } else if review.options.instructions && review.kept.is_empty() {
        println!("Instruction files current");
    }
    Ok(())
}

pub fn upgrade(root: &Path, options: &Options, approved: &str) -> Result<()> {
    let r = prepare(root, options)?;
    ensure!(
        r.digest()? == approved,
        "plan changed or not approved; run update-plan again"
    );
    ensure!(r.blockers.is_empty(), "defer: {}", r.blockers.join("; "));
    if r.changes.is_empty() {
        println!(
            "No changes. Database already at version {VERSION}. Instruction files current for this selection."
        );
        return Ok(());
    }
    let dir = backup(&r, approved)?;
    println!("Verified restore from {}", dir.display());
    ensure!(
        prepare(root, options)?.digest()? == approved,
        "plan changed during backup; review again"
    );
    apply(&r, &dir).with_context(|| {
        format!(
            "update incomplete; keep writers stopped and follow UPDATE.md with {}",
            dir.display()
        )
    })?;
    println!(
        "Verify the owner's workflow before restarting. Backup: {}",
        dir.display()
    );
    Ok(())
}
