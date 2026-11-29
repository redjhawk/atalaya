-- Latest sample of one device for the panel status (issue #15).
CREATE INDEX samples_by_device_ts ON samples (device_id, ts);
