# Test cases: foto de la agenda y política de llamadas (issue #131)

All cases are in `server/tests/` and run the device and panel routers in process against a temporary SQLite
database (real handlers, real database), unless noted. Fingerprints, device ids, names and numbers are obvious
fakes (`+155555501xx`). "Reference 401" is the response of `POST /telemetry/{device}` in the same situation.
Panel requests are sent with and without the fingerprint header where noted. `Pending commands` means rows of the
command queue for the device, read through `GET /commands/{device}` or the database.

## Contact sync (`POST /contacts/{device}/sync`, device API)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-CONTACTS-003, FR-CONTACTS-004, UC-CONTACTS-001 | integration | Given an enrolled device with no photo. When it posts two contacts (Ana `+15555550101`, Luis `+15555550102`). Then `200` with body `{"contacts":2}` and the stored photo is exactly those two rows, names and numbers as sent. | Order and exact text preserved. |
| TC-002 | FR-CONTACTS-004, FR-CONTACTS-003, UC-CONTACTS-001 | integration | Given the photo of TC-001. When the device posts one contact (Eva `+15555550103`). Then `200` `{"contacts":1}` and the photo is only Eva; Ana and Luis are gone. | Replacement, not merge; same number resent with a new name keeps only the new name. |
| TC-003 | FR-CONTACTS-005, UC-CONTACTS-001 | integration | Given a photo with two contacts. When the device posts `{"contacts":[]}`. Then `200` `{"contacts":0}` and the photo is empty. | Empty on a device that never had a photo also gives `200` `{"contacts":0}`. |
| TC-004 | FR-CONTACTS-003, FR-CONTACTS-009 | integration | When posting exactly 5000 valid contacts. Then `200` `{"contacts":5000}`. When posting 5001. Then `400` and the photo is unchanged. | Boundary of the list size. |
| TC-005 | FR-CONTACTS-004, FR-CONTACTS-003 | integration | When a contact has extra fields (`email`, `photo`) and the body has extra top-level fields. Then `200`, and the stored contact has only name and number (nothing else persisted). | Duplicated names and duplicated numbers are accepted and stored as sent (count equals the sent length). |
| TC-006 | FR-CONTACTS-003, FR-CONTACTS-009 | integration | Name boundaries: a 100-character name is accepted; 101 characters, `""`, `"   "` give `400`. A name with multibyte characters of 100 chars is accepted. | Length counted in characters, not bytes. |
| TC-007 | FR-CONTACTS-009 | integration | Number rules: `+15555550101`, `+12` (2 digits) and `+` plus 15 digits accepted; `15555550101`, `+1 555 555 0101`, `+0123`, `112`, `+1`, `+` plus 16 digits, `+1555-555-0101`, `""`, number as integer give `400`. | Photo unchanged after each rejection. |
| TC-008 | FR-CONTACTS-009, FR-CONTACTS-010, FR-CONTACTS-006 | integration | Given an existing photo. When posting bodies: not JSON, `{}`, `contacts` as object/string/null, a contact that is a string, missing `name`, missing `number`, `name` as number. Then each gives `400` and the earlier photo is intact. Then a body of 3 valid contacts plus 1 invalid gives `400` and none of the 3 is stored. | One invalid contact rejects all; empty body. |
| TC-009 | FR-CONTACTS-001, FR-CONTACTS-002 | integration | Posting a valid body without fingerprint header, with an unknown fingerprint, with another device's fingerprint, to a non-existent `{device}`, and to a revoked device. Then all five give `401`, byte-identical to each other and to the reference 401, and no photo changes. Repeat with an invalid body (not JSON, bad number): still `401`, not `400`. | Identity before body. |
| TC-010 | FR-CONTACTS-007 | integration | Given two devices A and B each with a photo. When A posts a new photo. Then B's photo is unchanged and A's is replaced. | Also an empty post by A leaves B intact. |
| TC-011 | FR-CONTACTS-008 | integration | Given an enrolled device. When 20 concurrent posts with distinct lists of different lengths are sent. Then all return `200` and the final photo equals exactly one of the sent lists (no mix of rows). | Concurrency. |
| TC-012 | FR-CONTACTS-011, UC-CALLPOLICY-004 | integration | Given devices A and B with photos. When A is deleted (same operation as the existing device removal). Then A has no photo rows and B's photo is intact. | Covered together with TC-031 for the policy. |
| TC-013 | FR-CONTACTS-012 | integration | A `POST /contacts/{device}/sync` on the panel router, with and without the fingerprint header and with a valid body. Then `404` both times and no photo changes. | |
| TC-014 | FR-CONTACTS-013, FR-CONTACTS-006 | integration | Given a photo and a database that fails (pool closed or table made unavailable). When the device posts a valid body. Then `503` and, once the database is back, the previous photo is whole. | A failure halfway through the insert (a forced constraint error) also leaves the old photo entire. |
| TC-015 | FR-CONTACTS-014 | integration | Open the migrated schema. Then no table or column is related to calls or call attempts (only the known tables, listed literally in the test). Then `POST`/`PUT` on candidate paths `/calls`, `/calls/{device}`, `/call-log/{device}` on both routers return `404`/`405` and persist nothing. | A call-policy change and a photo post create no rows outside the policy, photo and command tables. |
| TC-016 | FR-CONTACTS-015, FR-CALLPOLICY-018 | integration | Read `server/README.md`. Then it contains the heading/route text `POST /contacts/{device}/sync`, the codes `200`, `400`, `401`, `503` with causes, the statement that no call log is kept, `GET /policies/{device}/call`, `PUT /policies/{device}/call`, `UPDATE_CALL_POLICY`, the three modes, the default policy `ES`, the 1000-number limit and fake example values only. | Documentation check by literal strings. |

