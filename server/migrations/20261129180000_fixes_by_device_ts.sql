-- Range reads of one device's fixes by device time (issue #14).
CREATE INDEX fixes_by_device_ts ON fixes (device_id, ts);
