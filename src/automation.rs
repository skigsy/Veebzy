// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use anyhow::bail;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io::Read};

#[derive(Subcommand)]
pub enum Command {
    /// Show the exact local policy and approval fingerprint
    Plan,
    /// Enable the displayed policy on this host, starting with a fresh baseline
    Approve { fingerprint: String },
    /// Stop collecting events and running hooks or agents (does not kill workers)
    Disable,
    /// Read recent signals, oldest first
    Events,
    /// List approved route IDs with their current matching event, without commands or prompts
    Routes,
    /// Queue a pre-approved route against an existing signal
    Dispatch { route: String, event: i64 },
    /// List dispatch receipts including app thread and run IDs
    Threads,
    /// Verify and bind an uncertain launch without resending it
    Reconcile {
        job: String,
        thread: String,
        run: String,
    },
    /// Retire a dispatch after confirming the writer stopped and closing any claim
    Retire {
        job: String,
        #[arg(long, required = true)]
        writer_stopped: bool,
    },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub watch: Vec<String>,
    pub friday: bool,
    pub events: Vec<String>,
    pub hook: Vec<String>,
    pub bridge: Vec<String>,
    pub local_workers: bool,
    pub parallel: u32,
    pub routes: Vec<Route>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            watch: vec![],
            friday: false,
            events: vec![],
            hook: vec![],
            bridge: vec![],
            local_workers: false,
            parallel: 2,
            routes: vec![],
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub id: String,
    pub app: String,
    pub event: String,
    pub source: String,
    pub scope: String,
    pub task: String,
    #[serde(default)]
    pub automatic: bool,
    #[serde(default)]
    pub archive: bool,
}

pub fn choices(label: &str) -> Result<Vec<String>> {
    let answer = setup::ask(label, "none")?;
    Ok(if answer.eq_ignore_ascii_case("none") {
        vec![]
    } else {
        answer.split(',').map(|v| v.trim().to_owned()).collect()
    })
}

pub fn guide(apps: &[String]) -> Result<Option<Policy>> {
    use setup::ask;
    let options = choices(
        "Optional automation: watch, hooks, friday (weekly review), agents (parallel threads)",
    )?;
    if options.is_empty() {
        return Ok(None);
    }
    let mut p = Policy::default();
    for option in options {
        match option.to_ascii_lowercase().as_str() {
            "watch" => p.watch = choices("Exact files relative to the workspace, comma separated")?,
            "friday" => p.friday = true,
            "hooks" => {
                p.events = choices(
                    "Notify on: changed, missing, restored, failure, recovered, completed",
                )?;
                ensure!(!p.events.is_empty(), "choose at least one hook event");
                p.hook = serde_json::from_str(&ask(
                    "Trusted hook command as a JSON argument array (blank keeps events local)",
                    "[]",
                )?)?;
            }
            "agents" => {
                ensure!(
                    !apps.is_empty(),
                    "choose your apps before setting up agents"
                );
                p.bridge = serde_json::from_str(&ask(
                    "Trusted worker or thread bridge as a JSON argument array (blank defers connection)",
                    "[]",
                )?)?;
                if p.bridge.is_empty() {
                    println!("No bridge connected. Add agent routes later in .veebzy/config.json.");
                    continue;
                }
                p.parallel = ask("Maximum simultaneous threads (1-8)", "2")?.parse()?;
                p.local_workers = ask(
                    "Run one local process per task instead of an app thread bridge?",
                    "no",
                )?
                .eq_ignore_ascii_case("yes");
                loop {
                    p.routes.push(Route {
                        id: ask("Unique route ID", "repair")?,
                        app: ask("Which app should run this task?", &apps[0])?,
                        event: ask(
                            "Trigger: failure, recovered, changed, missing, restored or completed",
                            "failure",
                        )?,
                        source: ask("Exact system ID, watched file or completed job ID", "")?,
                        scope: ask("One permitted project path", "")?,
                        task: ask("Standing task and required verification", "")?,
                        automatic: ask(
                            "Queue automatically? Otherwise require a dispatch request",
                            "no",
                        )?
                        .eq_ignore_ascii_case("yes"),
                        archive: !p.local_workers
                            && ask(
                                "Archive verified, untouched agent threads after completion?",
                                "no",
                            )?
                            .eq_ignore_ascii_case("yes"),
                    });
                    if !ask("Add another route?", "no")?.eq_ignore_ascii_case("yes") {
                        break;
                    }
                }
            }
            _ => bail!("unknown automation choice: {option}"),
        }
    }
    Ok(
        (p.friday || !p.watch.is_empty() || !p.events.is_empty() || !p.routes.is_empty())
            .then_some(p),
    )
}

