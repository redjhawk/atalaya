-- Tracking state reported with a sample (issue #86). NULL on samples without it (older locators).
ALTER TABLE samples ADD COLUMN tracking_state TEXT
    CHECK (tracking_state IN ('moving', 'still', 'reduced', 'no_permission'));
ALTER TABLE samples ADD COLUMN tracking_since INTEGER   -- Unix ms, device clock; only with 'still'
    CHECK (tracking_since > 0)
    CHECK (CASE WHEN tracking_state = 'still' THEN tracking_since IS NOT NULL ELSE tracking_since IS NULL END);
