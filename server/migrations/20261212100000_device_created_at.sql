-- Enrolment moment of a device (issue #117), server clock, Unix ms.
ALTER TABLE devices ADD COLUMN created_at INTEGER;
-- Devices enrolled before this version take the moment this migration runs.
UPDATE devices SET created_at = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER);