pub fn validate(plan: &setup::Plan) -> Result<()> {
    let mut names = HashSet::new();
    for app in &plan.apps {
        ensure!(
            !app.trim().is_empty()
                && app.len() <= 100
                && !app.chars().any(char::is_control)
                && names.insert(app.to_lowercase()),
            "use distinct app names without control characters"
        );
    }
    let Some(p) = &plan.automation else {
        return Ok(());
    };
    let events = [
        "changed",
        "missing",
        "restored",
        "failure",
        "recovered",
        "completed",
    ];
    let mut files = HashSet::new();
    for path in &p.watch {
        ensure!(
            path.split('/').all(fsutil::safe_filename_part)
                && !path.contains('\\')
                && files.insert(path.to_lowercase()),
            "watch distinct, non-hidden workspace files using /: {path}"
        );
    }
    ensure!(
        p.events.iter().all(|v| events.contains(&v.as_str())),
        "unknown hook event"
    );
    ensure!(
        p.hook.is_empty() || !p.events.is_empty(),
        "select hook events"
    );
    ensure!(
        (1..=8).contains(&p.parallel),
        "choose 1 to 8 parallel threads"
    );
    for args in [&p.hook, &p.bridge] {
        if let Some(exe) = args.first() {
            let path = Path::new(exe);
            let batch = cfg!(windows)
                && path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat")
                });
            ensure!(
                path.is_absolute() && path.is_file() && !batch,
                "choose a trusted absolute executable path"
            );
        }
    }
    ensure!(
        p.routes.is_empty() == p.bridge.is_empty(),
        "configure a bridge and its routes together"
    );
    let mut ids = HashSet::new();
    for r in &p.routes {
        ensure!(
            matches!(plan.work, work::Backend::Local { .. }),
            "agent routes require the local work ledger"
        );
        ensure!(
            !p.local_workers || !r.archive,
            "local workers have no app thread to archive"
        );
        ensure!(
            work::valid(&r.id) && r.id.len() <= 48 && ids.insert(r.id.to_lowercase()),
            "invalid or duplicate route ID"
        );
        ensure!(
            plan.apps.contains(&r.app)
                && !r.task.trim().is_empty()
                && !r.source.trim().is_empty()
                && events.contains(&r.event.as_str()),
            "choose a configured app, event, source and task"
        );
        if matches!(r.event.as_str(), "changed" | "restored" | "missing") {
            ensure!(p.watch.contains(&r.source), "route needs an enrolled file");
        }
        ensure!(
            r.scope.split('/').all(fsutil::safe_filename_part) && !r.scope.contains('\\'),
            "use a relative agent scope"
        );
        work::scope(&r.scope)?;
    }
    Ok(())
}

fn fingerprint(root: &Path, plan: &setup::Plan) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(
            root.canonicalize()?,
            &plan.apps,
            &plan.automation,
            &plan.work
        ))?)
    ))
}

fn current(db: &Connection) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT policy FROM automation", [], |r| r.get(0))
        .optional()?)
}

pub fn status(root: &Path, db: &Connection, plan: &setup::Plan) -> Result<()> {
    validate(plan)?;
    if plan.automation.is_some() {
        let state = if current(db)? == Some(fingerprint(root, plan)?) {
            "approved"
        } else {
            "inactive; see automation plan"
        };
        println!("Automation: {state}. Scheduling is separate.");
    }
    Ok(())
}

