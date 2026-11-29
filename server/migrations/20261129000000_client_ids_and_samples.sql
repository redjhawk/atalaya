-- Client ids for fixes and the samples table (issue #13).

ALTER TABLE fixes ADD COLUMN client_id TEXT;   -- NULL only on rows stored before #13

CREATE UNIQUE INDEX fixes_by_client_id ON fixes (device_id, client_id);

CREATE TABLE samples (
    id               INTEGER PRIMARY KEY,
    device_id        TEXT NOT NULL REFERENCES devices (id),
    client_id        TEXT NOT NULL,
    ts               INTEGER NOT NULL,     -- Unix ms, device clock
    battery_level    INTEGER NOT NULL CHECK (battery_level BETWEEN 0 AND 100),
    battery_charging INTEGER NOT NULL CHECK (battery_charging IN (0, 1)),
    network_type     TEXT NOT NULL CHECK (network_type IN ('wifi', 'mobile', 'none')),
    network_signal   INTEGER CHECK (network_signal BETWEEN -150 AND 0),  -- dBm; NULL when absent
    received_at      INTEGER NOT NULL,     -- Unix ms, server clock
    UNIQUE (device_id, client_id),
    CHECK (network_type <> 'none' OR network_signal IS NULL)
) STRICT;
