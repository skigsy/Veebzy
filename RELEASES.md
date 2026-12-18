# Veebzy 0.3.0 preview · owner updates · schema 9

**Owner-reviewed upgrades bound to a SHA-256 plan: no silent updaters, no surprise migrations.**

**Exact build:** `veebzy release` prints the executable SHA-256, release
title, schema and hashes of these notes and the procedure. Match the
executable to independent build evidence; the version alone isn't unique.

**Changed:** An owner's agent can compare a candidate without writing.
`upgrade` now requires the reviewed SHA-256. Old unattended invocations
must stop and go through review. New and attached workspaces receive an
exact build receipt and the same update procedure. No background updater.

**Required to adopt:** Replace a differing executable, record the build and
procedure, repair listed missing layout files and handoffs, archive listed
legacy closed jobs, and apply the entire pending schema range. Supported
starting schemas: 1 through 9 on a stopped local host. Same schema
does not mean same build. Schema 9 separates command verify observations
from manual and probe health records; schema 8 introduced guarded actions;
schema 7 introduced optional automation.

| To schema | Required database change from the preceding schema |
| --- | --- |
| 2 | Handoff fingerprints and work requests |
| 3 | System metadata and named dependency edges |
| 4 | Check commands and observation times |
| 5 | Work request, incident and external references |
| 6 | File baselines and job evidence snapshots |
| 7 | Automation, watches, events, reviews and dispatch receipts |
| 8 | Guarded actions and unconfirmed foreground runs |
| 9 | Observation provenance (`manual`, `probe`, `verify`) for hard-proof checks |

**Optional:** Refresh selected starter guidance and stage suggestions.
Connectors, schedules, external work systems and owner rules stay with
the owner. Review any adaptation as a separate edit.

**Verify and roll back:** Follow UPDATE.md. Keep the old executable and
matching database together. An older ledger cannot know about later
transactions. A downgrade is a restore, not another upgrade.
