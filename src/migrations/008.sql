-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

CREATE TABLE effects(
 key TEXT PRIMARY KEY NOT NULL, job TEXT NOT NULL REFERENCES jobs,
 command_hash TEXT NOT NULL, next_hash TEXT,
 state TEXT NOT NULL CHECK(state IN ('pending','applied','absent')),
 receipt TEXT,
 CHECK ((state='pending') = (receipt IS NULL))
);
CREATE INDEX effects_job ON effects(job,state);
CREATE UNIQUE INDEX one_unresolved_effect ON effects(job) WHERE state='pending';

-- Plain foreground commands have no business key or receipt contract.
CREATE TABLE unconfirmed_runs(
 job TEXT NOT NULL REFERENCES jobs, command_hash TEXT NOT NULL,
 PRIMARY KEY(job,command_hash)
);
