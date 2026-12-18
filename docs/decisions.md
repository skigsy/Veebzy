# Product decisions

## Hard architectural lines

| Invariant | What Veebzy enforces |
| --- | --- |
| **Dependency budget** | 1 Rust binary, 6 direct runtime crates, bundled SQLite WAL (`Cargo.toml`); zero JS build step, zero CDN, zero vector DB. |
| **Local-disk enforcement** | Rejects network shares via `GetDriveTypeW` (Windows) and `df -P` (Unix) so SQLite stays on one local disk. |
| **Work serialization** | SQLite `IMMEDIATE` transactions serialize overlapping claims; expired holds block writes instead of silently stealing ownership. |
| **Anti-hallucination search** | Built-in FTS5 + SHA-256 `source_hash`; changed files return `match_status: "stale"` with the old quote withheld. |
| **Crash-safe external actions** | Intent is committed before the process boundary; pending actions hard-lock the job until a read-only `work reconcile` confirms the receipt. |
| **Anti-enclosure licensing** | Engine is `AGPL-3.0-only`; every generated workspace file, starter skill, template, card, and handoff is `CC0-1.0` with zero copyleft spillover. |

### Coordination and claims

The first useful result is an agent picking up another thread's work with the evidence intact. [Agent-led setup](../INSTALL.md) follows one task before recommending a change. If the route works, stop. If the decision is hard to find, point to it in the existing instructions. Neither requires a binary. Standalone Blueprint checks need the binary but no workspace. Only propose a workspace for a new shared home, coordination, search or history. The terminal `guide` uses the owner's answers, not automatic approval detection, and only suggests instruction text.

One Rust binary bundles SQLite, the installer, templates, search and the work ledger. A workspace profile changes the recommended guides, folder label and first task, not the runtime.

One machine owns a database. Immediate transactions serialize competing reservations. Owners are cooperative labels, without authentication. Prerequisites refer to existing jobs, which keeps the graph acyclic. Expiry blocks writes and preserves the hold until a known writer reconciles it. Checkpoint and transfer history remains queryable with the job.

A job is the unit of handoff. Its claim, messages and history live in the ledger. Its handoff is a Markdown file in Handoffs that any agent or person can read without the binary. The ledger records the file's SHA-256 at claim, checkpoint, snapshot, ordinary transfer, done and cancellation. A takeover with `--writer-stopped` preserves the earlier fingerprint so an interrupted draft stays visibly uncheckpointed. The template follows how real handoffs are written: a lead on what finished and changed, then Verification and Next. Closing requires a lead line in the handoff. Review approvals bound to a revision are deferred until real use calls for them. In practice most handoffs are a single short file that no one formally approves.

### Optional hard-proof closure

A local workspace can opt into `"require_verify": true` inside `"work"` in
`.veebzy/config.json`, keeping `"backend": "local"`. The default is false and
serializes as exactly `{"backend":"local"}`, so existing configs and automation
fingerprints do not change. With the switch on, `work done` maps
each claimed scope to registered or adopted systems by ID prefix: `site` or
`site/docs` matches system `site`, case-insensitively and only at a path
boundary. A job with no matching system is refused with adopt/register,
`--verify NAME`, and disable guidance. Every matched system must have a latest
verify observation (kind `verify`, written by `verify` or `run-checks` running
a configured `check_cmd`) whose state is `ok`, whose `at` is at or after the
job's ownership start (the latest `claimed` or `start` event), and whose
`at + minutes * 60` is still in the future, the same freshness rule `report`
uses. Manual `observe` and path `probe` rows are health observations; they
never satisfy the gate or replace the latest verify, even if they write a
newer `ok` row. Failures name each system, its latest verify state and time,
and the verify command to run, quoted when the system name contains spaces;
registered IDs with other shell-special characters are reported without a
copy-paste command instead of printing an unsafe one.
The gate runs inside the existing close transaction before archiving or
changing state, and applies to CLI, MCP, remote clients and workers because
they all call `work done` on the host. External `command` work adapters and
cancellation are outside the gate. It proves a real command passed during the
job while current, not that the command tests the changed files or that files
stayed unchanged after the verify. Ownership and observation timestamps use
whole Unix seconds, so a verify recorded in the same second as the claim or
start counts; run the check after the claim when exact ordering matters.
Because the automation policy fingerprint includes `plan.work`, enabling the
switch changes the fingerprint and requires owner reapproval before enrolled
automation runs; `automation plan` prints `work` alongside `apps` and
`automation` in its JSON so the covered work policy is visible.

