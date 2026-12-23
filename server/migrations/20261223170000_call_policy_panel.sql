-- Times the panel shows for the call policy (issue #135). NULL = unknown (before this change).
ALTER TABLE devices ADD COLUMN contacts_synced_at INTEGER;  -- Unix ms, server clock, last accepted contact sync
