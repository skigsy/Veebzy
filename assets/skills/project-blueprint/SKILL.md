---
name: project-blueprint
description: Help a fresh agent navigate an existing project, resolve unclear handoffs, or check references before moving files. Also use when designing a repeatable workflow, records folder, research base, team map or codebase map.
license: CC0-1.0
---

# Project Blueprint

Start with the question a fresh agent needs to answer. Skip one-off tasks. Keep the project's own instructions, ownership, approvals and handoffs in charge. A project does not need a Veebzy workspace to use this method.

## Navigate an existing project in place

Within the approved scope, follow the instructions agents actually read to the current decision, authoritative inputs, deliverable and next action. Cite the recorded approval rather than inferring it from a filename or timestamp. Ask the owner about conflicting evidence.

- **Already clear:** show the route and stop. Keep existing names and source layouts.
- **A decision is hard to find:** propose one sentence linking to the existing record. With approval, update just that passage. Keep the decision itself in one place.
- **References may be stale:** with permission to scan the folder recursively, run `veebzy blueprint links DIR` for links and input paths, or `veebzy blueprint check DIR` for entry files and contracts too. Neither writes files or needs a workspace. Inspect named files by hand if the scope is narrower.
- **Coordination is missing:** propose a workspace only if shared history, search or ownership would solve the problem. Preview referencing one project in place. Keep existing coordination tools authoritative; never start a competing ledger.

After a change, retrace the route from a fresh reader's perspective. Can they name the current result, why it's current, and what to do next? A successful link check cannot answer that for them. Maintain affected links when files move and update the existing status or handoff at closeout.

Only design a layout for new work that needs one. Only reorganize an existing folder when the owner wants a move.

## Conventions for new Blueprint layouts

Use these conventions inside the project, not as requirements for an existing workspace. Record necessary exceptions in `BLUEPRINT.md`.

1. **One folder, one purpose.** Every folder holds either one stage of work or one kind of file, with a short `README.md` or `STEP.md` explaining its job.
2. **Short front door.** Keep the project's `README.md` under ~60 lines. It answers *what this is*, *where things live*, and *where to start*—never bulk notes.
3. **Numbered steps for ordered work.** Put sequential work in `Steps/01-name/`, `Steps/02-name/`, etc. Each step reads the previous step's `Output/`.
4. **Clear step contracts.** Every working step has a `STEP.md` with four headings: `## Inputs`, `## Job`, `## Output`, and `## Review`.
5. **Separate stable rules from run drafts.** Put reusable rules, style guides, schemas, and examples in `Reference/`. Put per-run drafts and deliverables in `Output/` or dedicated record folders.
6. **Check before moving on.** Every step names a reviewer (a person, a command, or a check) under `## Review`. Record non-human checks in `REVIEW.md` beside the step, starting with `Status: pass` or `Status: fail — <reason>`. Stop on fail.
7. **Keep each step light.** A step's `STEP.md` plus its named inputs should stay under ~8,000 tokens. Split broad steps instead of summarizing later.
8. **Plain text and relative links.** Use Markdown + optional YAML frontmatter (`status`, `owner`, `summary`, `updated`). Store each fact in one file and link to it with relative paths. Start every file with a clear `# Title`.
9. **Status lives on disk.** Link to the authoritative status or review record. If a generated index is useful, preview `veebzy blueprint index .` and add `--write` only with approval.
10. **Start new items from templates.** Copy starters from `Templates/` rather than improvising from a blank file.

## Designing a new folder

**1. Pull the real workflow out of how the owner already works.** Ask only what you still need:
- What repeats here? (a weekly brief, a client dossier, a transcript library, a release check?)
- Walk through one run from raw input to final handoff. Where do you pause to check quality?
- What stays fixed across runs (voice, templates, rules) vs. what changes every run?
- Who else opens this folder, and what do they need to find in 10 seconds?

Natural pauses become `Steps/`. Repeated quality checks become `## Review` gates. Fixed guidelines go into `Reference/`.

**2. Pick the simplest layout.** Read [guides/layouts.md](guides/layouts.md) and pick one (or combine two):

| Layout | CLI key | Best for |
|---|---|---|
| **Workflow** | `workflow` | Repeatable multi-step work producing a deliverable each run |
| **Records** | `records` | Ongoing dossiers for clients, people, assets, or incidents |
| **Research Base** | `research-base` | Transcripts, interviews, and notes distilled into quote-verified claims |
| **Team Map** | `team-map` | Who owns what, what each team uses, and what it delivers |
| **Codebase Map** | `codebase-map` | Components, flows, and blast radius—wired into `veebzy register` and `veebzy impact` |

