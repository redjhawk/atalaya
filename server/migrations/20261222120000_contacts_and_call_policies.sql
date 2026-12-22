-- Contact photo and call policy of a device (issue #131). No call log.
CREATE TABLE contacts (
    device_id TEXT NOT NULL REFERENCES devices (id),
    position  INTEGER NOT NULL,          -- order as sent, from 0
    name      TEXT NOT NULL,
    number    TEXT NOT NULL,             -- E.164
    PRIMARY KEY (device_id, position)
) STRICT;

CREATE TABLE call_policies (
    device_id       TEXT PRIMARY KEY REFERENCES devices (id),
    mode            TEXT NOT NULL CHECK (mode IN ('OFF', 'ALL_CONTACTS', 'EXPLICIT_LIST')),
    allowed_numbers TEXT NOT NULL,       -- JSON array of E.164 strings, order kept
    default_region  TEXT NOT NULL
) STRICT;
