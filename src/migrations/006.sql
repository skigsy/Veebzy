-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

-- No baseline exists for jobs already active or closed before this upgrade.
ALTER TABLE jobs ADD COLUMN file_state TEXT;

CREATE TABLE job_snapshots(
 job TEXT NOT NULL REFERENCES jobs, revision INTEGER NOT NULL,
 manifest TEXT NOT NULL, PRIMARY KEY(job,revision)
);
CREATE TABLE job_blobs(digest TEXT PRIMARY KEY, content BLOB NOT NULL);