`work done ... --verify NAME` names one registered or adopted system
explicitly. The named system joins any systems matched from the claimed
paths; it never replaces them, so the flag cannot bypass a matched check and
lets an unmapped claim name its proof system. Passing `--verify` runs the
same gate for that job even when the workspace switch is off, with a
per-job message instead of the workspace policy note. In the local backend an
unknown name is refused; a blank name is refused before any backend dispatch.
A nonblank `verify` is forwarded to an external `command` adapter as an
optional `done` field, and that adapter owns checking the name and enforcing
proof. The MCP `work_done` tool exposes `verify` as an optional string
argument.

### Evidence, citations, and snapshots

Schema 6 records file fingerprints when a job acquires ownership, not when
it joins the queue. `work show` and `brief` report net changes, not every
intermediate write. Release freezes the paths leaving the claim. Retained
paths keep their baseline through transfers until release, done or cancel.
Closed jobs read saved paths, never the current tree. Jobs already active
or closed at upgrade have no baseline; Veebzy does not invent one.

Each scan skips dot entries and links, visits up to 5,000 entries and hashes
up to 64 MiB. Files beyond the byte budget use size and modification time;
same-size edits with preserved times can be missed there. The report flags
metadata estimates and partial scans. `work show` previews ten changed paths.
Ordinary jobs do not copy file contents. [Explicit snapshots](walkthrough.md#save-and-recover-job-evidence)
store a manifest per revision and deduplicate file bytes by SHA-256 in the
local database. They do not renew a lease, approve work or close a job.

Messages coordinate without granting anything. Requests go from a waiting claim to every current blocker and stay open until answered or the requester starts. Notes attach to any job, and an owner's inbox shows those added since the owner last acted on it. Delivery is pull-only. Nothing notifies an idle thread.

### Updates, automation, and guarded actions

Schema changes ship as numbered migrations. Fresh workspaces apply the same migrations as upgraded ones. [Owner-led updates](../UPDATE.md) separate review from the only command that migrates existing workspaces, `upgrade`. `update-plan` reads a stopped ledger without writing SQLite sidecars. Preview and apply use the same change list. A SHA-256 binds the workspace, build, file states, selections and planned operations; the owner's decision stays in their approval system. Apply verifies the original files and rehearses the same migrations on a restored copy. Use that plan's backup for rollback, not a potentially older `veebzy-previous` file.

Instruction refresh is opt-in. With `--instructions`, a selected instruction can be replaced if it matches the digest recorded in `.veebzy/instructions.json` or a historical rendering in `assets/releases`. Line endings don't count as an edit. Other files stay put; suggestions go to `.veebzy/updates` without replacing existing drafts. Veebzy doesn't merge.

MCP is read-only by default. Each tool runs one fixed CLI command. Local
keyword search cites lines. `find --json` emits structured citation evidence with `path`, `source_hash`,
revision, start, end, text and match_status fields. Hashes are SHA-256 over
file bytes; offsets count Unicode scalar values after a byte order mark.
Folder sweeps index text independently of opt-in file watches.

Schema 7 adds [automation](automation.md). One locked `run-checks` pass handles
content polling, hook delivery, worker dispatch and Friday catch-up. This
reuses the existing scheduler instead of adding a resident process. SQLite
records health transitions and closed jobs even between passes. Save launch
intent before crossing the process boundary: a lost reply costs a manual
reconciliation rather than a duplicate writer. Only the host selects executable
arguments, scope and task. A thread bridge owns app-specific identity, permission
and revision checks. The local ledger owns claims and handoff evidence.

Schema 8 records [external actions](walkthrough.md#switch-clients-mid-job)
before starting a program. One workspace-wide key binds a job and SHA-256 of
the argument vector, not its owner. Keep the adapter, destination and inputs
stable; the digest doesn't cover executable contents or the environment.
The per-job lock spans execution, not a database transaction. Only a matching
receipt clears a pending action. `brief` and `work show` withhold a pending or
already applied Next line; `handoff-read` adds a notice above the original file.
Only a trusted adapter can establish what actually happened at the destination.
Restoring an older database loses newer receipts. Reconcile with each destination
before resuming; neither restore nor migration recreates unrecorded actions.

Schema 9 adds observation provenance (`manual`, `probe`, `verify`). Existing
observations default to `manual`. Hard-proof closure reads only `verify` rows,
so `probe` and manual `observe` health updates never satisfy the gate or
replace a failed verify. `verify` and `run-checks` check commands write
`verify`; `probe` writes `probe`; `observe` and watch-change notices write
`manual`.

Adoption references an existing project where it lives. The preview reads only shallow markers. Applying indexes the project's Markdown and text files, registers the folder on the system map, writes a card in the projects folder and lists the folder as a source. The card belongs to the owner once written: rerunning keeps it, the registration and the source list as they are. Checks are suggested from the project's files and never run on their own. `verify` runs one in the foreground in the project's folder and records the exit code and duration as an observation, so `report` and `brief` show a checked result rather than a claim. Sweeps skip folders marked with CACHEDIR.TAG, so build output stays out of search.

Operator guides keep credentials, accounts and provider choices outside the distributable. Start with local evidence. Introduce each external connector independently with its own permissions, read-only check, failure behavior and rollback procedure.

Storage is a new-workspace choice, independent of guide packs. `guide`,
`init --storage` and JSON `setup` share a plan that saves only the selected
roles, not backup answers or an absolute storage path. The sibling takes
its name from the workspace directory, not the display name. This keeps
rebuildable output outside the working tree without moving originals or
changing an existing backup. `doctor` checks the layout, never infers backup
coverage, and does not recreate missing folders. Only an independent
[restore drill](walkthrough.md#test-a-sample-restore) tests recovery.

### Reproducible builds and licensing

Windows release builds are reproducible. `.cargo/config.toml` passes the MSVC linker `/Brepro`, which replaces the link timestamp with a content hash. Ordinary builds still embed dependency source paths under the builder's Cargo home, including the user name, in panic locations, so they match only for the same Cargo home. Veebzy's own sources compile with relative paths. `scripts/release.ps1` builds binaries for publication with `--remap-path-prefix` for the Cargo home and the checkout, keeps `/Brepro` and fails if a local path remains. That covers the gap until Cargo's `trim-paths` is stable. It passes the remaps through `--config` for the host target, which Cargo joins with the `/Brepro` entry, because `RUSTFLAGS` would replace it. It is a PowerShell script because it only wraps Cargo, and PowerShell runs on every supported platform.

A second machine with the same rustc but an older Visual Studio Build Tools patch and Windows SDK build produced different bytes. Every Rust function matched. The differences were in the bundled SQLite, which `cl.exe` compiles against the SDK headers, and in `kernel32.lib` import hints. The toolset folder and SDK folder names were the same on both machines, so the script reports the `cl.exe` file version and the SDK's installed build rather than folder names.

Veebzy is licensed AGPL-3.0-only, the strongest widely used copyleft. Anyone who distributes Veebzy or a work containing its code, or serves a modified version over a network, must publish that work's complete source under the same terms. "Only" keeps a later license version from relaxing that without the copyright holder. Every source file carries a copyright line and an SPDX identifier, and `--help` and the local dashboard show the legal notice that modified versions must keep showing. Generated workspace files, starter skills, templates, project cards, and handoffs written into a user's workspace are dedicated under `CC0-1.0` so owners can edit and use them in private or commercial work without copyleft spillover. Every shipped dependency is MIT, Apache-2.0, Zlib, Unlicense or Unicode-3.0, and SQLite is public domain, so all of them can be combined with the AGPL.

THIRD-PARTY-NOTICES.txt carries the license text and copyright notices of every package compiled into the executable on Windows, Linux and macOS. `scripts/notices.ps1` writes it from Cargo.lock and Cargo's copies of the package sources. Where a package offers a choice that includes MIT, Veebzy uses MIT, so one short text covers it. The script stops on any license expression it does not know, which turns a new dependency into a license review, and `release.ps1` refuses to build while the file is out of date. Contributions come in under the agreement in CONTRIBUTING.md, which gives the owner the right to license them under other terms too. Without it, every outside contribution would be available only under the AGPL, and a separate commercial license would need each contributor's consent.

Before distribution, review the complete Git history, verify fresh installs on supported platforms and package tested binaries. The current checkout is a development preview.

## Project blueprints

`blueprint` works on a local project folder without adopting it or opening a
ledger. Relative Blueprint arguments (including `--graph` and `--avoid`) start
at the current directory, or at `-C DIR` when supplied. The five layouts are
`workflow`, `records`, `research-base`, `team-map` and `codebase-map`.
Only `scaffold --apply`, `index --write` and `links --graph FILE.json` write.
Scaffolding refuses to overwrite any existing planned file. `blueprint index` generates `INDEX.md`;
plain `veebzy index` updates the search database instead.

Blueprint describes a reusable project. A job's handoff records what happened
on that run, including verification and the next action. A passing Blueprint
check does not approve or close a job.

In a fresh workspace, `doctor` requires each skill's `SKILL.md` but only warns
about missing Blueprint guides or templates. Approved instruction refresh restores missing files
and preserves edits. Attached workspaces keep their own skills.

`audit` lists roles, incoming links and case collisions. `check` reports the
first nonempty root entry file in adoption order: `AGENTS.md`, `README.md`,
`STATUS.md`, `CLAUDE.md`, `GEMINI.md` or `START_HERE.md`. This is a starting
point, not proof that a decision is current. Use `links` alone for projects
with other entry conventions.

Every scaffold includes a root `BLUEPRINT.md`. Its presence requires a
nonempty `README.md` and a `STEP.md` in each `Steps/` subfolder. Without
it, unrelated subfolders need no contract. Existing `Steps/*/STEP.md`
contracts are still checked. Missing sections, failed reviews and broken
links are errors. Missing reviews are pending, not approvals. Blueprint
READMEs over 60 lines and steps over roughly 8,000 tokens are warnings.
Markdown links and citations decode percent escapes once (`%20` for a space,
`%26` for `&`). Only `STEP.md` treats backticked paths under `## Inputs`
as literal filenames. Other documents can list API values such as
`application/json` there without declaring a file dependency.
The link scan skips the contents of top-level `Archive/` and `Templates/`
and the templates of nested skills and Blueprints. Links *to* a template
still have to resolve.
`quotes` matches single-line quoted blockquotes exactly against linked local
sources and screens `Reference/avoid-terms.txt` or `--avoid FILE`.

From the workspace root, export to a new file, preview and then merge:

```sh
veebzy blueprint links Projects/Weekly --graph weekly.json
veebzy import weekly.json
veebzy import weekly.json --apply
veebzy report
```

Document IDs include the project path. Separate `links` and `reads` edges
preserve both a Markdown link and a step input to the same target. Use `ui`
to explore the merged graph. Do not prune a shared map with one project's export.

## System graph

`Mainframe/map.md` is a generated snapshot of the same records as `report`,
plus the configured source roots. Register, apply an import or adoption,
or record a check to refresh it. Use `report` for live freshness. The map
can contain private paths and check receipts. Keep it local. Veebzy checks
the previous map's SHA-256 before replacement and leaves an existing owner
map or edited copy alone. Move that copy aside to resume generation.
Folder READMEs are created only when missing. `upgrade` adds them to older
workspaces. The name `README` is reserved for folder guidance, not job IDs
or project cards.

`import FILE` previews a transactional merge. `--apply` commits it. `--prune`
also removes omitted edges, systems and their observations. Back up first.
`export` prints the normalized graph, not local watch paths or observations.

```json
{"components":[{"id":"app","owner":"dev","recovery":"restart","group":"web","type":"service","summary":"Store","status":"planned"},{"id":"db","owner_record":"ops","detail":"restore"}],"connections":[{"from":"app","to":"db","relationship":"reads"}]}
```

`from` is the consumer, `to` the provider. Supply distinct connection `id`s
for parallel relationships. Imported graphs can contain cycles; impact counts
each downstream system once. Status is descriptive, not health evidence.
Attach treats all instructions as owner-managed; upgrades stage suggestions
only. Project discovery stops at the first marker in each subtree and skips
hidden directories, node_modules and CACHEDIR.TAG trees. Scan owner defaults
to `me`; adopt individually for custom names or owners.

## Pulse and memory

`observe --batch FILE` (or `-` for stdin) accepts a JSON array like
`[{"id":"app","state":"ok","evidence":"smoke test","at":1700000000}]`.
Time defaults to now (Unix seconds); states are ok, failed or unknown. A bad
entry rejects the batch. Newer evidence wins over late arrivals.

`register`, `adopt` and `import` accept `--check-cmd` as whitespace-separated
arguments or a JSON string array for exact quoting. No implicit shell.
Import applies the explicit command to all incoming systems, never trusting
executable fields in data. Set `--minutes` on register or adopt (default
1440). Run checks from the workspace. A command takes precedence over a path
probe so a present directory cannot hide a failing test. `run-checks` locks
against overlapping runs. `--emit-feed FILE.md` replaces that Markdown feed.
`schedule [--remove]` previews one five-minute Task Scheduler (logged-in
user), launchd or systemd user timer per workspace; add `--apply` separately.

`import-handoffs DIR` accepts a workspace or its Handoffs or runs folder.
Supply completed work only. Flat ID.md, done/ID.md and runs/ID/stages/*/outputs/handoff.md
are indexed at source; a snapshot in Handoffs/done supports job history. Multiple
stages get stage suffixes. Conflicting IDs stop the import; identical reruns
are safe. Blank templates are skipped.

Optional config key `"retrieval":{"command":["search-cli","--json"]}` runs
in the workspace with one appended phrase argument. Return an `evidence`
array in the citation format above. JSON results identify `backend` as
`command` or `fts5`. A missing, failing or malformed provider emits a warning
and falls back locally. Only configure trusted programs.

## One authority

`work.backend` defaults to `local`. Stop writers and close open jobs before
changing authority. In config.json, `"work":{"backend":"command","command":["adapter"]}`
runs an approved program in the workspace. One JSON line on stdin, one JSON
reply on stdout: `{"ok":true,"output":"active"}` or `{"ok":false,"error":"busy"}`.
Failure never falls back. The adapter owns claims, handoffs and lease checks.
`brief` uses its status, not local claim history. Example input:

```json
{"operation":"claim","id":"edit","owner":"a","paths":["src"],"brief":"Fix","after":[],"request_id":null,"incident":null,"external_ref":null}
```

Operations use CLI names and snake_case fields. start/check/checkpoint/release/
transfer/done/cancel/request/reply/run take id and owner, plus respectively:
nothing, path, note, path/evidence/keep[], next/note, evidence, reason, message,
requester/message, command[]. `done` accepts an optional `verify` system string;
a blank value is refused before dispatch and a nonblank value is forwarded to
the external adapter, which owns validating the name and enforcing proof. note
takes id/author/text, inbox owner, show id, status no fields. Local `--request-id` is unique; `--incident` and `--external-ref`
are labels. `run` requires live ownership and prevents concurrent release,
transfer, close or a second run. It does not sandbox the process.

`sync-harnesses` uses the setup app list or, if empty, detects local tools
and rule files. Unknown labels get numbered folders and generic snippets,
not invented client settings. Override the selection in `.veebzy/harnesses.json`
like `{"harnesses":["codex","claude","gemini","copilot","cursor"]}` to select.
`--apply` creates missing rule pointers, skill lists and per-client MCP snippets
under `.veebzy/harnesses/` for manual registration. Doctor reports drift.
`mcp --allow-work-writes` adds work_claim, work_start, work_transfer, work_checkpoint, work_release,
work_request, work_reply, work_done and work_cancel with explicit owner. No implicit global installs.

On the host machine set a random `VEEBZY_TOKEN` in the environment and run
`serve --bind 127.0.0.1:7420 --token-env VEEBZY_TOKEN`. Use loopback through
a tunnel or a trusted encrypted overlay (100.64.0.0/10); HTTP itself has no
TLS. Never expose it publicly. Clients use the same environment secret and
`--remote http://127.0.0.1:7420 brief` or a database-free folder containing
`.veebzy/remote.json` with `{"url":"http://127.0.0.1:7420","token_env":"VEEBZY_TOKEN"}`.
POST `/v1` uses bearer authentication, a JSON argv array and an
`{ok,stdout,stderr}` response. Brief, work (except run, reconcile, snapshot, snapshots and recover), find,
report, impact, history, handoff-read, automation events and threads, and
read-only reviews are supported. MCP stays on client stdio and forwards
tool calls. All token holders can coordinate work. Approved route discovery
and dispatch require `--allow-dispatch` on the host and, for MCP, the client.

## One confirmation, local views

`init [DIR]` defaults to the current directory. A missing destination gets
the standard setup; an existing folder gets attach. Scan Projects when it
exists, otherwise the destination's subfolders. Look for registry.json at the
root and one level down. Cards precede graph merges, preserving their watch
paths. `--preview` or noninteractive input previews without writing; `--apply`
confirms. A partial failure leaves completed steps intact for inspection.
Harness detection does not authorize sync, schedules or imported code.

`ui --bind 127.0.0.1:7421` serves embedded assets on loopback only. Use a
trusted local machine: other local processes can read this dashboard. Solid
links are direct, dashed links show transitive impact depth. The board polls
every 15 seconds. A command authority supplies its own status and inbox.
Handoff files are read from the workspace. Search uses the CLI citation
backend. No JavaScript build step, CDN, remote UI or write endpoint.
