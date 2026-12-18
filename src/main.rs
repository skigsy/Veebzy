// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

mod automation;
mod blueprint;
mod dispatch;
mod effect;
mod evidence;
mod fsutil;
mod graph;
mod handoff;
mod harness;
mod mcp;
mod net;
mod pulse;
mod records;
mod review;
mod setup;
mod storage;
mod ui;
mod work;

/// The AGPL's Appropriate Legal Notices. Modified versions must keep showing them.
const NOTICE: &str = "Copyright (C) 2026 Micah Robertson. Veebzy is free software under the \
GNU Affero General Public License version 3 only (AGPL-3.0-only), with NO WARRANTY. See \
LICENSE or https://www.gnu.org/licenses/agpl-3.0.html";

#[derive(Parser)]
#[command(
    version,
    about = "Rent the AI. Own the floor. Local-first mainframe for AI agents: claims, handoffs, guarded actions, and verified citations",
    after_help = NOTICE
)]
struct Cli {
    /// Authenticated host, e.g. http://127.0.0.1:7420
    #[arg(long, global = true)]
    remote: Option<String>,
    /// Installed workspace root (defaults to nearest ancestor)
    #[arg(short = 'C', global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Plan, inspect and verify a project folder without moving existing files
    #[command(subcommand)]
    Blueprint(blueprint::Command),
    /// Preview setup or attachment and confirm once to onboard
    Init {
        #[arg(default_value = ".")]
        destination: PathBuf,
        /// New workspace only: create selected sibling storage folders (comma separated)
        #[arg(long, value_delimiter = ',')]
        storage: Vec<storage::Part>,
        #[arg(long, conflicts_with = "preview")]
        apply: bool,
        #[arg(long)]
        preview: bool,
    },
    /// Serve the read-only dashboard on loopback
    Ui {
        #[arg(long, default_value = "127.0.0.1:7421")]
        bind: std::net::SocketAddr,
    },
    /// Add private state to an existing local workspace
    Attach {
        destination: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Preview or merge a JSON system graph
    Import {
        file: PathBuf,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        prune: bool,
        /// Explicitly set this check for every imported system
        #[arg(long)]
        check_cmd: Option<String>,
    },
    /// Print the system graph as JSON
    Export,
    /// Check the machine and optionally count project markers without reading documents
    Inspect { folder: Option<PathBuf> },
    /// Preview a new workspace. Supply --apply to create it
    Setup {
        destination: PathBuf,
        #[arg(long, default_value = "{}")]
        answers: String,
        #[arg(long)]
        apply: bool,
    },
    /// Review handoffs or backups, check links in place, or set up a new workspace
    Guide,
    /// Show optional operator guides
    Catalog,
    /// Check the installed binary, instructions, skills and database
    Doctor,
    /// Identify this exact build and its release notes, or print the owner update procedure
    Release {
        #[arg(long)]
        guide: bool,
    },
    /// Compare this candidate with an authorized, stopped workspace without writing
    UpdatePlan {
        #[command(flatten)]
        options: setup::update::Options,
        /// Print just the proposed template for a managed path
        #[arg(long, value_name = "PATH")]
        show: Option<String>,
    },
    /// Apply an owner-approved update-plan digest after rechecking and testing recovery
    Upgrade {
        /// Full digest from the approved review, with the same options
        #[arg(long, value_name = "SHA256")]
        plan: String,
        #[command(flatten)]
        options: setup::update::Options,
    },
    /// Catch up on owners, handoffs and current service health
    Brief,
    /// Serve workspace tools to an MCP client over stdio (read-only by default)
    Mcp {
        #[arg(long)]
        allow_work_writes: bool,
        /// Allow agents to enqueue approved routes, never arbitrary commands
        #[arg(long)]
        allow_dispatch: bool,
    },
    /// Read a job's Markdown snapshot
    HandoffRead { id: String },
    /// Preview workspace rule pointers and MCP snippets
    SyncHarnesses {
        #[arg(long)]
        apply: bool,
    },
    /// Host authenticated thin clients
    Serve {
        #[arg(long, default_value = "127.0.0.1:7420")]
        bind: std::net::SocketAddr,
        #[arg(long, default_value = "VEEBZY_TOKEN")]
        token_env: String,
        /// Permit authenticated clients to queue approved agent routes
        #[arg(long)]
        allow_dispatch: bool,
    },
    /// Install an optional operator guide into Mainframe
    Enable { pack: String },
    /// Check registered --watch paths now and record the results
    Probe,
    /// Index a Markdown or text file, or sweep a folder: add new and changed files, drop deleted ones
    Index { path: PathBuf },
    /// Remove a file, or every file under a folder, from search
    Forget { path: PathBuf },
    /// Search for a phrase with line citations and freshness checks
    Find {
        phrase: String,
        /// Print citations as JSON: path, revision hash, character offsets and quote
        #[arg(long)]
        json: bool,
    },
    /// Register or replace a service and its complete dependency list
    Register {
        id: String,
        owner: String,
        recovery: String,
        #[arg(long, default_value_t = 1440)]
        minutes: u32,
        #[arg(long)]
        needs: Vec<String>,
        #[arg(long)]
        watch: Option<PathBuf>,
        #[arg(long)]
        check_cmd: Option<String>,
    },
    /// Record a manual service check
    Observe(pulse::Observe),
    /// Probe paths, run due checks, refresh indexes and execute approved automation
    RunChecks {
        #[arg(long)]
        emit_feed: Option<PathBuf>,
    },
    /// Review local automation settings, events and agent dispatches
    #[command(subcommand)]
    Automation(automation::Command),
    /// Preview a weekly audit of actual failures, changes and incomplete evidence
    Review(review::Options),
    /// Preview a per-user five-minute task. Never installed automatically
    Schedule {
        #[arg(long)]
        remove: bool,
        #[arg(long)]
        apply: bool,
    },
    /// Import completed flat or staged Markdown handoffs
    ImportHandoffs { dir: PathBuf },
    /// Reference an existing project folder in place. Preview first, then add --apply
    Adopt(setup::Adopt),
    /// Run a check in the foreground and record its exit code as evidence
    Verify {
        id: String,
        /// The command and its arguments, after --
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Show current health, evidence and recovery notes
    Report,
    /// Show dependent services, including indirect consumers
    Impact { id: String },
    /// Show the most recent checks, optionally for one service
    History { id: Option<String> },
    /// Write and integrity-check a new SQLite snapshot
    Snapshot { file: PathBuf },
    /// Coordinate changes across threads
    #[command(subcommand)]
    Work(work::Work),
}

const DB: &str = ".veebzy/state.sqlite";
/// Version 1 is schema.sql. Migration N moves a database from version N-1 to N.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/002.sql"),
    include_str!("migrations/003.sql"),
    include_str!("migrations/004.sql"),
    include_str!("migrations/005.sql"),
    include_str!("migrations/006.sql"),
    include_str!("migrations/007.sql"),
    include_str!("migrations/008.sql"),
    include_str!("migrations/009.sql"),
];
const VERSION: i64 = 1 + MIGRATIONS.len() as i64;

fn local(path: &Path) -> Result<()> {
    let real = path.canonicalize()?;
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let Some(Component::Prefix(p)) = real.components().next() else {
            anyhow::bail!("expected a local drive")
        };
        let (Prefix::Disk(d) | Prefix::VerbatimDisk(d)) = p.kind() else {
            anyhow::bail!("network storage is not supported; use a local drive")
        };
        unsafe extern "system" {
            fn GetDriveTypeW(root: *const u16) -> u32;
        }
        let drive = [d as u16, 58, 92, 0];
        // The drive root is a NUL-terminated UTF-16 string, including the trailing slash.
        ensure!(
            matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 6),
            "SQLite requires a local drive"
        );
    }
    #[cfg(unix)]
    {
        let output = std::process::Command::new("df")
            .arg("-P")
            .arg(real)
            .output()?;
        let listing = String::from_utf8(output.stdout)?;
        let device = listing
            .lines()
            .nth(1)
            .and_then(|l| l.split_whitespace().next())
            .context("cannot identify storage")?;
        ensure!(
            output.status.success() && !device.starts_with("//") && !device.contains(':'),
            "SQLite requires a local filesystem"
        );
    }
    Ok(())
}
fn open(path: &Path, create: bool) -> Result<Connection> {
    local(if create {
        path.parent().context("missing database folder")?
    } else {
        path
    })?;
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE
    }
    let mut db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    if create {
        db.pragma_update(None, "journal_mode", "WAL")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.commit()?;
        migrate(&mut db)?;
    }
    Ok(db)
}
fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}
fn connect(path: &Path, create: bool) -> Result<Connection> {
    let db = open(path, create)?;
    let found = version(&db)?;
    ensure!(
        found <= VERSION,
        "this workspace database is version {found}, newer than this veebzy (version {VERSION}). Use the workspace's own .veebzy/bin copy or a newer release"
    );
    ensure!(
        found == VERSION,
        "this workspace database is version {found}. Review `veebzy update-plan` before approving `veebzy upgrade --plan SHA256` to migrate to version {VERSION}"
    );
    Ok(db)
}
/// Apply every pending migration in one immediate transaction. Returns the starting version.
fn migrate(db: &mut Connection) -> Result<i64> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let from = version(&tx)?;
    ensure!(
        (1..=VERSION).contains(&from),
        "unsupported database version {from}"
    );
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(from as usize - 1) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 2)?;
    }
    tx.commit()?;
    Ok(from)
}
/// Copy the live database to a new single file and confirm the copy passes an
/// integrity check. The copy stays in WAL mode so any release can restore it.
/// The check uses a read-write connection: closing it removes the -wal and
/// -shm files, which a read-only connection would leave behind.
fn snapshot(db: &Connection, file: &Path) -> Result<()> {
    local(
        std::path::absolute(file)?
            .parent()
            .context("missing backup folder")?,
    )?;
    fs::File::create_new(file)?;
    struct Cleanup<'a>(Option<&'a Path>);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            if let Some(p) = self.0.take() {
                let _ = fs::remove_file(p);
            }
        }
    }
    let mut guard = Cleanup(Some(file));
    db.backup(
        rusqlite::MAIN_DB,
        file,
        None::<fn(rusqlite::backup::Progress)>,
    )?;
    let copy = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    ensure!(
        copy.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
        "snapshot check failed"
    );
    drop(copy);
    guard.0 = None;
    Ok(())
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Action::Release { guide } = cli.command {
        return setup::update::release(guide);
    }
    let cwd = env::current_dir()?;
    let root = cli.root.as_deref().or_else(|| {
        cwd.ancestors()
            .find(|d| d.join(".veebzy/remote.json").is_file() || d.join(DB).is_file())
    });
    let remote = net::remote(root, cli.remote.as_deref())?;
    if let Action::Mcp {
        allow_work_writes,
        allow_dispatch,
    } = cli.command
    {
        let root = root.unwrap_or(&cwd);
        if remote.is_none() {
            connect(&root.join(DB), false)?;
        }
        return mcp::serve(
            root,
            allow_work_writes,
            allow_dispatch,
            cli.remote.as_deref(),
            remote.is_none(),
        );
    }
    if let Some(remote) = remote {
        if net::supported(&cli.command) {
            return net::client(&remote);
        }
        ensure!(
            cli.remote.is_none() && matches!(cli.command, Action::Inspect { .. } | Action::Catalog),
            "remote workspace: command not supported; operate on host"
        );
    }
    match cli.command {
        Action::Blueprint(cmd) => {
            return cmd.run(cli.root.as_deref().unwrap_or(&cwd), root);
        }
        Action::Init {
            destination,
            storage,
            apply,
            preview,
        } => return setup::init(&destination, storage, apply, preview),
        Action::Attach { destination, apply } => return setup::attach(&destination, apply, true),
        Action::Inspect { folder } => return setup::inspect(folder.as_deref()),
        Action::Setup {
            destination,
            answers,
            apply,
        } => return setup::install(&destination, serde_json::from_str(&answers)?, apply, true),
        Action::Guide => return setup::guide(cli.root.as_deref().unwrap_or(&cwd)),
        Action::Catalog => return setup::catalog(),
        _ => {}
    }
    let root = root.context("open a workspace or pass -C ROOT")?;
    match &cli.command {
        Action::UpdatePlan { options, show } => {
            return setup::update::review(root, options, show.as_deref());
        }
        Action::Upgrade { plan, options } => return setup::update::upgrade(root, options, plan),
        _ => {}
    }
    let mut db = connect(&root.join(DB), false)?;
    let updates_map = match &cli.command {
        Action::Import { apply, .. } => *apply,
        Action::Adopt(project) => project.apply,
        Action::Register { .. } | Action::Observe(_) | Action::Verify { .. } | Action::Probe => {
            true
        }
        _ => false,
    };
    let result = match cli.command {
        Action::Ui { bind } => ui::serve(root, bind, &db),
        Action::Serve {
            bind,
            token_env,
            allow_dispatch,
        } => {
            drop(db);
            return net::serve(root, bind, &token_env, allow_dispatch);
        }
        Action::SyncHarnesses { apply } => harness::sync(root, apply, false),
        Action::HandoffRead { id } => {
            ensure!(work::valid(&id) && work::file_safe(&id), "invalid job id");
            let path = root.join(handoff::relative(&db, root, &id)?);
            ensure!(
                !fsutil::is_link(&path)?
                    && path.symlink_metadata()?.is_file()
                    && path
                        .canonicalize()?
                        .starts_with(root.canonicalize()?.join(handoff::DIR)),
                "expected a local handoff"
            );
            if let Some(status) = effect::summary(&db, &id)? {
                println!("{status}\n");
            }
            print!("{}", fs::read_to_string(path)?);
            Ok(())
        }
        Action::Import {
            file,
            apply,
            prune,
            check_cmd,
        } => graph::import(&mut db, &file, apply, prune, check_cmd.as_deref()),
        Action::Observe(input) => pulse::observe(&mut db, input),
        Action::Automation(cmd) => automation::run(root, &mut db, cmd),
        Action::Review(options) => review::run(&mut db, options),
        Action::RunChecks { emit_feed } => {
            let feed = emit_feed.map(std::path::absolute).transpose()?;
            let root = std::path::absolute(root)?;
            if let Some(file) = &feed {
                setup::prepare_output(&root, file)?;
            }
            env::set_current_dir(&root)?;
            let result = pulse::checks(&root, &mut db, feed.as_deref());
            return graph::refresh(&root, &mut db, result);
        }
        Action::Schedule { remove, apply } => pulse::schedule(root, remove, apply),
        Action::ImportHandoffs { dir } => pulse::import(root, &mut db, &dir),
        Action::Find { phrase, json } => records::find(&db, root, &phrase, json),
        Action::Export => {
            println!("{}", serde_json::to_string_pretty(&graph::read(&db)?)?);
            Ok(())
        }
        Action::Brief => brief(root, &mut db),
        Action::Enable { pack } => setup::enable(root, &pack),
        Action::Adopt(project) => setup::adopt(root, &mut db, project),
        Action::Work(cmd) => work::run(&mut db, root, cmd),
        Action::Doctor => setup::doctor(root, &db),
        Action::Snapshot { ref file } => {
            setup::prepare_output(root, file)?;
            records::run(&mut db, cli.command)
        }
        action => records::run(&mut db, action),
    };
    if updates_map {
        graph::refresh(root, &mut db, result)
    } else {
        result
    }
}
fn brief(root: &Path, db: &mut Connection) -> Result<()> {
    review::brief(db)?;
    println!("Projects");
    setup::projects(root, db)?;
    println!("Open work");
    work::run(db, root, work::Work::Status)?;
    if !matches!(setup::load(root)?.work, work::Backend::Local { .. }) {
        println!("System health");
        return records::run(db, Action::Report);
    }
    println!("Handoffs");
    work::handoffs(db, root)?;
    records::run(db, Action::Brief)
}
