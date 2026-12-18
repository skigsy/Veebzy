# Two agents, one release

**What breaks without this:** Two agents editing `Projects/site` at the same time is how you lose half a day to silent overwrites. Here is atomic claiming, blocker queuing, inbox coordination, and verified transfer in one clean pass.

In a new workspace use the local binary in START_HERE.md wherever this page says `veebzy`. Agent A owns the site. Agent B can work on documentation immediately, but its release depends on the site.

```sh
veebzy work claim site-a thread-a Projects/site --brief "Update the site"
veebzy work check site-a thread-a Projects/site/index.html
veebzy work claim docs-b thread-b Projects/docs --brief "Review docs"
veebzy work claim ship-b thread-b Projects/site/index.html --after site-a --brief "Review final build"
veebzy work status
```

A waiting request has no ownership. Check the returned state and always run `work check` on the exact target before writing. A successful claim command can mean the request was recorded as waiting. Use one consistent relative name per resource across agents. Do not use symlink aliases. Read the other thread's brief with `work show ID`.

Agent B asks for what it needs. Agent A reads its inbox at the next checkpoint and answers.

```sh
veebzy work request ship-b thread-b "Need the final index.html to review the build"
veebzy work inbox thread-a
veebzy work reply site-a thread-a ship-b "Build lands after the title fix"
veebzy work inbox thread-b
```

Each claim created a handoff in Handoffs, such as Handoffs/site-a.md. Agent A writes what finished and changed at the top, the checks under `## Verification` and the next step under `## Next`, then checkpoints to record it. When the original writer has stopped, transfer the task. Check the files and actually run verification before recording evidence. These receipts are examples.

```sh
veebzy work checkpoint site-a thread-a "Draft ready. Check the title and run the build."
veebzy work transfer site-a thread-a thread-c "Writer stopped. Continue from draft."
veebzy work show site-a
veebzy work check site-a thread-c Projects/site/index.html
# Update Handoffs/site-a.md with the result, then close.
veebzy work done site-a thread-c "Build passed, receipt 12"
veebzy work start ship-b thread-b
veebzy work check ship-b thread-b Projects/site/index.html
veebzy work done ship-b thread-b "Reviewed receipt 12"
veebzy work done docs-b thread-b "Links checked"
```

`work show` reports whether the handoff changed since its last checkpoint, what finished, the next step and the claimed files that changed. `work done` refuses until the handoff says what finished, so Agent B writes Handoffs/ship-b.md and Handoffs/docs-b.md before closing them. For hard proof, add `"require_verify": true` inside `"work"` in `.veebzy/config.json` while keeping `"backend": "local"`. Then `work done` also refuses until every registered or adopted system whose ID matches the claimed path prefix has a latest command-verify check (`veebzy verify` or a configured `check_cmd` run by `run-checks`) with state `ok`, recorded at or after the job acquired ownership and still inside that system's check window. Only verify-sourced rows count; manual `observe` and path `probe` health records never satisfy the gate or replace the latest verify. Failed, missing, older or stale checks on matched systems block closure and print the exact `veebzy verify NAME -- COMMAND` to run (quoted when the system name contains spaces; other shell-special registered IDs are reported without a copy-paste hint). An unmatched claim lists its paths and tells you to adopt or register a project, pass `--verify NAME` to `work done`, or remove the workspace switch. `work cancel`, `work release` and external `command` work adapters are unchanged. To name proof for a claim that matches no system, pass `--verify NAME` to `work done` with a registered or adopted system whose current passing command check supplies proof. The named system is added to any systems matched from the claimed paths, never replacing them, so the flag cannot skip a matched check. Passing `--verify NAME` also runs the same gate as a one-job opt-in when `work.require_verify` is off. Checkpoint before 30 minutes to renew. An expired owner retains exclusivity. Confirm the writer before renewing. Use `work release ID OWNER PATH EVIDENCE --keep PATH/CHILD` to free siblings. Cancellation leaves dependents blocked. Review them and issue replacement jobs if appropriate.

## Switch clients mid-job

**What breaks without this:** Your model or app dies right after firing a payment or carrier label, and a fresh chat retries until you get billed twice. Here is how a new client takes over with zero chat history, blocks a duplicate action, and reconciles the real receipt.

Use one host and its local work ledger. Give a second approved client access
to the same records and the project files it needs. Before an outage, put
decisions, input references, checks and the next safe step in the handoff.
Checkpoint it. A new model doesn't inherit the first one's conversation.

