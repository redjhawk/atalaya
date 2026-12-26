-- Anti-theft capture bursts (issue #155). Not part of the trace: a burst fix never goes in `fixes`.
CREATE TABLE bursts (
    device_id   TEXT    NOT NULL REFERENCES devices (id),
    id          TEXT    NOT NULL,           -- id the device gave the burst
    ts          INTEGER NOT NULL,           -- Unix ms, device clock
    lat         REAL    NOT NULL,
    lon         REAL    NOT NULL,
    acc         REAL    NOT NULL,
    fix_ts      INTEGER NOT NULL,           -- Unix ms, device clock
    prov        TEXT    NOT NULL,
    received_at INTEGER NOT NULL,           -- Unix ms, server clock
    PRIMARY KEY (device_id, id)
);

CREATE TABLE burst_files (
    device_id TEXT NOT NULL,
    burst_id  TEXT NOT NULL,
    name      TEXT NOT NULL CHECK (name IN ('front_photo', 'back_photo', 'audio')),
    content   BLOB NOT NULL,
    PRIMARY KEY (device_id, burst_id, name),
    FOREIGN KEY (device_id, burst_id) REFERENCES bursts (device_id, id)
);
