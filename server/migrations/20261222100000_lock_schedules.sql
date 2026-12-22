-- Lock schedules, lock state and the slot-change bookkeeping (issue #127).

ALTER TABLE commands ADD COLUMN reason TEXT;          -- 'schedule' | 'manual', LOCK/UNLOCK only

CREATE TABLE lock_schedules (
    device_id TEXT NOT NULL REFERENCES devices (id),
    position  INTEGER NOT NULL,                       -- order of the PUT body, from 0
    days      TEXT NOT NULL,                          -- 'mon,tue', in body order
    start     TEXT NOT NULL,                          -- 'HH:MM'
    "end"     TEXT NOT NULL,                          -- 'HH:MM'
    enabled   INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    PRIMARY KEY (device_id, position)
) STRICT;

-- What the device confirmed (FR-LOCK-015..020).
CREATE TABLE lock_state (
    device_id          TEXT PRIMARY KEY REFERENCES devices (id),
    state              TEXT NOT NULL CHECK (state IN ('NORMAL', 'LOCKED')),
    origin             TEXT CHECK (origin IN ('SCHEDULE', 'MANUAL')),
    since              INTEGER,                        -- Unix ms, server clock, at the ack
    last_command_at    INTEGER NOT NULL,               -- created_at of the command that set it
    last_command_id    INTEGER NOT NULL
) STRICT;

-- What the server wants (FR-LOCK-030..034, 045..050).
CREATE TABLE lock_control (
    device_id    TEXT PRIMARY KEY REFERENCES devices (id),
    order_type   TEXT CHECK (order_type IN ('LOCK', 'UNLOCK')),  -- manual order in force, or NULL
    order_at     INTEGER,                             -- Unix ms of that order
    desired      TEXT NOT NULL CHECK (desired IN ('NORMAL', 'LOCKED')),  -- last desired state
    evaluated_at INTEGER NOT NULL                     -- last instant the slot changes were evaluated
) STRICT;
