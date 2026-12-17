-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

ALTER TABLE events ADD COLUMN digest TEXT;
CREATE TABLE requests(
 sender TEXT NOT NULL REFERENCES jobs, recipient TEXT NOT NULL REFERENCES jobs,
 body TEXT NOT NULL, asked INTEGER NOT NULL DEFAULT(unixepoch()),
 reply TEXT, answered INTEGER,
 PRIMARY KEY(sender,recipient)
);