<img src="media/veebzy-clients.png" width="100%" alt="Two independent examples: switch providers from Anthropic to OpenAI, or switch apps from T3 Code to Orca. Both use the same workspace.">

For a purchase, use a stable business key such as the parcel ID, not a new
event or thread ID. The example commands `carrier buy` and `carrier lookup`
stand for **your own approved adapters**, not programs shipped with Veebzy.
Only run an action you already have permission to perform.

```sh
veebzy work claim ship first Projects/ship --brief "Label the second box"
# Write the first result and intended action in Handoffs/ship.md.
veebzy work checkpoint ship first "First label verified"
veebzy work run ship first --once O7-box2 -- carrier buy
```

If the reply disappears, start with `brief` in the new client. Use the job
ID it reports, not a guessed ID. Read `work show ship` and `handoff-read ship`.
An unconfirmed action takes precedence over the old Next line. Check that
the old writer **and its worker** stopped. Inspect the app or host, not just
the chat. If still running or uncertain, leave the claim alone.

```sh
veebzy work transfer ship first second "Confirmed worker exited" --writer-stopped
# On the host, use a separate read-only lookup, never the purchase command.
veebzy work reconcile ship second O7-box2 -- carrier lookup
veebzy work show ship
veebzy work check ship second Projects/ship
```

An MCP client with `--allow-work-writes` can call `work_transfer` with
`{"id":"ship","owner":"first","next":"second","note":"Confirmed worker exited","writer_stopped":true}`.
This is an attestation, not a stop command. It's also how to take over an
expired local hold without impersonating the old writer at a checkpoint.
The previous owner can no longer pass `work check`. A pending action blocks
checks, further runs, release, completion and cancellation even after transfer.
Record the confirmed result and new next step in the handoff before closing.

### Destination adapter contract

`work run --once KEY` and `work reconcile ID OWNER KEY` run only on the host.
Veebzy passes `VEEBZY_OPERATION_KEY` and `VEEBZY_OPERATION_MODE` (`apply` or
`lookup`) to the program. It has 60 seconds to exit zero and print one JSON
object. Use non-secret keys (1–128 ASCII letters, digits, `.`, `_`, `-`,
starting with a letter or digit) and short, non-secret receipt references.

```json
{"key":"O7-box2","state":"applied","receipt":"label-718"}
```

- **Applied:** the adapter must verify the original destination, parcel and
  request. Reusing the key with the same job and command returns the saved
  receipt without running the purchase. Another job or command cannot reuse it.
- **Absent:** only a lookup can report `{"key":"O7-box2","state":"absent","receipt":"rejection-24"}`.
  Use this only for a definitive negative: the original request cannot still
  settle. This permits, but never launches, a retry with the original key and
  command. Use the same destination idempotency key on every attempt.
- **Unknown:** return a nonzero exit if the result is ambiguous, including a
  delayed listing or an outstanding request. A failed, malformed or mismatched
  reply leaves the job on hold. Escalate to the destination owner rather than
  inventing a receipt, changing keys or retrying outside Veebzy.

Plain `work run` has no destination contract. After a failed or interrupted
run, Veebzy blocks the identical command on that job. Only use `--retry-safe`
after checking that repeating it is safe. If it already took effect, record
the evidence instead. Different arguments, commands outside Veebzy and
unrecorded actions can't be deduplicated this way.

## Save and recover job evidence

**What breaks without this:** The original files get overwritten or deleted three weeks later, leaving you with a handoff and zero proof of what actually shipped. Here is SHA-256-verified recovery straight from the local ledger.

For an active job on the local ledger, capture the current handoff before
closing. Repeat `--input` for each file to preserve, or omit it to save just
the handoff. Each call creates a separate revision with its own selection.
For example, after editing the site and its handoff and before `work done`:

```sh
veebzy work snapshot site-a thread-c --input Projects/site/index.html
veebzy work snapshots site-a
veebzy work recover site-a 1 Restored
```

`work snapshots` lists each revision's recovery paths and byte sizes from
the ledger without reading the originals or writing files. Identical files
share storage, so adding up these sizes can overstate database growth.
Listing and recovery both work after closure or deletion of the originals.
Recovery checks every SHA-256 before creating `Restored`, then writes
`handoff.md` and `inputs/Projects/site/index.html` beneath it.
Choose a new folder under an existing directory. Nothing is replaced.

