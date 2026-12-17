# {name}

{profile}

Use `./{bin} doctor` here. For convenience the examples below use `veebzy` for this executable. Run it from this root. Use `-C` with the workspace path from elsewhere.

New projects go in {folder}. Existing roots are listed in .veebzy/config.json. Open only the requested files. The database, search index and paths are local private data. Keep this folder on one local disk.

- Run `veebzy brief` at the start of a new chat to see active owners, each job's handoff, recent checkpoints and system health.
- Run `veebzy work status` to see who owns each change. Run `veebzy work --help` for the claim, check, checkpoint, messaging and completion commands.
- Use `veebzy index FILE` on an approved Markdown or text file and `veebzy find "phrase"` to locate its lines.
- Run `veebzy report` for the service map and `veebzy catalog` for optional guides. Selected guides are in Mainframe. Keep recovery notes in Recovery and schedules in Routines.

Guides require an operator. No account connections, timers or external messages were enabled.

## Before a shared change

Use the same path spelling in every thread. Use a unique job ID and your actual thread ID. Replace the example values below. A waiting request never authorizes a write.

```sh
veebzy work claim edit-1 thread-a "{folder}/site" --brief "Review the homepage"
veebzy work check edit-1 thread-a "{folder}/site/index.html"
```

If waiting, read `work show ID` and ask the blocking owner for what you need with `work request ID OWNER "message"`. Owners answer with `work reply`. Read `work inbox OWNER` at each checkpoint. After blockers clear, run `work start ID OWNER`, check the exact target and reread it. Leave context on another job with `work note ID YOU "text"`.

## Handoffs

Each claim creates Handoffs/ID.md. Keep it short: what finished and changed first, then `## Verification` with receipts and `## Next` with the next action or a line starting `Blocked:`. Renew with `work checkpoint ID OWNER "short note"` before 30 minutes. It records the handoff's SHA-256, so `work show` and `brief` can tell the next reader whether the file changed since. Only transfer after confirming the previous writer stopped. Finish with `work done ID OWNER "verification evidence"` once the handoff says what finished. For services use `register --help` and record observations with `observe`.

## Agents without a shell

`veebzy mcp` serves brief, status, show, check, inbox and find to an MCP client over stdio, read-only. Register the absolute path of {bin} as the command with the arguments `-C`, this folder's absolute path and `mcp`. Claims, checkpoints and messages still go through the CLI.

## Newer versions

Run the newer binary's `upgrade` with `-C` and this folder. It writes a verified backup to .veebzy/backups, migrates the database and replaces {bin}, keeping the previous copy as veebzy-previous. To roll back, stop every agent, restore that backup as .veebzy/state.sqlite and put the previous binary back.
