CREATE TABLE anti_theft_activations (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id  TEXT NOT NULL REFERENCES devices (id),
    started_at INTEGER NOT NULL,
    ends_at    INTEGER NOT NULL,
    ended_at   INTEGER,
    end_reason TEXT CHECK (end_reason IN ('DEACTIVATED', 'EXPIRED')),
    CHECK ((ended_at IS NULL) = (end_reason IS NULL))
) STRICT;
CREATE UNIQUE INDEX anti_theft_one_open ON anti_theft_activations (device_id) WHERE ended_at IS NULL;
CREATE INDEX anti_theft_by_device ON anti_theft_activations (device_id, started_at);

CREATE TABLE anti_theft_events (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    activation_id INTEGER NOT NULL REFERENCES anti_theft_activations (id),
    type          TEXT NOT NULL CHECK (type IN ('ACTIVATED', 'RENEWED', 'DEACTIVATED', 'EXPIRED')),
    by            TEXT NOT NULL CHECK (by IN ('panel', 'server')),
    at            INTEGER NOT NULL
) STRICT;
CREATE INDEX anti_theft_events_by_activation ON anti_theft_events (activation_id, at, id);