Paths are workspace-relative. Choose regular, non-hidden files, not links
or directories. The handoff and inputs together can be up to 16 MiB per
revision. Only save files you can keep in the private database and its
backups. These commands are unavailable through remote clients, MCP and
external work adapters.

## Adopt an existing project

**What breaks without this:** Setting up a new tool usually means moving repos, rewriting folders, or trusting an agent's verbal "tests passed." Here is zero-migration adoption beside an existing repo with a real recorded `verify` receipt.

```sh
veebzy adopt ../site editor
veebzy adopt ../site editor --apply --recovery "Redeploy the last tagged build"
veebzy verify site -- cargo test --locked
veebzy brief
```

The preview lists the project's markers, the files to read first and suggested checks, and writes nothing. Applying indexes the project's Markdown and text files, registers `site` on the system map watching its folder, writes Projects/site.md and lists the folder in .veebzy/config.json. Nothing inside the project changes. Rerunning keeps the card, owner and restore plan. `verify` runs in the project's folder and records `exit 0` or the failing exit code as the latest observation, so a new chat's `brief` shows the project, its card and a checked result. Use `--name` when the folder name is taken or unclear. Claim work on it as `site` or a path under it.

Open `Mainframe/map.md` for source roots and a snapshot of ownership, health and dependencies. Use `report` to check freshness. Open and waiting jobs stay in `Handoffs/`. `work done` and `work cancel` archive them in `Handoffs/done/`. `work show` and `handoff-read` follow the move. An [approved update](../UPDATE.md) can archive older closed jobs.

## Find a decision and check its dependencies

```sh
veebzy index .
veebzy find "local"
veebzy find "local" --json
veebzy enable recovery
veebzy register storage operator "Restore the verified copy" --watch Recovery --minutes 60
veebzy register site editor "Rebuild after storage returns" --needs storage
veebzy probe
veebzy report
veebzy impact storage
veebzy history storage
veebzy snapshot Recovery/example.sqlite
```

The probe checks path existence only. Use `observe site ok "receipt reference"` after a real service check. Re-registering a system replaces its dependencies, interval and watch setting. File arguments resolve from the process working directory. `-C` selects a database. Search covers UTF-8 .md, .markdown and .txt files up to 4 MiB each. Indexing a folder sweeps it: new and changed files are indexed, unchanged ones are skipped, and documents whose files were deleted leave search. The sweep passes over hidden entries, node_modules, links and build caches marked with CACHEDIR.TAG, and lists files it could not read. Rerun it after edits. `find --json` prints structured citation evidence: the absolute path, the file's SHA-256 as source_hash and revision, the line, and start and end character offsets into the text after any byte order mark. A source that changed since indexing returns match_status stale with no quote. Use `forget PATH` to remove a file or folder from search. Existing snapshots retain their copies.

A database snapshot includes saved job revisions but does not automatically copy the binary, configuration, instructions or project files. Store those separately. Test recovery in an isolated copy before trusting the backup.

## Test a sample restore

**What breaks without this:** An untested backup is just a rumor until your disk dies. Here is the exact four-file SHA-256-verified restore drill on an isolated folder.

Use a completed job on the **local** ledger. For an external work adapter,
use its recovery procedure instead. The example assumes `Studio` was set
up with `--storage staging`. Run from `Studio` with a trusted binary:

```sh
veebzy work show menu
veebzy snapshot "../Studio Storage/Backup Staging/menu.sqlite"
```

1. Choose a job with `handoff current`. Note its ID, handoff path and next action. Give each snapshot a new filename. Without staging, use a new file in another approved local folder.
2. Record the backup date and SHA-256 of the snapshot, `.veebzy/config.json`, the handoff and one real project file. Use `Get-FileHash -Algorithm SHA256` on Windows or `shasum -a 256` on macOS. Preserve the record separately. Let your backup tool copy those files to another device or provider. Protect instructions, skills, archives and external projects too. Exclude rebuildable caches, the live database and its sidecars.
3. Restore the four files **from that copy** into an empty, isolated local folder. Use `.veebzy/state.sqlite` for the snapshot. Keep the config, project file and handoff at their original relative paths. Never restore over live data. Compare all four hashes **before** opening SQLite. Stop if anything is missing or different.
4. Check the restored config uses local work. From the restored folder, run `veebzy work show menu` with a trusted matching binary. Require `handoff current` and the recorded next action. Open the restored project file. Record the restore date, files tested, matches and gaps. A passing sample says nothing about files you didn't restore.
