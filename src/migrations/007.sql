-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

CREATE TABLE automation(
 id INTEGER PRIMARY KEY CHECK(id=1), policy TEXT NOT NULL,
 enrolled TEXT NOT NULL DEFAULT(date('now','localtime')), first_event INTEGER NOT NULL,
 incomplete INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE watches(path TEXT PRIMARY KEY, digest TEXT);
CREATE TABLE signals(
 id INTEGER PRIMARY KEY, kind TEXT NOT NULL, source TEXT NOT NULL,
 at INTEGER NOT NULL DEFAULT(unixepoch()), delivery TEXT
);
CREATE INDEX signal_source ON signals(source,id);
CREATE TRIGGER signal_health AFTER INSERT ON observations
 WHEN EXISTS(SELECT 1 FROM automation) AND NEW.state IN ('ok','failed')
 AND NOT EXISTS(SELECT 1 FROM observations WHERE system=NEW.system AND at>NEW.at)
 AND NEW.state<>coalesce((SELECT state FROM observations
    WHERE system=NEW.system AND id<>NEW.id AND state IN ('ok','failed')
    ORDER BY at DESC,id DESC LIMIT 1),'ok')
BEGIN
 INSERT INTO signals(kind,source)
 VALUES(CASE NEW.state WHEN 'failed' THEN 'failure' ELSE 'recovered' END, NEW.system);
END;
CREATE TRIGGER signal_done AFTER UPDATE OF state ON jobs
 WHEN NEW.state='done' AND OLD.state<>'done' AND EXISTS(SELECT 1 FROM automation)
BEGIN
 INSERT INTO signals(kind,source) VALUES('completed',NEW.id);
END;
CREATE TABLE reviews(
 id INTEGER PRIMARY KEY, at INTEGER NOT NULL DEFAULT(unixepoch()),
 friday TEXT UNIQUE, complete INTEGER NOT NULL, last_event INTEGER NOT NULL, body TEXT NOT NULL
);
CREATE TABLE declined(basis TEXT PRIMARY KEY, at INTEGER NOT NULL DEFAULT(unixepoch()));
CREATE TABLE dispatches(
 signal INTEGER NOT NULL REFERENCES signals, route TEXT NOT NULL, job TEXT NOT NULL UNIQUE,
 policy TEXT NOT NULL, state TEXT NOT NULL, thread TEXT UNIQUE, run TEXT, PRIMARY KEY(signal,route)
);
