# Blueprint Principles

Use these defaults when designing a new Blueprint layout. For established projects, preserve the existing structure and point to the instructions and decisions already in use.

## Human-first naming

Pick folder and file names that make sense to someone opening the directory in File Explorer or Finder without reading a manual:

- Use plain capitalized folder names (`Reference/`, `Templates/`, `Steps/`, `Output/`, `Archive/`, `Records/`, `Sources/`, `Topics/`, `Claims/`, `Parts/`, `Flows/`) — matching Veebzy's own `Projects/`, `Handoffs/`, `Mainframe/`, and `Skills/`.
- Avoid leading underscores (`_shared`, `_tools`, `_archive`, `_index.md`) or cryptic abbreviations.
- Keep numbered step folders clean and sortable: `Steps/01-gather/`, `Steps/02-draft/`, `Steps/03-publish/`.
- Reserve `README.md` for folder guidance, `BLUEPRINT.md` for project layout rules, `STEP.md` for a stage contract, `REVIEW.md` for a stage gate verdict, and `INDEX.md` for generated directory listings.

## Context layering

Load information progressively instead of dumping an entire project into one prompt:

1. **Workspace root (`AGENTS.md`, `soul.md` when present)** — The owner's standing instructions, claim rules, and workspace routing.
2. **Project front door (`Projects/<name>/README.md`)** — Under ~60 lines. Explains what this project produces and where to go next.
3. **Project blueprint (`BLUEPRINT.md`)** — How runs move through folders, naming rules, and any deliberate exceptions.
4. **Step contract (`Steps/<nn-name>/STEP.md`)** — Exact working inputs, reference rules, instructions, output location, and review check for one step.
5. **Working files (`Output/`, `Records/`, `Sources/`, etc.)** — The actual artifacts read or written during that step.

An agent working on Step 02 should only read `Steps/02-draft/STEP.md`, the files explicitly listed under its `## Inputs`, and the output target—nothing else.

## Writing strong `STEP.md` contracts

Every `STEP.md` has four required headings:

- **`## Inputs`**: Split into **Working** (changes every run, e.g., `../01-gather/Output/notes.md`) and **Reference** (stable rules, e.g., `../../Reference/voice.md`). Wrap every path in backticks so `veebzy blueprint links` validates them automatically.
- **`## Job`**: Concrete, ordered instructions. When a deterministic command handles the step (Rust CLI, build script, formatter), put the exact command right here.
- **`## Output`**: Exact destination file(s) inside `Output/` or a target collection folder.
- **`## Review`**: Who or what approves the output before the next step begins. For automated or secondary checks, write `REVIEW.md` beside `STEP.md` with line 1 set to `Status: pass` or `Status: fail — <reason>`.

## Separating stable rules from run outputs

Rules and examples (`Reference/`) constrain how work should look; working inputs (`Output/`) are transformed into new deliverables. Keeping them in separate folders prevents an agent from accidentally editing a standing rule during a run—and makes it easy to reuse the same `Reference/` across dozens of runs.

## Context budget

Keep `STEP.md` plus every file it reads under roughly **8,000 tokens** (~32 KB of text). When `veebzy blueprint check` warns that a step is too heavy:

- Narrow `## Inputs` to only the files that step genuinely needs.
- Split one broad step into two focused steps with a clean intermediate file in `Output/`.
- Move large raw archives out of the working path and reference distilled summaries.

## Avoiding over-engineering

Climb the complexity ladder only when needed:

1. **One chat** — One-off task. No folder structure needed.
2. **One note or skill** — Repeatable task that fits in a single pass.
3. **A Veebzy Blueprint folder** — Multi-step, checked, repeatable work or an ongoing collection shared across sessions and people.
4. **Custom software** — High-concurrency serving, real-time multi-user state, or automated branching pipelines.

If a step is never edited or fails zero times, fold it into an adjacent step or turn its check into a command.
