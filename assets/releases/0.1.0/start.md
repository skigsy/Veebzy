# {name}

{profile}

Use `./{bin} doctor` here. For convenience the examples below use `veebzy` for this executable. Run it from this root. Use `-C` with the workspace path from elsewhere.

New projects go in {folder}. Existing roots are listed in .veebzy/config.json. Open only the requested files. The database, search index and paths are local private data. Keep this folder on one local disk.

- Run `veebzy brief` at the start of a new chat to see active owners, recent handoffs and system health.
- Run `veebzy work status` to see who owns each change. Run `veebzy work --help` for the claim, check, checkpoint and completion commands.
- Use `veebzy index FILE` on an approved Markdown or text file and `veebzy find "phrase"` to locate its lines.
- Run `veebzy report` for the service map and `veebzy catalog` for optional guides. Selected guides are in Mainframe. Keep recovery notes in Recovery and schedules in Routines.

Guides require an operator. No account connections, timers or external messages were enabled.

## Before a shared change

Use the same path spelling in every thread. Use a unique job ID and your actual thread ID. Replace the example values below. A waiting request never authorizes a write.

```sh
veebzy work claim edit-1 thread-a "{folder}/site" --brief "Review the homepage"
veebzy work check edit-1 thread-a "{folder}/site/index.html"
```

If waiting, read `work status` and `work show ID`. After blockers clear, run `work start ID OWNER`, check the exact target and reread it. Renew with `work checkpoint ID OWNER "what changed and what remains"` before 30 minutes. Only transfer after confirming the previous writer stopped. Finish with `work done ID OWNER "verification evidence"`. For services use `register --help` and record observations with `observe`.
