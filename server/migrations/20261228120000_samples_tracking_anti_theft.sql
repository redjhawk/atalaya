-- Tracking state `anti_theft` on samples (issue #146): widens the CHECK of tracking_state by rebuilding the table.
CREATE TABLE samples_new (
    id               INTEGER PRIMARY KEY,
    device_id        TEXT NOT NULL REFERENCES devices (id),
    client_id        TEXT NOT NULL,
    ts               INTEGER NOT NULL,     -- Unix ms, device clock
    battery_level    INTEGER NOT NULL CHECK (battery_level BETWEEN 0 AND 100),
    battery_charging INTEGER NOT NULL CHECK (battery_charging IN (0, 1)),
    network_type     TEXT NOT NULL CHECK (network_type IN ('wifi', 'mobile', 'none')),
    network_signal   INTEGER CHECK (network_signal BETWEEN -150 AND 0),  -- dBm; NULL when absent
    received_at      INTEGER NOT NULL,     -- Unix ms, server clock
    tracking_state   TEXT
        CHECK (tracking_state IN ('moving', 'still', 'reduced', 'no_permission', 'anti_theft')),
    tracking_since   INTEGER               -- Unix ms, device clock; only with 'still'
        CHECK (tracking_since > 0)
        CHECK (CASE WHEN tracking_state = 'still' THEN tracking_since IS NOT NULL ELSE tracking_since IS NULL END),
    UNIQUE (device_id, client_id),
    CHECK (network_type <> 'none' OR network_signal IS NULL)
) STRICT;

INSERT INTO samples_new (id, device_id, client_id, ts, battery_level, battery_charging, network_type,
                         network_signal, received_at, tracking_state, tracking_since)
SELECT id, device_id, client_id, ts, battery_level, battery_charging, network_type,
       network_signal, received_at, tracking_state, tracking_since
FROM samples;

DROP TABLE samples;
ALTER TABLE samples_new RENAME TO samples;
CREATE INDEX samples_by_device_ts ON samples (device_id, ts);
