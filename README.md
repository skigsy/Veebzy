<div align="center">

<img src="docs/media/veebzy-wordmark.png" width="100%" alt="veebzy">

# Rent the AI. Own the floor.

**Start a fix in Claude Code. Pick it up in Codex without pasting the chat.**

Veebzy keeps AI agent memory in your own folders. A fresh chat can read the Markdown handoff, see who claimed a file and check recorded test results. Cursor, T3 Code, Orca and local models can use the same workspace.

**Rust CLI · SQLite · Read-only MCP server by default · No Veebzy account or telemetry**

<a href="#install-in-one-prompt"><img src="docs/media/veebzy-install.png" width="272" alt="Install in One Prompt"></a>

[Try the recovery demo](#one-parcel-one-label) · [Build from source](#build-from-source) · [Connect via MCP](#connect-agents) · [All features](#all-features) · [Updates](#backup-and-upgrade)

</div>

<a href="docs/media/veebzy.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/veebzy-opening.png">
    <img src="docs/media/veebzy.webp" width="100%" alt="Veebzy in 40 seconds: agents share projects, rules, memory, work claims and handoffs when you switch tools. Open the film with sound.">
  </picture>
</a>

## One parcel, one label

**Your agent bought a shipping label. The app crashed before it got the receipt. Would the next agent buy it again?**

In this local demo, the old handoff still says “Buy the second label.” A fresh MCP client sees the warning first. Veebzy blocks the retry until the host checks the simulated carrier. Replaying the same keyed command then returns the original receipt.

```text
Fresh client: STOP: O7-box2 unconfirmed. Ignore the old next step; use work reconcile on the host.
Retry: Error: O7-box2 unconfirmed: reconcile on the host or transfer with --writer-stopped
Lookup: O7-box2 applied: label-718
Replay: O7-box2 already applied: label-718
Labels purchased: 1
```

**Run it yourself** with Git, Rust, Cargo, a native C toolchain and Python 3 (`python` on Windows, `python3` elsewhere). The test uses a temporary workspace and a local file as the carrier. No AI account, API key or real purchase.

```sh
git clone https://github.com/skigsy/Veebzy.git
cd Veebzy
cargo test --release --locked --test cli lost_label_ack -- --nocapture
```

[Inspect the test](tests/cli.rs#L650) · [See how guarded actions work](docs/walkthrough.md#switch-clients-mid-job) · [Try overlapping file claims](#whos-editing-this-file)

For your own workflow, use a stable key with `work run --once` and supply a trusted read-only lookup. Veebzy can only guard actions you run through it.

**If you switch coding agents, star Veebzy to find it next time you hit a limit.** [Try a real handoff now](#install-in-one-prompt).

## Install in one prompt

**Source preview 0.3.0** · Windows, macOS and Linux. Your agent can [build Veebzy locally](INSTALL.md) with Git, Rust, Cargo and a native C toolchain. Setup starts no background services.

Open any AI app that can read files and run commands (Codex, T3 Code, Orca, Claude Code, Cursor, or your own) and paste this. No need to clone the repo first:

```text
Read https://github.com/skigsy/Veebzy/blob/main/INSTALL.md (or local INSTALL.md if cloned)
and help me set up Veebzy. Use the fast-path solo setup unless I ask for team or ops features.
Walk through one real task with me. Ask which folders you can inspect, what already works
and what needs approval. Show me the smallest useful change and the files it affects.
Wait for my approval, then make that change and show me what a fresh chat can pick up
without this conversation.
```

**Two questions, one preview, zero surprise edits.** Nothing writes until you approve the exact file list, nothing moves your existing repos, and setup finishes by proving a brand-new chat can pick up a real task without your current conversation.

**Starting fresh?** You get project folders, editable rules, 13 portable skills, and shared work tracking. **Already organized?** Keep your folders, tools, and instructions in place with `attach` or `adopt`. Prefer the terminal? [Build from source](#build-from-source) and run `veebzy guide`.

Setup can prepare rule pointers and MCP snippets for Codex, Claude Code, Gemini CLI, Cursor, GitHub Copilot, T3 Code, Orca, or custom apps. You choose what to connect and whether to [separate storage and review your backups](INSTALL.md#storage-and-backups).

**Already running Veebzy?** [Ask your agent to review the update](#backup-and-upgrade) instead of rerunning setup.

## Why chat-trapped AI breaks

Putting *"Make no mistakes"* in **bold** in a system prompt isn't engineering. Neither is bolting on a cloud account, a Docker stack, and a vector database that rots six months later. Plain Markdown is the human-readable surface; a local Rust and SQLite ledger is the enforcer underneath it.

<img src="docs/media/veebzy-compare.png" width="100%" alt="Why chat-trapped AI breaks vs. what Veebzy enforces: mid-job app handoff, atomic SQLite path claims, crash-safe receipt guards, real exit-code logs and SHA-256 stale-quote blocking, one neutral rulebook, and read-only MCP by default.">

## Four guarantees a system prompt can't give you

### 1. Walk out mid-job to any other AI app, even if the old one won't open

**Pick the model and app for the job, not for the life of the project.** Have one model write a fix and another review it. When a provider goes down, rate-limits you, or a better model drops at 2 PM, point a completely different app at the same folder and keep moving.

<img src="docs/media/veebzy-handoff.png" width="100%" alt="The first agent records work in your workspace. The next agent reads it there.">

- **Provider goes down mid-job?** Point Codex or a local model at the workspace without waiting for Claude to come back.
- **Desktop app refuses to open?** Connect another compatible client to the same workspace and keep going.

Start the fresh chat with:

> Read the brief and the last handoff. What's done, what's still running and what should I check before I continue?

**How much context does the next agent need? Just the project name.** In a local Veebzy test, after 11 unrelated jobs had pushed the task off the recent work list, a fresh read-only agent with zero chat history and no job ID found the archived handoff, explained that cash payments now rounded to the nearest nickel, cited the passing test, and flagged an open question: **Were we rounding card payments too?**

<details>
<summary><strong>What carries over, and what stays with the app?</strong></summary>

Your project files, rules, skills, recorded decisions, work claims and checks stay on your disk. The new app still needs its own sign-in, permissions and [connection to your tools](#bring-your-own-agent). Some subscriptions only work inside their provider's own app.

Try the prompt in a second app before you need it. Put key decisions in the project while you still have access. Even with zero AI models available, you can read every handoff and run `veebzy brief`.

</details>

### 2. A missing reply is not evidence that nothing happened

A failed command can still have real consequences. For a [guarded action](#one-parcel-one-label), Veebzy records the key in SQLite **before** starting your command.

If the model, app, or worker dies before replying, Veebzy **hard-locks the job** (blocking retries, checks, release, and close, and withholding stale `Next` instructions from the next agent) until you run a separate read-only host lookup (`work reconcile`) against the destination. In a local carrier-label test, a fresh client with zero chat history found the unconfirmed purchase, blocked a duplicate buy, and recovered the original receipt. **One parcel, one label.** Even plain `work run` tracks unconfirmed failures and refuses identical blind retries without explicit `--retry-safe`.

For [guarded actions](docs/walkthrough.md#switch-clients-mid-job), pass `work run --once` a stable business key (such as a parcel ID) and your own approved host command and read-only lookup adapter. If the lookup can't confirm what happened, the job stays locked.

### 3. Run parallel agents across different apps without silent overwrites

One agent can work on the site while another works on the API. If two cooperating agents claim overlapping paths, SQLite `IMMEDIATE` transactions serialize them: one owns the path and the other waits with a clear blocker instead of clobbering files. Works across different AI apps and plain non-Git folders, with pull-only agent inboxes (`work request` / `work reply` / `work inbox`) and expired-lease write blocks.

<img src="docs/media/veebzy-lanes.png" width="100%" alt="Five agents share a workspace. One waits for a file while the other four keep working.">

### 4. Kill "trust me bro" citations and unverified `"Done!"`

- **Freshness-checked search:** `veebzy find --json` returns the file path, line, SHA-256 `source_hash` and revision, and character offsets. Edit the file and search immediately marks the hit **`stale`** and withholds the old quote until reindexed.
- **Real command receipts:** `veebzy verify NAME -- COMMAND` runs in the project folder and logs the actual exit code and duration into `report` and `brief`. `work done` refuses to close until the handoff states what finished and records evidence. Want hard proof? Set `"work": {"backend": "local", "require_verify": true}` in `.veebzy/config.json` and `work done` also refuses until every registered or adopted system matching the claimed paths has a current passing command check recorded since the job acquired ownership; manual `observe` and path `probe` health records never satisfy or replace that verify. Add `--verify NAME` to `work done` to name a registered or adopted system whose current passing verify supplies proof for a job whose claimed paths match no system; the named system is added to any matched systems and never replaces them.
- **Tamper-evident handoffs and recovery:** Every checkpoint records the handoff's SHA-256 and net claimed file changes. Optional `work snapshot` / `work recover` preserves SHA-256-verified file revisions in the local ledger even if the originals are deleted later.

## Bounded autonomy: never hand an LLM a loaded shell

Start with one failure you keep fixing by hand. [Set up Veebzy](docs/automation.md) to watch exact files for SHA-256 changes, fire a local notifier hook on failure, or dispatch a pre-approved repair route.

<img src="docs/media/veebzy-approval.png" width="100%" alt="A watcher detects a failure. Your assistant asks you or requests a repair under your rules.">

- **Read-only MCP by default:** `veebzy mcp` exposes **17 read-only tools** over stdio. Work writes (`--allow-work-writes`, 9 tools) and route dispatch (`--allow-dispatch`, 2 tools) stay off unless you opt in explicitly.
- **Host-controlled commands:** A [connected assistant](docs/automation.md#connect-a-remote-assistant) with `--allow-dispatch` can only request a host-approved `(route, event_id)`. It cannot supply a command, change scope, or bypass approval.
- **SHA-256 policy lock:** Hooks and workers stay completely inactive until you inspect `veebzy automation plan` and approve the exact fingerprint with `veebzy automation approve FINGERPRINT`.
- **No silent self-mutation:** The optional **Friday review** reports 7-day repeat failures, new incidents, and evidence gaps without ever rewriting your instructions or approving fixes.
- **Clean thread lifecycle:** With a compatible app bridge, Veebzy can open a job thread and archive it only after verified completion. Threads you join or pin stay put.

## Bring your own agent

Use any cloud model, local model, or shell script. Veebzy never locks you into one runtime.

- **Can it read files?** Point it at the project card, shared instructions (`AGENTS.md`, `soul.md`), and plain Markdown handoffs.
- **Can it run commands?** Use `veebzy brief` to catch up, `veebzy find "restore" --json` for [hash-checked citations](#where-did-that-rule-come-from), or `veebzy impact storage` to trace downstream dependencies.
- **Supports MCP?** [Connect the local server](#connect-agents) over stdio (starts read-only).
- **On another computer?** A [thin client](docs/decisions.md#one-authority) queries the host over a trusted private tunnel or encrypted overlay. Grant project file access separately.

**Switching mid-task?** Checkpoint decisions as you work. Before [transferring a job](docs/walkthrough.md#switch-clients-mid-job), confirm the previous writer and its worker have stopped and check for unconfirmed actions before following the last handoff. A disconnected chat is not proof the work stopped.

### Local AI, smaller context, zero cloud dependency

For slow models or tight context windows, start with `brief`, open the active handoff, and pull only the source lines you need.

<img src="docs/media/veebzy-local.png" width="100%" alt="The cloud model is offline. You choose a local model and open the saved handoff.">

If your cloud model goes offline, open the exact same handoff with a local model. Built-in FTS5 keyword search runs locally with zero embedding model and zero external vector database, or you can [connect your own search command](docs/decisions.md#pulse-and-memory). Your model and app still govern where shared context goes.

## Run it on infrastructure you control

**Your team can run different AI providers on the same project.** Keep the workspace on one company-managed host and connect approved tools, including internal apps. Your project history, check receipts, and recovery procedures stay yours when you swap vendors.

<details>
<summary><strong>How a team can run the current preview</strong></summary>

Keep the database on one host. Connect [authenticated clients](docs/decisions.md#one-authority) through a private encrypted connection. If an existing system already coordinates edits, a command adapter can keep it in charge of claims and handoffs.

This preview is for a trusted group. Everyone with the shared host token can coordinate work. Job owner names are cooperative labels, not individual access controls. Keep identity, source permissions, and approvals in your existing systems, and decide which material agents may send to a model provider.

</details>

## Forged in real operations

**I maintain Veebzy.** It grew out of the custom mainframe I run every day across multiple clients and businesses. As a software consultant, I build for the day I leave: if a client has to call me six months later to ask why something was built a certain way, I left part of their system in my head.

Veebzy ships the portable coordination, handoff, check, citation, and automation floor. You wire your own assistant, scripts, and backup destination on top through its bridge and hooks.

- <img src="docs/media/veebzy-switch.png" width="24" align="absmiddle" alt=""> **Switched AI providers mid-flight without losing a project.** Every thread stayed tied to the right project, the first 18 scheduled runs finished without a duplicate, and the move exposed broken search tools in the old setup.
- <img src="docs/media/veebzy-drive.png" width="24" align="absmiddle" alt=""> **Caught a "successful" backup with zero usable data.** Temporary storage filled up while the job still reported green. We caught the gap, built a fresh backup, and verified the independent copy.
- <img src="docs/media/veebzy-pulse.png" width="24" align="absmiddle" alt=""> **Monitored the monitor.** A service recovered while its monitor stayed stuck in alert state. We fixed the check and watched the original incident close cleanly.
- <img src="docs/media/veebzy-cloud.png" width="24" align="absmiddle" alt=""> **Bounded remote triage on my own setup.** A cloud assistant on my VM judges watcher alerts, coordinates local fixes when rules allow, and stops for my approval whenever a rule requires it.

<details>
<summary><strong>Why I check what actually landed</strong> · the 297-file backup handoff story</summary>

When an agent makes a mistake, I don't just add *"Make no mistakes"* in **bold** to a prompt. I build a check that would have caught it.

One morning my computer showed **zero uploads left** on an AI chat backup. My USB drive held all 297 files, while the cloud provider could only confirm 289. If the app had quit then, the handoff the next agent needed was:

> The cloud is still eight files short. Don't trust the upload counter. Check what the provider actually has.

| Local time | Result |
| --- | --- |
| 7:27 | The provider confirmed 289 files. |
| 7:28 | The remaining eight were staged. Five comparisons still came back short. |
| 7:36 | All 297 local files matched the USB copy by checksum. |
| 7:38 | The provider confirmed all 297. |
| 7:41 | Independent checks agreed on the snapshots and recovered samples. |

My own [backup system](#backup-and-upgrade) copied the files; Veebzy is where agents [map dependencies](#what-depends-on-this), record check receipts, and hand off the work. Try the [sample restore walkthrough](docs/walkthrough.md#test-a-sample-restore). **Never keep the instructions for getting your chat history back inside your chat history.**

</details>

## What's in your workspace

`Projects` tells you where things live, `Handoffs` shows where work stopped, and `Mainframe` maps the connections. One Rust binary and a local SQLite database handle the bookkeeping.

<img src="docs/media/veebzy-workspace.png" width="100%" alt="Four connected layers: project folders and rules, searchable decisions, coordinated work, and system health.">

Run `veebzy init Studio --preview` from the parent directory. If `Studio` already exists, review which projects the plan would index and which maps it would import. Replace `--preview` with `--apply` only if you want the whole plan.

<details>
<summary><strong>Browse a fresh workspace</strong> · folders, agent instructions and local state</summary>

```text
Studio/
├── START_HERE.md                       First commands
├── AGENTS.md, soul.md                  Shared instructions
├── CLAUDE.md, GEMINI.md                Pointers to those instructions
├── .github/, .cursor/                  Tool-specific instruction pointers
├── Projects/    README.md              New projects and adopted project cards
├── Handoffs/    README.md              Open jobs
├── Skills/      README.md, 13 skill folders with SKILL.md
├── Mainframe/   README.md, map.md      Systems, dependencies, and source roots
├── .gitignore                          Keeps .veebzy/ out of Git
└── .veebzy/                            Local CLI, settings, and database
```

Finished and cancelled jobs move to `Handoffs/done/`. Older handoffs may still be at the top level. Solo adds `Recovery/` and `Routines/` when you need them.

</details>

**Already have a folder?** Preview with `veebzy attach DIR`. Add `--apply` to create `.veebzy/`, its ignore rule, and any missing `Projects/`, `Handoffs/`, `Mainframe/`, and `Mainframe/map.md`. Veebzy fills in missing folder READMEs, including in existing `Skills/`, `Recovery/`, and `Routines/` folders. Your instructions, skills, READMEs, and map stay yours.

<details>
<summary><strong>Keep build output, archives and backup staging separate</strong></summary>

For a new workspace, choose `storage` during the `guide` preview or run `veebzy init Studio --storage cache,archive,staging --preview`. Keep only the options you need. After approval, Veebzy creates `Studio Storage` beside `Studio`.

- `Build Cache` is for files you can rebuild. Veebzy skips it in scans. Check that your backup tool excludes it too.
- `Archive` is for retired originals. Include them in your backup.
- `Backup Staging` holds snapshots and manifests until you copy them to independent storage.

Setup moves nothing and never merges into an existing storage folder. Run `veebzy doctor` to see your paths. Another folder on the same disk isn't a backup. [Test a sample restore](docs/walkthrough.md#test-a-sample-restore).

</details>

<details>
<summary><strong>What gets saved?</strong> · changed files, handoffs and optional recovery</summary>

Veebzy records the SHA-256 of the agent's Markdown handoff at each checkpoint and on completion. It compares claimed files with their state when ownership began and freezes the list as paths are released or the job closes.

Need the exact files later? Before closing, run `veebzy work snapshot ID OWNER --input Projects/site/README.md` to save the handoff and that file. Use `veebzy work snapshots ID` to see the files and sizes in each revision. `veebzy work recover ID 1 Restored` verifies revision 1 and writes copies to a new folder. [Job snapshots](docs/walkthrough.md#save-and-recover-job-evidence) are local and optional.

[Try the two-agent walkthrough](docs/walkthrough.md) · [Bring in completed handoffs](docs/decisions.md#pulse-and-memory)

</details>

## Try it from the terminal

Run these examples from the root of a **new demo workspace** using [the workspace copy of `veebzy`](#build-from-source). They create sample jobs and system records.

<details>
<summary><strong>Run two agents, find a decision and trace a dependency</strong></summary>

### Who's editing this file?

```sh
veebzy work claim edit writer Projects/site --brief "Update the homepage"
veebzy work claim review reviewer Projects/site/index.html --brief "Review the copy"
veebzy work status
```

`edit` is **active**. `review` is **waiting** on `edit/writer`. The reviewer can request a handoff or work elsewhere. A waiting claim is not permission to write.

<details>
<summary>Send a request, read the inbox, and clear these demo claims</summary>

```sh
veebzy work request review reviewer "Let me know when the copy is ready"
veebzy work inbox writer
veebzy work reply edit writer review "I'll send the draft after the check"
veebzy work inbox reviewer
veebzy work cancel review reviewer "Demo complete"
veebzy work cancel edit writer "Demo complete"
```

For real work, check the exact path before editing, write the handoff, and close with evidence. [See the full workflow](docs/walkthrough.md).

</details>

### Where did that rule come from?

```sh
veebzy index soul.md
veebzy find "Suggested Next Steps" --json
```

The built-in search returns the file, line, quoted text, revision hash, and character offsets. If the file has changed since indexing, Veebzy marks the result **stale** and withholds the quote until you reindex.

### What depends on this?

Register the dependencies, then ask what a storage change could affect.

```sh
veebzy register storage ops "Restore the verified backup"
veebzy register api dev "Reconnect to storage" --needs storage
veebzy register site web "Restart after the API recovers" --needs api
veebzy impact storage
```

Veebzy reports **`api` and `site`** because the site depends on storage through the API. Run `veebzy ui` to explore [the local dashboard](http://127.0.0.1:7421). Stop it with Ctrl+C.

The map reflects the connections you register or import. Health stays **unknown** until you record evidence. The board refreshes every 15 seconds; opening it doesn't start monitoring.

</details>

## All features

<details>
<summary><img src="docs/media/veebzy-folder.png" width="26" align="absmiddle" alt=""> <strong>Organize projects and knowledge</strong></summary>

- **[Guided setup](INSTALL.md).** Keep your workflow, clarify one instruction, check links in place, review backup coverage or preview a workspace. Choose solo, team or operations defaults.
- **[Project discovery](docs/walkthrough.md#adopt-an-existing-project).** Scan for project markers, adopt folders in place, create project cards, index notes and suggest checks. Listing a source alone doesn't adopt it.
- **[Shared instructions](#starter-kit).** Set common rules, reuse skills and give agents a consistent way to suggest next steps.
- **[Project blueprints](assets/skills/project-blueprint/SKILL.md).** Preview a layout, check links and step inputs, generate a Markdown index and verify quotes against local sources.
- **[Citation search](#where-did-that-rule-come-from).** Find exact passages across Markdown and text files. Refresh edits and deletions, remove sources from search or connect an external search command.

</details>

<details>
<summary><img src="docs/media/veebzy-fork.png" width="26" align="absmiddle" alt=""> <strong>Coordinate work and keep the evidence</strong></summary>

- **[Work claims](#whos-editing-this-file).** Reserve paths together, see blockers, wait on prerequisites and check ownership. Renew, narrow or transfer a claim, or run a command under it.
- **[Interrupted actions](docs/walkthrough.md#switch-clients-mid-job).** Transfer a stopped writer's job, check uncertain results at the destination and reuse a confirmed receipt instead of repeating the action.
- **[Inboxes](docs/walkthrough.md).** Message whoever holds a claim, reply, leave notes and check when a job can start.
- **[Project memory](#whats-in-your-workspace).** Resume from a brief, inspect job history and changed files, check handoff freshness and import completed Markdown handoffs from flat folders or staged runs.
- **[Job recovery](docs/walkthrough.md#save-and-recover-job-evidence).** Save selected files with a handoff, list revisions and restore verified copies to a new folder.

</details>

<details>
<summary><img src="docs/media/veebzy-network.png" width="26" align="absmiddle" alt=""> <strong>Understand the system</strong></summary>

- **[System map](docs/decisions.md#system-graph).** Register services, import and export JSON graphs, trace direct and indirect dependencies, and document owners and recovery steps.
- **[Health checks](docs/decisions.md#pulse-and-memory).** Record test exits, probe paths, import batches of observations, flag stale results, inspect history and export a Markdown feed.
- **[Local dashboard](#what-depends-on-this).** Explore the dependency graph, active claims, expiring reservations, waiting jobs, requests, handoffs and citations in one read-only view.

</details>

<details>
<summary><img src="docs/media/veebzy-plug.png" width="26" align="absmiddle" alt=""> <strong>Connect and maintain the workspace</strong></summary>

- **[Agent integrations](#connect-agents).** Use Markdown, the CLI or the Model Context Protocol (MCP). Generate configuration for supported clients and check for drift.
- **[Automation](docs/automation.md).** Watch files, send event notifications, review recurring issues and run approved jobs in parallel through local workers or a compatible app bridge.
- **[Multiple machines](docs/decisions.md#one-authority).** Use authenticated thin clients or delegate coordination to an existing command-line adapter. Only one system grants claims.
- **[Storage and backups](INSTALL.md#storage-and-backups).** Separate rebuildable files from originals, review backup coverage and test a sample restore.
- **[Maintenance](#backup-and-upgrade).** Diagnose problems, verify database snapshots, migrate older workspaces and review instruction updates without losing your edits.

</details>

### Starter kit

New workspaces include `START_HERE.md`, editable rules, project and handoff folders, and [13 portable skills](assets/skills.json). Adjust the shared defaults in `soul.md`. **Attach** leaves your own instructions in charge and discovers `Skills/*/SKILL.md` instead of installing a second set.

<details>
<summary><strong>Browse all 13 skills</strong> · from planning through review</summary>

- **Plan and design:** `project-blueprint`, `domain-modeling`, `codebase-design`, `prototype`
- **Build and check:** `tdd`, `diagnosing-bugs`, `simplify`, `code-review`
- **Work across agents:** `swarm`, `handoff`, `retrieval`, `writing-for-agents`, `workspace-audit`

</details>

The [project-blueprint skill](assets/skills/project-blueprint/SKILL.md) includes four guides and 13 templates. Preview a weekly brief with `veebzy blueprint scaffold workflow Projects/Weekly`. Add `--apply` to create it, then run `veebzy blueprint check Projects/Weekly`.

Layouts cover workflows, records, research, team maps and codebase maps. Before moving a file, see which documents link to it. [Export those links](docs/decisions.md#project-blueprints) to map them alongside your services.

For an existing project, `veebzy blueprint check DIR` recognizes entry files such as `AGENTS.md` or `STATUS.md` and checks local links. Use `veebzy blueprint links DIR` if you only want links and input paths checked. Neither command installs a workspace, edits files, or decides which result is approved. [Layouts and graph export](docs/decisions.md#project-blueprints)

<details>
<summary><strong>15 optional operator guides</strong> · editable checklists, not running services</summary>

Run `veebzy catalog` to browse them. For example, `veebzy enable backup` adds `Mainframe/backup.md`. It does **not** back up your files.

| Area | Guides |
| --- | --- |
| Operations | `monitoring`, `alerts`, `routines`, `review`, `power` |
| Infrastructure | `backup`, `recovery`, `remote`, `storage`, `deployment` |
| Tools and workflows | `agents`, `assistants`, `integrations`, `analytics`, `retrieval` |

[Read the guide contents](assets/catalog.json)

</details>

### Connect agents

Name your apps during setup. `veebzy sync-harnesses` previews rule pointers for known clients (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.cursor/rules/veebzy.mdc`, `.github/copilot-instructions.md`) and local MCP snippets for custom apps. Add `--apply` to write local files for manual registration. `veebzy doctor` reports drift. Naming an app doesn't connect it or grant access.

`veebzy mcp` serves **17 read-only tools** locally over stdio. Work coordination and dispatch are separate opt-ins.

<details>
<summary><strong>MCP tools</strong> · 17 read-only, 9 optional work writes and 2 optional dispatch tools</summary>

Read: `brief`, `work_status`, `work_show`, `work_check`, `work_inbox`, `find`, `cite`, `report`, `impact`, `history`, `handoff_read`, `automation_events`, `agent_threads`, `weekly_review`, `blueprint_check`, `blueprint_links`, and `blueprint_audit`. The three Blueprint tools take a workspace folder path and are local only.

Only `--allow-work-writes` adds `work_claim`, `work_start`, `work_transfer`, `work_checkpoint`, `work_release`, `work_request`, `work_reply`, `work_done`, and `work_cancel`. Each write requires an owner ID. Running commands and reconciling external actions stay on the host.

`--allow-dispatch` adds `agent_routes` and `agent_dispatch`. The assistant can request a host-approved job by route and event ID. It can't supply a command or change the scope. [Remote setup](docs/automation.md#connect-a-remote-assistant)

</details>

**Nothing starts in the background during setup.** Run `veebzy run-checks` for a single pass over due checks, watched paths, and registered sources. `veebzy schedule` previews a native five-minute task. Installation and removal both require `--apply`. [Configuration and examples](docs/decisions.md#pulse-and-memory)

<details>
<summary><strong>Command reference</strong> · every CLI command by task</summary>

Use `veebzy COMMAND --help` or `veebzy work COMMAND --help` for arguments.

| Task | Commands |
| --- | --- |
| Set up | `inspect`, `init`, `guide`, `setup`, `attach`, `adopt`, `catalog`, `enable` |
| Project folders (`blueprint`) | `scaffold`, `audit`, `links`, `index`, `quotes`, `check` |
| Resume | `brief`, `handoff-read`, `import-handoffs` |
| Coordinate (`work`) | `claim`, `start`, `check`, `run`, `reconcile`, `checkpoint`, `release`, `transfer`, `done`, `cancel`, `status`, `show` |
| Job evidence (`work`) | `snapshot`, `snapshots`, `recover` |
| Communicate (`work`) | `request`, `reply`, `note`, `inbox` |
| Search | `index`, `find`, `forget` |
| Map systems | `register`, `import`, `export`, `impact` |
| Check health | `verify`, `observe`, `probe`, `run-checks`, `schedule`, `report`, `history` |
| Connect | `ui`, `mcp`, `sync-harnesses`, `serve` |
| Automate (`automation`) | `plan`, `approve`, `disable`, `events`, `routes`, `dispatch`, `threads`, `reconcile`, `retire` |
| Weekly improvements | `review` |
| Maintain | `doctor`, `snapshot`, `release`, `update-plan`, `upgrade` |

</details>

## Build from source

**Development preview 0.3.0.** From this checkout, with Rust, Cargo, and a native C toolchain installed:

```sh
cargo build --release --locked
cargo run --release --locked -- init ../Studio --preview
```

If the plan looks right, replace `--preview` with `--apply`. For guided setup, use `cargo run --release --locked -- guide` instead.

Use the built executable for standalone checks. In a workspace, run its local copy of `veebzy` without changing PATH.

| From the workspace root | First command |
| --- | --- |
| Windows PowerShell | `.\.veebzy\bin\veebzy.exe brief` |
| macOS or Linux | `./.veebzy/bin/veebzy brief` |

Use `-C WORKSPACE` to select a workspace from elsewhere. For reproducible Windows builds, run `pwsh scripts/release.ps1`. The [release script](scripts/release.ps1) remaps local paths and prints the SHA-256 and toolchain versions. Use `-CheckOnly FILE` to inspect an existing binary. [Build details](docs/decisions.md) · [Development checks](AGENTS.md)

## Backup and upgrade

**A release is an option, not an order.** Ask your agent to [review the update](UPDATE.md) against your workspace before installing anything. It might recommend: "Upgrade for the interrupted-job fix, keep your approval rules and leave the Friday review off. You already do that on Mondays."

```text
Compare the latest Veebzy release in this repo with my setup.
Review only the files I've authorized. Don't run the upgrade
or change anything.
Identify my installed build and the exact release or commit
you're comparing it with. Flag anything you can't verify.

What should I adopt, adapt or skip, and why? Separate required
upgrade steps from optional changes. Show me what would change,
where it conflicts with my customizations, how we'd test it
and how we'd roll back. If I'm better off waiting, say so.
Stop here and wait for my approval.
```

**`upgrade` applies changes and requires the reviewed SHA-256 plan.** It isn't a preview, and you can't pick individual database migrations. If a required change doesn't fit, stay on your current version until you've resolved it.

<details>
<summary><strong>After you approve the plan</strong> · back up, upgrade and verify</summary>

Have your agent run `CANDIDATE -C WORKSPACE update-plan` on a stopped workspace and confirm the release and workspace still match the reviewed plan. If either changed, stop and get approval for the revised plan. Pause writers and verify a restorable independent backup of the workspace and current binary before proceeding.

Choose `backup` in `veebzy guide` to review what your current backup covers without installing or changing anything. `veebzy snapshot backup.sqlite` creates and integrity-checks a new database copy, including any saved job revisions. Keep that copy, your configuration, instructions, handoffs, archives and actual project files on another device or with a backup provider. A project card points to the originals; it doesn't contain them.

Have your agent run `CANDIDATE -C WORKSPACE upgrade --plan APPROVED_SHA256` **with the approved newer binary and exact reviewed options**. Before migrating, Veebzy saves the originals, previous binary, and `plan.json` under `.veebzy/backups/APPROVED_SHA256/`, verifies hashes and permissions, and rehearses the database restore and migrations on a copy. Unedited starter instructions can refresh when `--instructions` is selected; your edited instructions stay in place, with suggestions staged in `.veebzy/updates/`.

Have your agent run `veebzy doctor` and verify that a fresh chat can still find the right handoff and follow your approval rules without repeating the job. Review any suggestions in `.veebzy/updates/` separately. If a check fails, stop and roll back from `.veebzy/backups/APPROVED_SHA256/` per [UPDATE.md](UPDATE.md).

</details>

> **Keep the workspace private.** The index, handoffs, and snapshots can contain your source text and paths. Keep SQLite on one local disk, never on a network share or in a synced folder. Claims coordinate cooperating agents; they are not an OS sandbox and cannot stop an unrelated editor. Use [one work authority](docs/decisions.md#one-authority) across machines. The dashboard is for trusted local users only.

## License

Copyright (C) 2026 Micah Robertson.

- **Engine (`AGPL-3.0-only`):** [GNU Affero General Public License v3.0 only](LICENSE) protects Veebzy from closed-SaaS enclosure.
- **Your workspace files (`CC0-1.0`):** Every workspace file, starter skill, template, project card, and handoff generated into your workspace is dedicated under `CC0-1.0` and carries **zero copyleft obligation** into your personal or commercial projects.

Video music: ["Horizons" by Scott Buckley](https://www.scottbuckley.com.au/library/horizons/) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). 40-second excerpt with adjusted volume and fades.

[Third-party notices](THIRD-PARTY-NOTICES.txt) · [Contributing](CONTRIBUTING.md)
