-- Device information in the anti-theft mode (#204, server part #263): the
-- requests, the device's replies, and the request a REQUEST_DEVICE_INFO
-- command carries.

CREATE TABLE device_info_requests (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id    TEXT NOT NULL REFERENCES devices (id),
    status       TEXT NOT NULL CHECK (status IN ('pending', 'answered', 'error')),
    requested_by TEXT NOT NULL CHECK (requested_by IN ('server', 'panel')),
    requested_at INTEGER NOT NULL,
    ended_at     INTEGER,
    CHECK ((status = 'pending') = (ended_at IS NULL))
) STRICT;
CREATE UNIQUE INDEX device_info_one_pending ON device_info_requests (device_id) WHERE status = 'pending';
CREATE INDEX device_info_requests_by_device ON device_info_requests (device_id, requested_at, id);

CREATE TABLE device_info_replies (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    request_id         INTEGER NOT NULL UNIQUE REFERENCES device_info_requests (id),
    device_id          TEXT NOT NULL REFERENCES devices (id),
    activation_id      INTEGER REFERENCES anti_theft_activations (id),
    received_at        INTEGER NOT NULL,
    battery_level      INTEGER CHECK (battery_level BETWEEN 0 AND 100),
    battery_charging   INTEGER CHECK (battery_charging IN (0, 1)),
    network_type       TEXT CHECK (network_type IN ('wifi', 'mobile')),
    network_generation TEXT CHECK (network_generation IN ('2G', '3G', '4G', '5G')),
    operator           TEXT,
    sim_inserted       INTEGER CHECK (sim_inserted IN (0, 1)),
    sim_iccid          TEXT,
    sim_number         TEXT,
    imei               TEXT
) STRICT;
CREATE INDEX device_info_replies_by_device ON device_info_replies (device_id, received_at, id);

-- REQUEST_DEVICE_INFO only.
ALTER TABLE commands ADD COLUMN request_id INTEGER;