## Call policy: query (`GET /policies/{device}/call`, device API)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-017 | FR-CALLPOLICY-002, UC-CALLPOLICY-001 | integration | Given an enrolled device with no policy. When it gets its policy. Then `200` with exactly `{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}`. | The GET does not create a row nor a command and does not change last contact. |
| TC-018 | FR-CALLPOLICY-001, FR-CALLPOLICY-005, UC-CALLPOLICY-001 | integration | Given a stored policy `EXPLICIT_LIST`, numbers `["+15555550102","+15555550101"]`, region `PT`. When the device gets it. Then `200` with exactly that object, numbers in that order. | Repeated GETs return the same body. |
| TC-019 | FR-CALLPOLICY-003, UC-CALLPOLICY-001 | integration | GET with no fingerprint header, unknown fingerprint, other device's fingerprint, non-existent `{device}`, revoked device. Then all five give `401`, identical to each other and to the reference 401; no policy is leaked even if one is stored. | |

## Call policy: change (`PUT /policies/{device}/call`, panel)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-020 | FR-CALLPOLICY-004, FR-CALLPOLICY-005, UC-CALLPOLICY-002 | integration | Given a device with the default policy. When the panel puts `EXPLICIT_LIST`, `["+15555550101","+15555550102"]`, `ES`. Then `200` with that same object, and the device GET returns it with the same order. | Extra request fields are ignored and not echoed. |
| TC-021 | FR-CALLPOLICY-004 | integration | Given a stored policy. When the panel puts a different one. Then the GET returns only the new one (replacement). Also modes `OFF` and `ALL_CONTACTS` with numbers stored as sent (`ALL_CONTACTS` with `["+15555550101"]` keeps the list). | A revoked device accepts the put with `200`. Empty list and exactly 1000 numbers accepted. |
| TC-022 | FR-CALLPOLICY-006, UC-CALLPOLICY-002 | integration | Put to a non-existent `{device}`. Then `404`, nothing stored and no command created anywhere. | |
| TC-023 | FR-CALLPOLICY-007, UC-CALLPOLICY-002 | integration | Given a stored policy and no pending command. When the panel sends: non-JSON, missing each of the three fields, `mode` `"BLOCK"`/`"off"`/number, `allowed_numbers` as string/object, 1001 numbers, an element `15555550101`/`"+0123"`/integer/null, `default_region` `"es"`,`"ESP"`,`"E1"`,`""`,`"ÉS"`, number. Then each gives `400`, the GET still returns the original policy and the command list is unchanged. | Each field alone invalid with the rest valid. |
| TC-024 | FR-CALLPOLICY-008 | integration | The same valid put with and without a fingerprint header (also with an unknown one). Then both return `200` with identical bodies. | |
| TC-025 | FR-CALLPOLICY-009 | integration | Given devices A and B. When the panel changes A's policy. Then B's GET still returns what it had (default or its own) and B has no new command. | |
| TC-026 | FR-CALLPOLICY-016 | integration | `PUT /policies/{device}/call` on the device router (with the right fingerprint) and `GET /policies/{device}/call` on the panel router. Then `404` or `405`, the body contains no policy, and the stored policy is unchanged. | A stored non-default policy exists so a leak would be visible. |
| TC-027 | FR-CALLPOLICY-017 | integration | With a failing database, the device GET and the panel PUT return `503`. With a forced failure on the command insert after the policy write, the PUT fails with `503` and the policy and the command list are both as before (all or nothing). | |

