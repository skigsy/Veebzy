# Mapping a Codebase for Veebzy

Use the `codebase-map` layout when you want people and future agents to understand a repository or multi-service system before making edits—and answer *"what breaks if I change X?"* in seconds.

## Setup

```sh
veebzy blueprint scaffold codebase-map Projects/<name>-map --name "<System> Map" --apply
```

## Two-step mapping pass

### 1. Inventory parts (`Steps/01-inventory/`)
- Walk the target repository's real entry points, modules, services, queues, and databases.
- Create one note per major component under `Parts/<slug>.md` using `Templates/codebase-part.md`.
- List real file paths, clear ownership, and direct dependencies (`Depends on:` / `Used by:`) using relative links to sibling `Parts/` notes.
- Gate (`Steps/01-inventory/REVIEW.md`): verify every listed file path actually exists in the target repository.

### 2. Trace key flows (`Steps/02-map-flows/`)
- Create one note per critical end-to-end journey under `Flows/<slug>.md` using `Templates/codebase-flow.md` (for example: sign-in, checkout, nightly backup, deploy).
- Link every component in `Parts/` touched along the path, in execution order, plus known failure modes and recovery checks.
- Export the verified link graph as Veebzy JSON:
  ```sh
  veebzy blueprint links Projects/<name>-map --graph Projects/<name>-map/Steps/02-map-flows/Output/graph.json
  ```

## Connecting to Veebzy's live Mainframe

A folder map is great for reading; Veebzy's Mainframe turns it into live impact analysis and health tracking:

1. **Preview importing the graph into Veebzy:**
   ```sh
   veebzy import Projects/<name>-map/Steps/02-map-flows/Output/graph.json
   ```
   Review the proposed components and connections, then re-run with `--apply` if you want them tracked in `Mainframe/map.md`.
2. **Or register key services explicitly** with recovery instructions and verification checks:
   ```sh
   veebzy register <id> <owner> "<recovery step>" --needs <provider>
   veebzy impact <id>
   ```
3. **Explore visually** with `veebzy ui` (local loopback dashboard—no separate HTML generator required).

## Keeping the map honest

- Whenever a major module is added, split, or retired, update its note in `Parts/` (or move retired notes to `Archive/`).
- Run `veebzy blueprint check Projects/<name>-map` and `veebzy blueprint index Projects/<name>-map --write` so broken links and stale entries are caught immediately.
