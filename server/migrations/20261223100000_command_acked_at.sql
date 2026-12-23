-- Server time (Unix ms) of the ack that moved a command to ok or error (#130).
-- NULL for commands not acked yet and for those acked before this change.
ALTER TABLE commands ADD COLUMN acked_at INTEGER;
