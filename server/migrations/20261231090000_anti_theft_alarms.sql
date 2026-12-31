-- Anti-theft alarm (#199): each sound order from the panel, its stop order
-- and the PIN failures the device reports. `stop_command_id` and
-- `commands.alarm_id` carry no foreign key: commands are deleted by device
-- deletion and by annulment.
CREATE TABLE anti_theft_alarms (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id       TEXT NOT NULL REFERENCES devices (id),
    activation_id   INTEGER NOT NULL REFERENCES anti_theft_activations (id),
    status          TEXT NOT NULL CHECK (status IN ('pending', 'ringing', 'stopped', 'error')),
    requested_by    TEXT NOT NULL CHECK (requested_by IN ('panel')),
    requested_at    INTEGER NOT NULL,
    started_at      INTEGER,
    ended_at        INTEGER,
    stop_reason     TEXT CHECK (stop_reason IN
        ('panel', 'timeout', 'pin', 'mode_ended', 'expired_undelivered')),
    stop_by         TEXT CHECK (stop_by IN ('panel', 'server')),
    stop_at         INTEGER,
    stop_command_id INTEGER
) STRICT;

CREATE INDEX anti_theft_alarms_by_device ON anti_theft_alarms (device_id, requested_at, id);

CREATE TABLE anti_theft_alarm_pin_failures (
    alarm_id INTEGER NOT NULL REFERENCES anti_theft_alarms (id),
    at       INTEGER NOT NULL,
    PRIMARY KEY (alarm_id, at)
) STRICT;

-- SOUND_ALARM / STOP_ALARM only.
ALTER TABLE commands ADD COLUMN alarm_id INTEGER;