Skip scaffolding if a single note or saved prompt already solves the problem.

**3. Scaffold and trim.** Use the agreed destination (here `Projects/<name>`). Preview first, then apply only after approval:
```sh
veebzy blueprint scaffold <layout> Projects/<name> --name "<Title>"
veebzy blueprint scaffold <layout> Projects/<name> --name "<Title>" --apply
```
Remove any unused folders. Three real steps beat seven speculative ones.

**4. Fill in `README.md`, `BLUEPRINT.md`, and each `STEP.md`.** In every `STEP.md`, list exact relative backticked paths under `## Inputs`, separated into **Working** (this run) and **Reference** (stable across runs). If a step runs a script or CLI command, put the exact command in `## Job`.

**5. Run the fresh-eyes check** (below).

## Reorganizing an existing folder

Never move or delete files in the discovery pass.

**1. Audit first.** Run:
```sh
veebzy blueprint audit <folder>
```
Review every file's inferred role (`routing`, `step-contract`, `reference`, `working`, `archive`, `asset`), incoming internal links, and any case-insensitive path collisions.

**2. Confirm the real shape.** Identify the repeating unit and where files enter and leave. Preserve what already works instead of inventing extra layers.

**3. Check external consumers.** Internal link scans cannot see cron jobs, scripts, other repos, or agent configs pointing into this folder. Ask the owner what outside tools reference these paths before proposing moves. Hold any path with an unverified external caller, or update every caller together.

**4. Propose the move map and get approval.** Present a clear table: old path, new path, role, and known referrers. Put superseded or stale files into `Archive/`—never delete them during reorganization. Flag any Windows/macOS case collisions (`README.md` vs `readme.md`) explicitly before moving.

**5. Migrate safely.** Confirm a backup or clean Git state exists. Copy files to their new paths, verify file count and contents match, update relative links, then remove the old copies. Keep reusable blank templates in `Templates/` separate from active project files.

**6. Verify the move.** Check affected links and external callers, then follow the new route as a fresh reader. Reindex only if this folder was already indexed and the scan is authorized.

## Fresh-eyes check for a Blueprint layout

Verify that a brand-new person or fresh agent session can operate the folder with zero prior memory:

```sh
veebzy blueprint check <folder>
```

Confirm:
- `README.md` orients you in under ~60 lines and links straight to `BLUEPRINT.md` and the first working folder.
- Every `Steps/*` folder has a valid `STEP.md` with exact inputs, job, output, and review criteria, under ~8,000 estimated tokens.
- Every relative link and step input resolves (`veebzy blueprint links <folder>`).
- For a Research Base, every cited quote matches its source verbatim and zero avoid-list terms appear (`veebzy blueprint quotes <folder>`).
- No fact is duplicated across two files; links replace copies.
- If a check fails, simplify or split the folder structure—do not bury the problem under extra prose.

## Working with Veebzy

- If Veebzy manages work here, claim shared paths with `veebzy work claim` before editing and keep run summaries in `Handoffs/<id>.md`. Otherwise follow the existing authority.
- Export to a new file with `veebzy blueprint links <folder> --graph graph.json`. Preview with `veebzy import graph.json`, apply the approved merge with `veebzy import graph.json --apply`, then view it in `veebzy ui`.
- Search notes with exact line citations via `veebzy index <folder>` and `veebzy find "<phrase>" --json`.

## Guides and templates

- [guides/principles.md](guides/principles.md) — Folder design rules, naming, context budgeting, and Veebzy conventions.
- [guides/layouts.md](guides/layouts.md) — Detailed walkthroughs of all five layouts, nesting patterns, and common traps.
- [guides/research-base.md](guides/research-base.md) — Building a quote-verified Research Base from interviews, transcripts, or docs.
- [guides/codebase-map.md](guides/codebase-map.md) — Mapping an unfamiliar codebase and wiring services into `veebzy register` / `veebzy impact`.
- Templates in [templates/](templates/): `project-readme.md`, `blueprint.md`, `step.md`, `review.md`, `setup-questions.md`, `record.md`, `team-node.md`, `codebase-part.md`, `codebase-flow.md`, `source-note.md`, `topic-note.md`, `claim-note.md`, and `avoid-terms.txt`.