## Call policy: notice to the device

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-028 | FR-CALLPOLICY-010, FR-CALLPOLICY-012, UC-CALLPOLICY-002, UC-CALLPOLICY-003 | integration | Given a device with no connection. When the panel puts a policy different from default. Then `GET /commands/{device}` returns one `UPDATE_CALL_POLICY` command (then `sent`) with the same four fields as other commands and no policy fields. A put that differs only in region, or only in order of numbers, also creates one. | Command body carries no `mode` or `allowed_numbers`. |
| TC-029 | FR-CALLPOLICY-010, FR-CALLPOLICY-013, UC-CALLPOLICY-002 | integration | Given a pending `UPDATE_CALL_POLICY`. When the panel puts another, different policy. Then still exactly one pending command and the GET returns the second policy. After the device acks the first (`ok`), a further different put creates a new command with a different id. | Two puts in a row. |
| TC-030 | FR-CALLPOLICY-011, UC-CALLPOLICY-002 | integration | (a) Device with no stored policy: put equal to the default. Then `200` and no command. (b) After a stored policy and acked command: put exactly the same policy. Then `200`, no new command. | Default counts as current policy when none stored. |
| TC-031 | FR-CALLPOLICY-012, UC-CALLPOLICY-003 | integration | Given the device has an open commands connection (real WebSocket on the device listener). When the panel puts a different policy. Then within 1 second the device receives an `UPDATE_CALL_POLICY` message and the command is `sent`; the device acks by the connection (`ok`) and the command is `ok`. Also: with no connection, the command stays `pending` and is delivered on opening the connection; and an ack by HTTP also sets `ok`. | After the ack, `GET /policies` returns the new policy. |
| TC-032 | FR-CALLPOLICY-013 | integration | Given an enrolled device. When 20 concurrent puts with different valid policies are sent. Then all return `200`, at most one `UPDATE_CALL_POLICY` is `pending`, and the stored policy equals exactly one of the sent policies. | Concurrency. |
| TC-033 | FR-CALLPOLICY-014, UC-CALLPOLICY-003 | integration | Given a pending `UPDATE_CALL_POLICY`. When forcing a location update is requested. Then a `REQUEST_LOCATION` is created as if there were none pending. Given a pending `REQUEST_LOCATION`. When the panel puts a different policy. Then an `UPDATE_CALL_POLICY` is still created. | Both orderings. |
| TC-034 | FR-CALLPOLICY-015, FR-CONTACTS-011, UC-CALLPOLICY-004 | integration | Given devices A and B, each with photo, policy and an `UPDATE_CALL_POLICY` command. When A is deleted. Then A's policy, photo and commands are gone (its GET no longer returns a stored policy), B's are intact. A device deleted and enrolled again with a new id starts with the default policy. | Failure of the deletion in the middle leaves all of A's data in place (single transaction). |

## End-to-end flow

| TC | Covers | Level | Given / When / Then |
|---|---|---|---|
| TC-035 | FR-CONTACTS-003, FR-CONTACTS-004, FR-CONTACTS-009, UC-CONTACTS-001 | integration (feature path, device) | Follows `feature-path.md` "El device envía su agenda": 2 contacts gives `{"contacts":2}`; 1 contact gives `{"contacts":1}`; number `600 000 000` gives `400`. |
| TC-036 | FR-CALLPOLICY-001, FR-CALLPOLICY-002, FR-CALLPOLICY-004, FR-CALLPOLICY-005, FR-CALLPOLICY-010, FR-CALLPOLICY-011, FR-CALLPOLICY-012, UC-CALLPOLICY-001, UC-CALLPOLICY-002, UC-CALLPOLICY-003 | integration (feature path, panel and device) | Follows `feature-path.md` "La persona del panel cambia la política y el device la recibe", steps 1 to 9: default GET; put `EXPLICIT_LIST` gives `200`; one `UPDATE_CALL_POLICY` `sent`; GET returns it in order; ack `ok`; identical put creates nothing; `ALL_CONTACTS` put creates a new command with a different id and the GET shows `ALL_CONTACTS`. |

## Coverage

- FR-CALLPOLICY-001: TC-018, TC-036. 002: TC-017, TC-036. 003: TC-019. 004: TC-020, TC-021, TC-036. 005: TC-018, TC-020, TC-036. 006: TC-022. 007: TC-023. 008: TC-024. 009: TC-025. 010: TC-028, TC-029, TC-036. 011: TC-030, TC-036. 012: TC-028, TC-031, TC-036. 013: TC-029, TC-032. 014: TC-033. 015: TC-034. 016: TC-026. 017: TC-027. 018: TC-016.
- FR-CONTACTS-001: TC-009. 002: TC-009. 003: TC-001, TC-002, TC-004–TC-006. 004: TC-001, TC-002, TC-005. 005: TC-003. 006: TC-008, TC-014. 007: TC-010. 008: TC-011. 009: TC-004–TC-008. 010: TC-008. 011: TC-012, TC-034. 012: TC-013. 013: TC-014. 014: TC-015. 015: TC-016.
