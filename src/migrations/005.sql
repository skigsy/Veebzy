-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

ALTER TABLE jobs ADD COLUMN request_id TEXT;
ALTER TABLE jobs ADD COLUMN incident TEXT;
ALTER TABLE jobs ADD COLUMN external_ref TEXT;
CREATE UNIQUE INDEX unique_request ON jobs(request_id) WHERE request_id IS NOT NULL;
