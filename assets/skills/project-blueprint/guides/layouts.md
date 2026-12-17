# Choosing a Layout

Every project layout is built from three simple building blocks:
- **Ordered steps** (`Steps/01-.../`, `Steps/02-.../`) where each step's `Output/` feeds the next.
- **Collections** (`Records/`, `Sources/`, `Parts/`, etc.) holding similarly shaped Markdown files copied from one template.
- **Routing files** (`README.md`, `BLUEPRINT.md`, generated `INDEX.md`) that point to content without storing bulk prose.

Start with the smallest layout that matches your work. Layouts can nest cleanly—for example, a parent project holding a shared `Reference/` folder plus two child `Workflow` folders.

---

## 1. Workflow (`workflow`)

Use when the same multi-step process runs repeatedly to produce a deliverable (weekly reports, video scripts, client proposals, release checklists).

```text
Projects/<name>/
├── README.md
├── BLUEPRINT.md
├── INDEX.md                  (generated)
├── Reference/                Rules, voice, schemas, good examples
├── Templates/                step.md, review.md
├── Steps/
│   ├── 01-gather/
│   │   ├── STEP.md
│   │   ├── Output/
│   │   └── REVIEW.md
│   └── 02-draft/
│       ├── STEP.md
│       ├── Output/
│       └── REVIEW.md
└── Archive/
```

**Watch out for:** Too many tiny steps (merge stages no one reviews separately) or vague inputs (always list exact relative paths under `## Inputs`).

---

## 2. Records (`records`)

Use when work accumulates around named items over time (clients, vendors, equipment, recurring incidents, personal projects).

```text
Projects/<name>/
├── README.md
├── BLUEPRINT.md
├── INDEX.md                  (generated — shows each record's status & summary)
├── Reference/                Record rules and valid status values
├── Templates/                record.md
├── Records/
│   ├── README.md
│   └── acme-corp.md          (or acme-corp/ folder when attachments grow)
└── Archive/
```

**Watch out for:** Letting status drift into free-form notes. Keep one frontmatter `status:` line (`active`, `waiting`, `paused`, `closed`) so `veebzy blueprint index` surfaces the full board instantly.

---

## 3. Research Base (`research-base`)

Use when turning raw transcripts, interviews, books, or articles into durable notes, claims, or scripts where every quote must trace back to its source.

```text
Projects/<name>/
├── README.md
├── BLUEPRINT.md
├── INDEX.md                  (generated)
├── Reference/
│   ├── README.md
│   └── avoid-terms.txt       Phrases that must never leak into finished notes
├── Templates/                source-note.md, topic-note.md, claim-note.md
├── Sources/                  One summary note per raw source
├── Topics/                   Durable ideas linked to claims
├── Claims/                   Quote-backed assertions checked by `blueprint quotes`
├── Steps/
│   ├── 01-ingest/
│   └── 02-verify/
└── Archive/
```

See [research-base.md](research-base.md) for the full ingestion and quote-verification workflow.

---

## 4. Team Map (`team-map`)

Use when documenting how an organization, business unit, or multi-service operation fits together.

```text
Projects/<name>/
├── README.md
├── BLUEPRINT.md
├── INDEX.md                  (generated)
├── Reference/
├── Templates/                team-node.md
├── Teams/                    Who owns each function (`uses:` / `delivers:`)
├── Processes/                Recurring cross-team workflows
├── Data/                     Shared systems of record, sheets, and stores
└── Archive/
```

**Watch out for:** Describing org charts instead of actual handoffs. Every team or process note should name concrete inputs (`uses:`) and outputs (`delivers:`) linked to sibling notes so `veebzy blueprint links . --graph team.json` draws the real dependency graph.

---

## 5. Codebase Map (`codebase-map`)

Use when documenting a codebase or service stack so future agents know what lives where and what a change can break before touching code.

```text
Projects/<name>/
├── README.md
├── BLUEPRINT.md
├── INDEX.md                  (generated)
├── Reference/
├── Templates/                codebase-part.md, codebase-flow.md
├── Parts/                    One note per major module, service, or database
├── Flows/                    End-to-end request or data journeys linking Parts
├── Steps/
│   ├── 01-inventory/
│   └── 02-map-flows/
└── Archive/
```

See [codebase-map.md](codebase-map.md) for how to sync mapped services into `veebzy register`, `veebzy impact`, and `veebzy ui`.
