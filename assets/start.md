# {name}

{profile}

Veebzy is a maintained foundation. Its maintainer runs a custom version too. One prompt starts setup; fitting your tools, workflows and approval rules takes work. Start with one real handoff. Check that the next agent knows who can approve it and what it may do next.

Use `./{bin} doctor` here. For convenience the examples below use `veebzy` for this executable. Run it from this root. Use `-C` with the workspace path from elsewhere.

New projects go in {folder}. Open {map_link} for source roots, dependencies and the latest recorded checks. Veebzy generates this file. Keep it private along with the database, search index and paths. Keep this folder on one local disk.

Different tools look in different places: Claude Code reads `CLAUDE.md`, Gemini CLI reads `GEMINI.md`, Cursor reads `.cursor/rules/veebzy.mdc` and GitHub Copilot reads `.github/copilot-instructions.md`. All four point to the same `AGENTS.md` and `soul.md`. Edit the shared instructions there.

- Run `veebzy brief` at the start of a new chat to see projects, active owners, recent handoffs, checkpoints and system health. The local ledger shows all open handoffs and five recent closed ones. For older jobs, look in `Handoffs/done/` (local MCP: `blueprint_audit` on that folder). Use the filename without `.md` as the ID for `work show ID` or `work_show`.
- `Source only` means a folder is listed for indexing by `veebzy run-checks` but has no project card. To preview a project, run `veebzy adopt PATH OWNER` with its folder and owner. Only repeat with `--apply` after approval. That indexes its notes, registers its folder, writes a card in {folder} and lists the folder in `Mainframe/map.md`. Run a suggested check with `veebzy verify NAME -- COMMAND`. Its exit code becomes the evidence in `report` and `brief`.
- Run `veebzy work status` to see who owns each change. Run `veebzy work --help` for the claim, check, checkpoint, messaging and completion commands.
- Use `veebzy index PATH` on an approved Markdown or text file or folder. Rerun it on the folder to pick up edits and deletions. `veebzy find "phrase"` locates lines, and `--json` returns citations with the file's SHA-256 and character offsets.
- Run `veebzy report` for current health and `veebzy catalog` for optional guides in Mainframe. `veebzy enable recovery` and `veebzy enable routines` create Recovery for restore notes and Routines for schedules if needed.

Guides require an operator. No account connections, timers or external messages were enabled.

## Optional automation

`veebzy sync-harnesses` previews snippets for the chosen apps. Register them separately. `veebzy automation plan` shows the local policy and approval command if configured. Review each executable, event, scope and task before authorizing it. `veebzy automation disable` stops future passes from acting; it doesn't stop running workers.

`veebzy run-checks` polls enrolled files and can execute approved hooks and agent jobs. Inspect `veebzy automation events` and `veebzy automation threads` for receipts. For an uncertain launch, find the original request in the app and reconcile its exact thread and run instead of launching again.

`veebzy review` previews repeated incidents and evidence gaps. With Friday reviews enabled, the first eligible check pass saves a report. Read `veebzy review --last` and confirm the cause before changing any rule. `veebzy schedule` only previews a timer.

## Storage and backups

{storage}

Choose `backup` in `veebzy guide` to review coverage without changing it. `veebzy snapshot FILE` saves a consistent database copy to a new local file. Back it up alongside `.veebzy/config.json`, instructions, skills, handoffs, archived work and the actual project folders, including external ones. Do not sync a live database. A folder on the same disk is not an independent backup.

For a local ledger, pick a finished job with a current handoff. At backup time, record the date, job ID, next action and SHA-256 of the snapshot, config, a project file and the handoff. Restore those four files from the independent copy into an empty local folder at their original relative paths, using the snapshot as `.veebzy/state.sqlite`. Check the hashes before opening the database. Confirm the config uses local work, then run a trusted `veebzy work show ID` there. Require `handoff current` and the expected next action. Stop on a mismatch. Record the restore date, what passed and what remains untested. For external work, use that system's recovery procedure.

## Before a shared change

Keep the project's existing approval process. If another tool owns claims or handoffs, use it directly until an approved adapter connects it. Do not run a second ledger.

For Veebzy-managed work, use the same path spelling in every thread. Use a unique job ID and your actual thread ID. Replace the example values below. A waiting request never authorizes a write.

```sh
veebzy work claim edit-1 thread-a "{folder}/site" --brief "Review the homepage"
veebzy work check edit-1 thread-a "{folder}/site/index.html"
```

If waiting, read `work show ID` and ask the blocking owner for what you need with `work request ID OWNER "message"`. Owners answer with `work reply`. Read `work inbox OWNER` at each checkpoint. After blockers clear, run `work start ID OWNER`, check the exact target and reread it. Leave context on another job with `work note ID YOU "text"`.

## Handoffs

Open jobs stay at the top of `Handoffs/`. `work done` and `work cancel` move their files to `Handoffs/done/`. `work show ID` finds either location.

Each claim creates Handoffs/ID.md. Keep it short: what finished and changed first, then `## Verification` with receipts and `## Next` with the next action or a line starting `Blocked:`. Renew with `work checkpoint ID OWNER "short note"` before 30 minutes. It records the handoff's SHA-256, so `work show` and `brief` can tell the next reader whether the file changed since. Only transfer after confirming the previous writer stopped. Finish with `work done ID OWNER "verification evidence"` once the handoff says what finished. For services use `register --help` and record observations with `observe`.

## Switching clients mid-job

Run `veebzy brief` and `veebzy work show ID` on the same workspace. Compare the handoff with the latest receipts. A disconnected chat is not proof the writer stopped. Verify the writer and any workers stopped before `work transfer ID OLD NEW "stop evidence" --writer-stopped`. Check the exact path again before writing.

For approved external actions use `work run ID OWNER --once KEY -- ADAPTER` with a stable business key and a trusted receipt adapter. If unconfirmed, ignore the old Next step. On the host use `work reconcile ID OWNER KEY -- LOOKUP` with a separate read-only destination lookup. Only retry after definitive absence, with the original key and command. For unkeyed failures, `--retry-safe` requires independent verification that repetition is safe. Never guess from the exit code.

## Agents without a shell

`veebzy mcp` serves brief, status, show, check, inbox, find, cite, report, impact, history, handoff_read, automation_events, agent_threads and weekly_review over stdio. Local workspaces also offer `blueprint_check`, `blueprint_links` and `blueprint_audit` for project folders. Register the absolute path of {bin} as the command with arguments `-C`, this folder's absolute path and `mcp`. `--allow-work-writes` adds claim, start, transfer, checkpoint, release, request, reply, done and cancel. `work_transfer` requires `id`, `owner`, `next`, `note` and `writer_stopped: true`. Separately, `--allow-dispatch` adds `agent_routes` and `agent_dispatch` for host-approved jobs. Keep both off unless approved. Use `veebzy ui` for the read-only local dashboard.

## Newer versions

Ask your agent to follow [.veebzy/UPDATE.md](.veebzy/UPDATE.md) for a release review, update or rollback. `veebzy release` identifies this build. Compare a trusted candidate with `update-plan` first. `upgrade` writes changes and requires your approval of the exact plan. Keeping this version is a valid choice.
