<div align="center">

<img src="docs/media/veebzy-wordmark.png" width="100%" alt="veebzy">

# Switch AI without starting over

**If Claude went down tomorrow, could you pick up in Codex without opening Claude first?** What if Claude worked fine, but T3 Code wouldn't open?

Veebzy gives your agents a mainframe: a shared workspace for projects, decisions and handoffs. The next agent can see what changed, what passed and what still needs checking.

**You own the infrastructure. You choose who powers it.**

<a href="#install-in-one-prompt"><img src="docs/media/veebzy-install.png" width="272" alt="Install in One Prompt"></a>

[Switch apps or providers](#switch-apps-or-providers) · [Why I built it](#why-i-built-veebzy) · [Automation](#put-your-agents-to-work) · [For teams](#run-it-on-infrastructure-you-control) · [All features](#all-features) · [Updates](#backup-and-upgrade)

</div>

<a href="docs/media/veebzy.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/veebzy-opening.png">
    <img src="docs/media/veebzy.webp" width="100%" alt="Veebzy in 40 seconds: agents share projects, rules, memory, work claims and handoffs when you switch tools. Open the film with sound.">
  </picture>
</a>

## How my mainframe saved the day

**I maintain Veebzy.** It grew out of the custom mainframe I use every day to support multiple clients and businesses. Sometimes the entire enterprise is me.

<img src="docs/media/veebzy-cloud.png" width="26" align="absmiddle" alt=""> **My cloud assistant fixes problems on my local machines.** It runs on a virtual machine connected to my mainframe and judges the urgency of watcher alerts. When it's confident and my rules allow it, it works with local agents to fix the problem and verify the result. If my rules require approval, it flags me and waits.

<img src="docs/media/veebzy-drive.png" width="26" align="absmiddle" alt=""> **A backup job reported success. There was no usable backup.** The machine ran out of temporary storage. We lost that night's snapshot, made a fresh backup and verified the cloud copy.

<img src="docs/media/veebzy-switch.png" width="26" align="absmiddle" alt=""> **I switched AI providers without losing a conversation.** Every conversation stayed with the right project. The first 18 scheduled runs finished without a duplicate. We also found and fixed a problem in the old setup: search tools the agent couldn't use.

<img src="docs/media/veebzy-pulse.png" width="26" align="absmiddle" alt=""> **The monitor needed monitoring.** A service recovered, but the monitor never sent the all-clear. We fixed it and watched the original alert close on its own.

I can change **“Ask me before you fix this”** to **“Next time, handle it.”** Or change it back. With Veebzy, you [connect your own assistant and tools](#put-your-agents-to-work).

## Switch apps or providers

**I pick the model and provider for the job, not for the life of the project.** I might have one model write a fix and another review it. If a new model comes out this afternoon, I want to try it on the test that stumped the last one this morning.

My agents record decisions, checks and handoffs in the same workspace as they go, so I can switch even if the old app won't open.

<img src="docs/media/veebzy-handoff.png" width="100%" alt="The first agent records work in your workspace. The next agent reads it there.">

- **If Claude goes down mid-job,** I can point Codex at the workspace without waiting for Claude to come back.
- **If T3 Code breaks,** I can connect another compatible app to the same provider and workspace, keeping the same model.

Either way, I can start with:

> Read the brief and the last handoff. What's done, what's still running and what should I check before I continue?

<details>
<summary><strong>What carries over, and what do I have to set up again?</strong></summary>

Your project files, rules, skills, recorded decisions, work claims and checks stay where they are. The new app needs its own sign-in, permissions and [connection to your tools](#bring-your-own-agent). Some subscriptions only work in the provider's own app.

Try the prompt in a second app before you need it. If an important decision only exists in the old conversation, put it in the project while you still have access. Even without a model, you can read handoffs and run `veebzy brief`.

</details>

<details>
<summary><strong>What if the app died right after I paid for something?</strong></summary>

A missing reply doesn't tell you whether the payment went through. “Try again” can get expensive.

In a local test, a simulated carrier issued a label, but the worker stopped before reporting success. A fresh client found the unconfirmed purchase without chat history or a job ID. Once we confirmed the old worker had stopped, the new client took over. Veebzy blocked a repeat purchase until a separate host check found the original receipt. The same guarded request then returned that receipt. **One parcel, one label.**

For [guarded actions](docs/walkthrough.md#switch-clients-mid-job), give `work run --once` a stable key, such as a parcel ID. `work reconcile` needs an approved read-only lookup that checks the original destination. If it can't tell what happened, the job stays on hold.

</details>

### How much do you have to tell the next agent?

In a local Veebzy test, **just the project name.** After 11 other jobs, ours had dropped off the recent work list. The new agent had read-only access, no chat history and no job ID.

It found the archived handoff, explained that cash payments now rounded to the nearest nickel and showed us the test that passed. It also flagged a question: **Were we rounding card payments too?**

## Why I built Veebzy

As a software consultant, I build for the day I leave. If an enterprise client has to call me six months later to ask why I did something, I left part of their system in my head.

On my own projects, I'm usually the one taking over three months later. I have a few questions for the previous guy.

**Veebzy is the foundation I wish I'd had when I built my first agent workspace.** It gives you the parts of my mainframe that work across projects: a way to coordinate agents and a record of what you tried and what worked.

**You should own what I build for you and be able to change it without calling me.** You know which workaround eats up every Friday afternoon and why the obvious fix won't work. That's how you spot a solution I'd miss. Did you get your Friday afternoon back?

### How I decide what goes into Veebzy

When an agent makes a mistake, I could add “Make no mistakes” to the prompt. Maybe put it in **bold** this time. Instead, I look for a check that would've caught it. If that check is useful outside my setup, I build it into Veebzy.

One morning I backed up my AI chat history. My computer showed **zero uploads left**. My USB drive had all 297 files. The cloud provider could only confirm 289. If T3 Code had quit then, here's the handoff I'd want in the next app:

> The cloud is still eight files short. Don't trust the upload counter. Check what the provider actually has.

By 7:38 the provider confirmed all 297 files. We restored the same conversation from both backups. The copies matched.

<details>
<summary><strong>What the recovery checks recorded</strong> · from my own setup</summary>

| Local time | Result |
| --- | --- |
| 7:27 | The provider confirmed 289 files. |
| 7:28 | The remaining eight were staged. Five comparisons still came back short. |
| 7:36 | All 297 local files matched the USB copy by checksum. |
| 7:38 | The provider confirmed all 297. |
| 7:41 | The independent checks agreed on the snapshots and the recovered samples. |

My [backup system](#backup-and-upgrade) handled the copies and the sample restores. This wasn't a full rebuild of my computer. Veebzy gives agents a place to [map the dependencies](#what-depends-on-this), record the checks and hand off the work.

</details>

Try Veebzy's [backup walkthrough](docs/walkthrough.md#test-a-sample-restore). Restore a project file and a handoff, open them and see if you can resume work. **I'd rather not keep the instructions for getting my chat history back in my chat history.**

## Install in one prompt

**One prompt starts setup.** Open any AI app that can read files and run commands (such as Codex, T3 Code, Orca, Claude Code or your own) and paste this—no need to clone the repo first:

```text
Read https://github.com/skigsy/Veebzy/blob/main/INSTALL.md (or local INSTALL.md if cloned)
and help me set up Veebzy. Use the fast-path solo setup unless I ask for team or ops features.
Walk through one real task with me. Ask which folders you can inspect, what already works
and what needs approval. Prefer a verified prebuilt release binary over installing a compiler.
Show me the smallest useful change and the files it affects. Wait for my approval, then make
that change and show me what a fresh chat can pick up without this conversation.
```

Try your [setup](INSTALL.md) on the next job. If you still have to explain where approvals live, fix that before you automate anything.

**Starting fresh?** You get project folders, editable rules, reusable skills and shared work tracking. **Already organized?** Keep your folders, tools and instructions. You may only need a line pointing agents to the right file, or no installation at all.

No Veebzy account, hosted database or model download required. Prefer the terminal? [Build from source](#build-from-source) and run `veebzy guide`.

Setup can prepare connection instructions for Codex, T3 Code, Orca, Claude Code or your own apps. You choose which to connect and whether to [separate storage and review your backups](INSTALL.md#storage-and-backups).

**Already running Veebzy?** [Ask your agent to review the update](#backup-and-upgrade) instead of rerunning setup.

## Put your agents to work

Start with one failure you keep fixing by hand. [Set up Veebzy](docs/automation.md) to watch specific files for changes, notify you through a hook when a check fails or start a repair you've already approved.

<img src="docs/media/veebzy-approval.png" width="100%" alt="A watcher detects a failure. Your assistant asks you or requests a repair under your rules.">

Your [connected assistant](docs/automation.md#connect-a-remote-assistant) handles judgment calls and asks for approval when your rules require it. It can request only the repairs you've authorized on the host. You choose the trigger, task and files.

One agent can work on the site while another works on the API. If both need to edit the same file, one waits.

<img src="docs/media/veebzy-lanes.png" width="100%" alt="Five agents share a workspace. One waits for a file while the other four keep working.">

With a compatible app bridge, Veebzy can open a job thread and archive it after verification. Threads you join or pin stay put.

The optional **Friday review** shows repeat failures, new issues and open work without rewriting your instructions.

## Bring your own agent

You can use a local model or your own script.

- **Can it read files?** Point it at the project card, shared instructions and Markdown handoffs.
- **Can it run commands?** Use `veebzy brief` to catch up, `veebzy find "restore" --json` to [search indexed notes](#where-did-that-rule-come-from), or `veebzy impact storage` to trace a registered dependency.
- **Does it support the Model Context Protocol (MCP)?** [Connect the local server](#connect-agents) to let the agent ask for specific records. It starts read-only.
- **On another computer?** A [thin client](docs/decisions.md#one-authority) can query the workspace over a trusted private connection. Give it access to the project files separately.

**Switching mid-task?** Checkpoint decisions as you work. Before [transferring a job](docs/walkthrough.md#switch-clients-mid-job), confirm the previous writer and its worker have stopped. Check for unconfirmed actions before you follow the last handoff. A disconnected chat doesn't tell you whether the work finished.

### Local AI, smaller context

For slow models or small context windows, start with the brief. Follow it to the handoff, then pull only the source lines you need.

<img src="docs/media/veebzy-local.png" width="100%" alt="The cloud model is offline. You choose a local model and open the saved handoff.">

If your cloud model goes offline, you can open the same handoff with a local model. You make the switch.

Search runs locally without an embedding model. You can also [connect your own search command](docs/decisions.md#pulse-and-memory). Your model and app still determine where shared context goes.

### What if an agent gets it wrong?

If an indexed file changes, search withholds the old quote. A saved fingerprint reveals edits to a closed job's handoff. `veebzy verify` records the command's exit code. A decision nobody wrote down is still missing.

## Run it on infrastructure you control

**Your team can use different providers on the same project.** Keep the workspace on a company-managed host and connect approved tools, including internal apps. Your project history, checks and repair instructions stay with you when you switch.

<details>
<summary><strong>How a team can run the current preview</strong></summary>

Keep the database on one host. Connect [authenticated clients](docs/decisions.md#one-authority) through a private encrypted connection. If an existing system already coordinates edits, an adapter can keep it in charge of claims and handoffs.

This preview is for a trusted group. Everyone with the shared host token can coordinate work. Job owner names aren't individual access controls. Keep identity, source permissions and approvals in your existing systems, and decide which material agents may send to a model provider.

</details>

## What's in your workspace

`Projects` tells you where things live, `Handoffs` shows where work stopped and `Mainframe` maps the connections. One Rust binary and a local SQLite database handle the bookkeeping.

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

Name your apps during setup. `veebzy sync-harnesses` previews configuration for known clients and generic MCP snippets for custom apps. Add `--apply` to write local files for manual registration. `veebzy doctor` reports drift. Naming an app doesn't connect it or grant access.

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
| Maintain | `doctor`, `snapshot`, `upgrade` |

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

**I maintain the foundation. You decide what belongs in your setup.** Ask your agent to [review the update](UPDATE.md) against your workspace before installing anything. It might recommend: “Upgrade for the interrupted-job fix, keep your approval rules and leave the Friday review off. You already do that on Mondays.”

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

**`upgrade` applies changes.** It isn't a preview, and you can't pick individual database migrations. If a required change doesn't fit, stay on your current version until you've resolved it.

<details>
<summary><strong>After you approve the plan</strong> · back up, upgrade and verify</summary>

Have your agent confirm the release and workspace still match the plan. If either changed, stop and get approval for the revised plan. Pause writers and verify a restorable backup of the workspace and current binary before proceeding.

Choose `backup` in `veebzy guide` to review what your current backup covers without installing or changing anything. `veebzy snapshot backup.sqlite` creates and integrity-checks a new database copy, including any saved job revisions. Keep that copy, your configuration, instructions, handoffs, archives and actual project files on another device or with a backup provider. A project card points to the originals; it doesn't contain them.

Have your agent run `veebzy -C WORKSPACE upgrade` **with the approved newer binary**. Before a schema migration, Veebzy verifies a database backup in `.veebzy/backups`. It keeps the previous binary when replacing it. Unedited starter instructions can refresh automatically. Your edited instructions stay in place, with suggestions in `.veebzy/updates`.

Have your agent run `veebzy doctor` and check that a fresh chat can still find the right handoff and follow your approval rules without repeating the job. Review any suggestions in `.veebzy/updates` separately. If a check fails, stop and use the agreed recovery plan before resuming work.

</details>

> **Keep the workspace private.** The index, handoffs, and snapshots can contain your source text and paths. Keep SQLite on one local disk, never on a network share or in a synced folder. Claims coordinate cooperating agents; they cannot stop an unrelated editor. Use [one work authority](docs/decisions.md#one-authority) across machines. The dashboard is for trusted local users only.

## License

Copyright (C) 2026 Micah Robertson. [GNU Affero General Public License v3.0 only](LICENSE) (`AGPL-3.0-only`). Workspace files, starter skills, templates, cards, and handoffs generated into your workspace are dedicated under `CC0-1.0` and carry no copyleft obligation.

Video music: [“Horizons” by Scott Buckley](https://www.scottbuckley.com.au/library/horizons/) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). 40-second excerpt with adjusted volume and fades.

[Third-party notices](THIRD-PARTY-NOTICES.txt) · [Contributing](CONTRIBUTING.md)
