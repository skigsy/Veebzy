# Help a fresh agent pick up the work

Use this chat. Ask one relevant question at a time and skip answered questions.
Start with **“What would you like your next chat to know without you explaining it again?”**

One prompt starts the conversation. Veebzy is a maintained foundation;
even its maintainer runs a custom version. Fitting the owner's tools,
workflow and approval rules takes work. Agree on one task to prove first.
For an existing installation's release review, upgrade or rollback, switch
to [UPDATE.md](UPDATE.md). Don't run setup again.

If they're starting from scratch, ask what they're building. Show how a
short handoff could capture what changed, what passed and what's next.

For existing work, ask where that information lives, which files and
folders you may inspect and what to leave alone. Follow one real task from
the instructions agents read to the current decision, its evidence, the
deliverable and the next action.
Identify who controls edits and approvals. Prefer the recorded decision over
a filename or timestamp. Distinguish a recorded check from one you ran.
If evidence conflicts, ask which source governs rather than guessing.

Show what already works, what is missing, and the smallest useful change.
Get approval for the exact edits or installation before writing. Keep this
checkout unchanged. Never enumerate home directories, read credentials or
change global agent settings as part of setup.

## Choose the smallest outcome

Stop after the first outcome that solves the user's problem. These are
alternatives, not installation steps.

