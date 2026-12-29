CREATE TABLE anti_theft_events_new (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    activation_id INTEGER NOT NULL REFERENCES anti_theft_activations (id),
    type          TEXT NOT NULL CHECK (type IN ('ACTIVATED', 'RENEWED', 'DEACTIVATED', 'EXPIRED')),
    by            TEXT NOT NULL CHECK (by IN ('panel', 'server', 'device')),
    at            INTEGER NOT NULL,
    CHECK (by <> 'device' OR type = 'ACTIVATED')
) STRICT;
INSERT INTO anti_theft_events_new (id, activation_id, type, by, at)
    SELECT id, activation_id, type, by, at FROM anti_theft_events;
DROP TABLE anti_theft_events;
ALTER TABLE anti_theft_events_new RENAME TO anti_theft_events;
CREATE INDEX anti_theft_events_by_activation ON anti_theft_events (activation_id, at, id);
