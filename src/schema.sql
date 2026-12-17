-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

PRAGMA user_version=1;
CREATE TABLE jobs(
 id TEXT PRIMARY KEY, owner TEXT NOT NULL, brief TEXT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('active','waiting','done','cancelled')),
 deadline INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE scopes(job TEXT REFERENCES jobs, path TEXT NOT NULL, PRIMARY KEY(job,path));
CREATE TABLE needs(job TEXT REFERENCES jobs, prerequisite TEXT REFERENCES jobs, PRIMARY KEY(job,prerequisite));
CREATE TABLE events(job TEXT REFERENCES jobs, owner TEXT NOT NULL, action TEXT NOT NULL,
 note TEXT NOT NULL, at INTEGER NOT NULL DEFAULT(unixepoch()));
CREATE INDEX history ON events(job);
CREATE VIEW blockers AS
 SELECT DISTINCT s.job, j.id AS blocker FROM scopes s JOIN scopes other
 ON s.job<>other.job AND (instr(s.path||'/',other.path||'/')=1 OR instr(other.path||'/',s.path||'/')=1)
 JOIN jobs j ON other.job=j.id WHERE j.state='active'
 UNION SELECT n.job, n.prerequisite FROM needs n JOIN jobs j ON j.id=n.prerequisite WHERE j.state<>'done';
CREATE TABLE systems(id TEXT PRIMARY KEY, owner TEXT NOT NULL, recovery TEXT NOT NULL, minutes INTEGER NOT NULL,watch TEXT);
CREATE TABLE edges(consumer TEXT REFERENCES systems, provider TEXT REFERENCES systems, PRIMARY KEY(consumer,provider));
CREATE TABLE observations(id INTEGER PRIMARY KEY, system TEXT REFERENCES systems, state TEXT NOT NULL, evidence TEXT NOT NULL, at INTEGER NOT NULL DEFAULT(unixepoch()));
CREATE INDEX latest ON observations(system,id);
CREATE TABLE documents(path TEXT PRIMARY KEY, digest TEXT NOT NULL);
CREATE VIRTUAL TABLE lines USING fts5(body,path UNINDEXED,line UNINDEXED);
