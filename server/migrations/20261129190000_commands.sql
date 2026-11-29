-- Commands from the server to a device (issue #16).

CREATE TABLE commands (
    id         INTEGER PRIMARY KEY,
    device_id  TEXT NOT NULL REFERENCES devices (id),
    type       TEXT NOT NULL,          -- 'REQUEST_LOCATION' for now
    status     TEXT NOT NULL CHECK (status IN ('pending', 'sent', 'ok', 'error')),
    created_at INTEGER NOT NULL        -- Unix ms, server clock
) STRICT;

CREATE INDEX commands_by_device_status ON commands (device_id, status);