1. **No change.** If the existing route answers the question, show the answer and cite the source. Stop without a build, machine inspection or install. Skip project setup for one-off tasks.
2. **One instruction.** If agents miss an existing decision, propose one sentence in the instructions they already read. For example: “When resuming reports, follow the approval in `reviews/current.md` to the current report and next period.” Use a real, verified target. After approval, edit only that passage and follow it from the beginning. No new status file, skill or database.
3. **Standalone check.** If references break after moves, use `veebzy blueprint links DIR`. For entry files and workflow checks use `veebzy blueprint check DIR`. Both read the project recursively: confirm the whole scan is allowed. For narrower permission inspect only the named files by hand. Report broken references and any outside consumers that need separate verification. Stop without attaching, indexing or rearranging the project.
4. **Backup review.** If recovery is the concern, [check coverage](#storage-and-backups) without installing anything. With a binary, choose `backup` in `veebzy guide`.
5. **Workspace.** For a new shared home, missing coordination or cross-project search, preview a workspace below. Start with one project. Keep existing tools in charge of ownership, handoffs and approvals.

For each outcome, answer the original question using only what the next
agent can read. If a fresh session is available and authorized, give it the
project and question without the answer. Otherwise describe your own
walkthrough as such. A link check alone cannot establish approval.

## When a binary is needed

1. Prefer a trusted existing binary or an official GitHub Release binary for the
   user's OS and architecture, verified against the release `SHA256SUMS.txt`
   before running it. Skip Git, Rust and C++ toolchain checks whenever a
   verified release binary is available.
2. Only if no matching release binary is available, check the OS, processor,
   disk space, Rust, Cargo, Git and native build tools with read-only commands.
   Identify missing prerequisites plainly and ask before any machine-wide
   changes. With approval, obtain the source (from the current checkout, `git`
   or a GitHub source archive) and build with `cargo build --release --locked`,
   defaulting `CARGO_TARGET_DIR` to `%LOCALAPPDATA%\Veebzy\build-cache` on
   Windows or `~/.cache/veebzy-build` on macOS and Linux unless the user names
   another build cache. Use its `release/veebzy` (`.exe` on Windows) and run
   commands for the user. For a terminal-only conversation, `veebzy guide`
   offers the same choices; it prints a suggested instruction rather than
   editing a file.

## Fast-path solo setup (default)

Unless the user asks for team coordination, automation, separate storage or
operations, keep workspace setup to **two questions** before previewing:

1. **Where should the workspace live?** Default to `%USERPROFILE%\Veebzy` on
   Windows or `~/Veebzy` on macOS and Linux. On Windows, explicitly check
   whether the chosen path sits inside OneDrive (including `OneDrive\Documents`
   or `OneDrive\Desktop`), Dropbox or iCloud; if so, warn that SQLite must stay
   outside cloud-synced folders and suggest `C:\Veebzy` or
   `%USERPROFILE%\Veebzy`.
2. **Which one existing project should we prove first?** (Or start fresh.)

Use a local disk outside this checkout and sync services. If a workspace
already exists, run `doctor` and resume instead of reinstalling.

Preview with `veebzy init DIR --preview` (or `veebzy attach DIR` for an
existing folder), show the proposed files and what stays untouched, wait for
explicit approval, then run `--apply`. Verify with `doctor` and `brief`, prove
what a fresh chat can pick up, and skip storage packs, file watches, hooks,
Friday review, parallel bridges and backup drills during quickstart (mention
they are available later).

At the end of quickstart, offer one explicit opt-in: **“Want me to register
`veebzy mcp` (read-only) in the app you're using right now?”** Only edit the
app's MCP configuration if the user approves that exact file change.

## Storage and backups

Opt-in during setup or whenever the user asks about recovery. For a backup
review or new workspace, ask what can't be rebuilt, what already protects it,
and when a restore last worked. If the current setup covers it, keep it.
Otherwise identify the gap and a separate disk or provider. If none is
available, say what's unprotected and let setup continue. Never count another
folder on the same disk as a backup.

For a **new** workspace, offer separate storage if useful. For example,
`veebzy init Studio --storage cache,archive,staging --preview` proposes
`Studio Storage` beside `Studio`. In `guide`, type `storage` at the
workspace confirmation. For JSON setup, add `"storage":["cache","archive","staging"]`
to the answers. Omit any unwanted options. The `backup` and `storage`
**packs** are checklists; selecting them does not create these folders.

- `cache`: direct rebuildable output to `Build Cache`. Veebzy adds `CACHEDIR.TAG` and skips it in scans. Confirm the backup tool's own exclusion policy.
- `archive`: keep retired originals in `Archive`. Include it separately, even if the workspace is already backed up.
- `staging`: use `Backup Staging` for fresh database snapshots and manifests awaiting independent backup. Never put the backup destination inside a source.

Show both paths and the inclusion and exclusion list before approval.
Keep active work and the live database local. Do not move files, merge
folders, change backup settings or start a schedule. After setup, check
`doctor` against the approved layout. With permission, [test a sample
restore](docs/walkthrough.md#test-a-sample-restore) from a separate copy.
Report what was restored and what remains unverified.

## Team, automation, and operations setup (opt-in)

Use this section when the user asks for team coordination, multiple machines,
file watches, hooks, Friday review, parallel agents or custom workspace layouts.
For remote clients use a separate folder with `.veebzy/remote.json` and no
database. Keep one work authority. If another tool coordinates work, use an
approved [command adapter](docs/decisions.md#one-authority) before issuing
claims. Without one, leave claims with that tool. Never start a host or enable
MCP writes implicitly.

Ask what to call a new workspace (default `Veebzy`) and where to put it.
Ask **“Which apps do you use? Codex, T3 Code, Orca, Claude Code, something else, or several?”** Keep their names in `apps`. Offer these independent choices:

- **Watch files:** which workspace files should trigger an event if their contents change, disappear or return?
- **Hooks:** which file, health or completed-job events matter? Keep them local unless the owner approves a particular destination and program.
- **Friday review:** save a weekly report of recurring failures, gaps and proposed improvements? Rule changes stay with the owner.
- **Parallel agents:** should an assistant request each job or should a matching event start it? Identify the app, trusted worker or bridge, exact trigger, allowed path, verification, concurrency limit and whether untouched finished threads may be archived. If the app isn't ready, keep its name and defer connection.

Use [automation setup and permissions](docs/automation.md) for the JSON and bridge contract. Show the trigger and action together in the preview. Record a command only if supplied or confirmed by the owner. App choices are not permission to run programs, dispatch jobs, archive threads or install a schedule.

Offer [separate storage](#storage-and-backups) before finalizing the plan.
`veebzy inspect` checks the machine; `inspect PATH` counts shallow project
markers without opening documents. Inspect only approved roots.

- **New folder, defaults:** `veebzy init DIR --preview` proposes a starter kit for a destination that doesn't exist yet.
- **New folder, custom setup:** Recommend solo for one owner, team for overlapping edits, or operations for uptime and recovery needs. Offer `Projects` or their label, such as `Clients`. Use `catalog` to offer relevant editable guides, not running services. Solo adds Recovery and Routines only when needed. Preview `veebzy setup DEST --answers JSON` with absolute paths and the JSON as one argument. For example:

```json
{"name":"Studio","projects":"Clients","level":"team","sources":[],"modules":["backup","review"],"apps":["T3 Code","My editor"],"automation":{"watch":["Clients/site/status.txt"],"friday":true}}
```

- **Existing projects:** Prefer a separate workspace and preview `veebzy adopt PATH OWNER` for a selected project once the workspace exists. Applying indexes its Markdown and text, registers it and writes a workspace card without moving the project. Folders listed in `guide` or `setup` as sources are not adopted or indexed during setup. Only list approved folders: `run-checks` will index their Markdown and text.
- **Existing folder as workspace:** Preview `veebzy attach DIR` only if the owner wants files added there. It adds private state, an ignore rule, missing Projects, Handoffs and Mainframe folders, folder READMEs and Mainframe/map.md. Existing instructions, skills, READMEs and maps stay intact. Preview `adopt --scan DIR` and `import FILE` separately for approved inputs.
- **Whole directory:** Use `veebzy init DIR --preview` on an existing folder only with permission to scan `DIR/Projects` (or the subfolders of `DIR` if `Projects` is absent) and look for registry.json at the top two levels. Applying attaches, indexes discovered projects and merges compatible graphs.

Show the destination, proposed files (including `.veebzy/build.json` and
`.veebzy/UPDATE.md`), guides, sources to index, graphs and
what stays untouched. For each approved plan repeat the preview command
with `--apply` instead of `--preview` (or append `--apply` if absent).
If interrupted, report partial files. Never delete or overwrite work to retry.

From the workspace root use `./.veebzy/bin/veebzy` (`.exe` on Windows).
Read START_HERE.md, AGENTS.md and soul.md when present. Run `doctor` and
`report`. Check `work status` with the correct authority. With permission,
record one project check using `verify`. Show `brief`, Mainframe/map.md,
how to open the folder in another agent and the next useful action.
Show the owner how to find `.veebzy/UPDATE.md` even if their agent ignores
hidden folders. For attached or customized instructions, propose a pointer
in the file they already use; leave it alone without separate approval.

For provider continuity, try `brief` from a second authorized client without
giving it the job ID. Have it find the owner, latest verified result and
next safe step. For [interrupted external actions](docs/walkthrough.md#switch-clients-mid-job),
use a disposable destination and verify its records independently. Never
test a switch by repeating a real purchase, shipment or send.

Keep extras separate. `ui` runs in the foreground. Preview `sync-harnesses`
and review targets and snippets before applying. Import only completed
handoffs. Review check commands and retrieval adapters before enabling them.
For configured hooks or workers, show `automation plan` and leave them
inactive until the owner authorizes that fingerprint. Prove a connection
with a disposable task and its receipt before offering unattended use.
Never apply `schedule` during onboarding or claim an unverified connection.
