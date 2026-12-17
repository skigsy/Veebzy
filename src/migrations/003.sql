-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

ALTER TABLE systems ADD COLUMN group_name TEXT NOT NULL DEFAULT '';
ALTER TABLE systems ADD COLUMN kind TEXT NOT NULL DEFAULT '';
ALTER TABLE systems ADD COLUMN summary TEXT NOT NULL DEFAULT '';
ALTER TABLE systems ADD COLUMN status TEXT NOT NULL DEFAULT '';
ALTER TABLE edges RENAME TO old_edges;
CREATE TABLE edges(
 consumer TEXT NOT NULL REFERENCES systems, provider TEXT NOT NULL REFERENCES systems,
 id TEXT NOT NULL DEFAULT '', relationship TEXT NOT NULL DEFAULT '',
 PRIMARY KEY(consumer,provider,id)
);
INSERT INTO edges(consumer,provider) SELECT consumer,provider FROM old_edges;
DROP TABLE old_edges;
