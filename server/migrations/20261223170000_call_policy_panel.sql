-- Times the panel shows for the call policy (issue #135). NULL = unknown (before this change).
ALTER TABLE devices ADD COLUMN contacts_synced_at INTEGER;  -- Unix ms, server clock, last accepted contact sync
ALTER TABLE commands ADD COLUMN acked_at INTEGER;           -- Unix ms, server clock, when the ack was applied