pub fn checked_path(root: &Path, path: &str) -> Result<Option<PathBuf>> {
    let mut file = root.to_path_buf();
    for segment in path.split('/') {
        file.push(segment);
        match fsutil::is_link(&file) {
            Ok(false) => (),
            Ok(true) => bail!("refusing linked automation path {path}"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(Some(file))
}

fn digest(root: &Path, path: &str) -> Result<Option<String>> {
    let Some(file) = checked_path(root, path)? else {
        return Ok(None);
    };
    ensure!(file.is_file(), "watch a regular file: {path}");
    let mut hash = Sha256::new();
    let read = std::io::copy(
        &mut fs::File::open(file)?.take(64 * 1024 * 1024 + 1),
        &mut hash,
    )?;
    ensure!(read <= 64 * 1024 * 1024, "watch limit is 64 MiB: {path}");
    Ok(Some(format!("{:x}", hash.finalize())))
}

pub fn enroll(root: &Path, db: &mut Connection, plan: &setup::Plan) -> Result<()> {
    let p = plan
        .automation
        .as_ref()
        .context("no automation configured")?;
    let key = fingerprint(root, plan)?;
    if current(db)? == Some(key.clone()) {
        return Ok(());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure!(!tx.prepare("SELECT 1 FROM dispatches WHERE policy<>? AND state IN ('queued','running','uncertain','settling','archiving','held')")?.exists([&key])?,
        "resolve pending dispatches under the previous policy first; see automation threads");
    tx.execute("DELETE FROM watches", [])?;
    for file in &p.watch {
        tx.execute(
            "INSERT INTO watches VALUES(?,?)",
            params![file, digest(root, file)?],
        )?;
    }
    tx.execute("INSERT OR REPLACE INTO automation(id,policy,first_event) SELECT 1,?,coalesce(max(id),0)+1 FROM signals",[key])?;
    tx.commit()?;
    println!("Automation enrolled. No scheduler installed.");
    Ok(())
}

pub fn run(root: &Path, db: &mut Connection, cmd: Command) -> Result<()> {
    let _guard = if matches!(
        cmd,
        Command::Disable
            | Command::Approve { .. }
            | Command::Reconcile { .. }
            | Command::Retire { .. }
    ) {
        Some(pulse::lock(root)?)
    } else {
        None
    };
    match cmd {
        Command::Threads => dispatch::list(db)?,
        Command::Routes => {
            let (policy, _) = approved(root, db)?;
            for route in policy.routes {
                println!(
                    "{}",
                    json!({"route":route.id,"kind":route.event,"source":route.source,
                    "automatic":route.automatic,"event":dispatch::latest(db,&route)?})
                );
            }
        }
        Command::Retire {
            job,
            writer_stopped,
        } => {
            ensure!(writer_stopped && db.execute(
                "UPDATE dispatches SET state='retired' WHERE job=?1 AND state IN ('queued','uncertain','held','running','settling','archiving')
                 AND NOT EXISTS(SELECT 1 FROM jobs WHERE id=?1 AND state IN ('active','waiting'))",[&job])?==1,
                "resolve the worker and close its claim before retiring an open dispatch");
            println!("Retired {job}. No app thread was archived or deleted.");
        }
        Command::Dispatch { route, event } => {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let (p, key) = approved(root, &tx)?;
            let r = p
                .routes
                .iter()
                .find(|r| r.id == route)
                .context("unknown agent route")?;
            let job = dispatch::queue(&tx, r, event, &key)?;
            tx.commit()?;
            println!("{job}");
        }
        Command::Reconcile { job, thread, run } => {
            let (p, key) = approved(root, db)?;
            dispatch::reconcile(root, db, &p, &key, &job, &thread, &run)?;
        }
        Command::Events => {
            let mut stmt = db.prepare(
                "SELECT id,kind,source,delivery FROM (SELECT * FROM signals ORDER BY id DESC LIMIT 100) ORDER BY id"
            )?;
            for row in stmt.query_map([], |r| {
                Ok(json!({
                    "id":r.get::<_,i64>(0)?, "event":r.get::<_,String>(1)?,
                    "source":r.get::<_,String>(2)?, "delivery":r.get::<_,Option<String>>(3)?
                }))
            })? {
                println!("{}", row?);
            }
        }
        Command::Disable => {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute("DELETE FROM automation", [])?;
            tx.execute("DELETE FROM watches", [])?;
            tx.commit()?;
            println!(
                "Automation disabled. Existing workers and claims remain; inspect them before changing policy."
            );
        }
        Command::Plan | Command::Approve { .. } => {
            let plan = setup::load(root)?;
            validate(&plan)?;
            let p = plan
                .automation
                .as_ref()
                .context("no automation configured")?;
            let key = fingerprint(root, &plan)?;
            if let Command::Approve { fingerprint } = cmd {
                ensure!(
                    fingerprint == key,
                    "policy changed; review automation plan again"
                );
                enroll(root, db, &plan)?;
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &json!({"apps":plan.apps,"automation":p,"work":plan.work})
                    )?
                );
                println!("To authorize these actions here: veebzy automation approve {key}");
            }
        }
    }
    Ok(())
}

pub fn invoke(root: &Path, cmd: &[String], payload: &Value) -> Result<Vec<u8>> {
    let mut process = std::process::Command::new(&cmd[0]);
    process
        .args(&cmd[1..])
        .arg(payload.to_string())
        .current_dir(root)
        .env_remove("VEEBZY_TOKEN");
    let timeout = if payload["op"] == "work" { 25 * 60 } else { 30 };
    let out = fsutil::output_with_timeout(&mut process, Duration::from_secs(timeout))?;
    ensure!(
        out.status.success(),
        "automation command failed: {}",
        out.status
    );
    Ok(out.stdout)
}

fn collect(root: &Path, db: &mut Connection, p: &Policy) -> Result<()> {
    let samples = p
        .watch
        .iter()
        .map(|f| Ok((f, digest(root, f)?)))
        .collect::<Result<Vec<_>>>()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (file, hash) in samples {
        let previous: Option<String> =
            tx.query_row("SELECT digest FROM watches WHERE path=?", [file], |r| {
                r.get(0)
            })?;
        if previous == hash {
            continue;
        }
        let kind = match (&previous, &hash) {
            (_, None) => "missing",
            (None, _) => "restored",
            _ => "changed",
        };
        tx.execute(
            "UPDATE watches SET digest=? WHERE path=?",
            params![hash, file],
        )?;
        tx.execute("INSERT INTO signals(kind,source) VALUES(?,?)", [kind, file])?;
        println!("{kind}: {file}");
    }
    tx.commit()?;
    Ok(())
}

fn deliver(root: &Path, db: &Connection, p: &Policy) -> Result<()> {
    if p.hook.is_empty() {
        return Ok(());
    }
    let rows = db
        .prepare(
            "SELECT id,kind,source FROM signals WHERE kind IN (SELECT value FROM json_each(?))
        AND delivery IS NULL AND id >= (SELECT first_event FROM automation) ORDER BY id LIMIT 50",
        )?
        .query_map([serde_json::to_string(&p.events)?], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, kind, source) in rows {
        // A lost acknowledgment is not permission to send the same notification again.
        db.execute("UPDATE signals SET delivery='uncertain' WHERE id=?", [id])?;
        invoke(
            root,
            &p.hook,
            &json!({"id":id,"event":kind,"source":source}),
        )
        .with_context(|| format!("hook event {id}; check delivery before retrying"))?;
        db.execute("UPDATE signals SET delivery='sent' WHERE id=?", [id])?;
    }
    Ok(())
}

fn approved(root: &Path, db: &Connection) -> Result<(Policy, String)> {
    let key = current(db)?.context("automation not enabled")?;
    let plan = setup::load(root)?;
    validate(&plan)?;
    ensure!(
        fingerprint(root, &plan)? == key,
        "automation policy changed; review automation plan"
    );
    Ok((plan.automation.context("missing automation policy")?, key))
}

pub fn tick(root: &Path, db: &mut Connection, incomplete: bool) -> Result<()> {
    if current(db)?.is_none() {
        return Ok(());
    }
    db.execute("UPDATE automation SET incomplete=1", [])?;
    let (p, key) = approved(root, db)?;
    let result = collect(root, db, &p).and_then(|()| {
        let hooks = deliver(root, db, &p);
        if !p.hook.is_empty() && !p.routes.is_empty() {
            ensure!(
                approved(root, db)?.1 == key,
                "automation policy changed during hook delivery"
            );
        }
        let agents = dispatch::tick(root, db, &p, &key);
        match (hooks, agents) {
            (Err(hook), Err(agent)) => bail!("{hook:#}; agent dispatch: {agent:#}"),
            (hook, agent) => hook.and(agent),
        }
    });
    if !incomplete && result.is_ok() {
        db.execute("UPDATE automation SET incomplete=0", [])?;
    }
    if p.friday {
        review::due(db)?;
    }
    result
}
