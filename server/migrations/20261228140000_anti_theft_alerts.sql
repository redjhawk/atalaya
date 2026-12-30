CREATE TABLE anti_theft_alert_numbers (
    device_id TEXT NOT NULL REFERENCES devices (id),
    position  INTEGER NOT NULL,
    name      TEXT NOT NULL,
    number    TEXT NOT NULL,
    PRIMARY KEY (device_id, position),
    UNIQUE (device_id, number)
) STRICT;

CREATE TABLE anti_theft_event_recipients (
    event_id    INTEGER NOT NULL REFERENCES anti_theft_events (id),
    position    INTEGER NOT NULL,
    name        TEXT NOT NULL,
    number      TEXT NOT NULL,
    sms_status  TEXT NOT NULL DEFAULT 'pending'
        CHECK (sms_status IN ('pending', 'sent', 'failed', 'not_sent_offline')),
    sms_at      INTEGER,
    sms_reason  TEXT CHECK (sms_reason IN ('no_service', 'radio_off', 'no_permission', 'error')),
    call_status TEXT NOT NULL DEFAULT 'pending'
        CHECK (call_status IN ('pending', 'done', 'failed', 'not_sent_offline')),
    call_at     INTEGER,
    call_reason TEXT CHECK (call_reason IN ('no_service', 'radio_off', 'no_permission', 'error')),
    PRIMARY KEY (event_id, position),
    UNIQUE (event_id, number)
) STRICT;

ALTER TABLE anti_theft_events ADD COLUMN results_received INTEGER NOT NULL DEFAULT 0;
