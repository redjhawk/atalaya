# Test cases: locator contact sync (issue #132)

Specification: `docs/specifications/locator-contact-sync/functional.md`. Use cases: `docs/use-cases/locator-contact-sync/`.

All cases run as JVM unit or integration tests of `apps/locator/` (`testDebugUnitTest`) through public behaviour. Collaborators:
a fake contacts source (name, numbers, plus extra fields such as email, notes, photo and address that must never leave), a
fake permission state, a replaceable clock/scheduler (virtual time), a fake network-available signal, the real HTTP client
against a local OkHttp `MockWebServer` (routes `GET /policies/{device}/call` and `POST /contacts/{device}/sync`), a captured
log sink and an in-memory/temporary preference store. The device id is the obvious fake `device-test-001`. Names and numbers are
obviously fake (`Ana Ejemplo`, `600 000 001`, `+1 555-555-0101`). There is no device, so "end-to-end" here means the whole
sync service wired with real HTTP and the fake Android edges (flow level).

Note for the implementation stages: FR-LOCCONTACTS-007/008 call for libphonenumber, which is not in
`apps/locator/gradle/libs.versions.toml`. The expected values below are literals and do not depend on the library chosen, but the
implementation is blocked until a human adds the dependency to the catalogue (issue text).

## Cases

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-LOCCONTACTS-001, UC-001 | Integration | Given a fake agenda with `Ana Ejemplo` (`600 000 001`) that also has email, notes, photo and address, permission granted. When a sync runs. Then the server receives one `POST /contacts/device-test-001/sync` whose JSON top-level keys are exactly `["contacts"]` and every entry's keys are exactly `["name","number"]`; the body text contains none of the email, notes, photo or address values. | Extra fields in the source; several contacts. |
| TC-002 | FR-LOCCONTACTS-002, UC-001 | Integration | Given `Ana Ejemplo` with `600 000 001` and `+1 555-555-0101`. When sync runs. Then entries are `{Ana Ejemplo, +34600000001}` and `{Ana Ejemplo, +15555550101}` (two entries, same name). | Mixed international and national number. |
| TC-003 | FR-LOCCONTACTS-003, FR-LOCCONTACTS-008, UC-001 | Integration | Given `Beto Ejemplo` with no numbers, `Carla Ejemplo` with only `abc`, `12`, `*123#`, and `Dani Ejemplo` with `600 000 003`. When sync runs. Then the body has exactly one entry, `{Dani Ejemplo, +34600000003}`. | No numbers; only invalid numbers; invalid ones do not block the valid contact. |
| TC-004 | FR-LOCCONTACTS-002, FR-LOCCONTACTS-003, FR-LOCCONTACTS-008, UC-001 | Integration | Given `Ana Ejemplo` with `600 000 001`, `abc` and `+1 555-555-0101`. When sync runs. Then exactly two entries (`+34600000001`, `+15555550101`); the invalid number is not sent. | Valid and invalid numbers in one contact. |
| TC-005 | FR-LOCCONTACTS-004, UC-001 | Unit | Given contacts named `"  Ana Ejemplo  "`, a visible name of `""`, a name of `"   "` and a null name, each with one valid number. When sync runs. Then names are `Ana Ejemplo` (trimmed) and, for the other three, the entry's own E.164 number (e.g. `+34600000011`). | Leading/trailing spaces; empty; whitespace only; absent name. |
| TC-006 | FR-LOCCONTACTS-004, UC-001 | Unit | Given a contact whose name is 150 characters (`"a"` x150) and another whose name is exactly 100 characters. When sync runs. Then the first is sent as the first 100 characters (length 100), the second unchanged (length 100). | Boundary 100/101/150. |
| TC-007 | FR-LOCCONTACTS-004, UC-001 | Unit | Given a contact with no name and two valid numbers. When sync runs. Then two entries, each named with its own number (name `+34600000021` for number `+34600000021`, and likewise for the second). | Name fallback is per entry. |
| TC-008 | FR-LOCCONTACTS-005, UC-001 | Integration | Given two contacts both named `Ana Ejemplo` with `600 000 001` and `+34 600 000 001`, and one contact `Ana Ejemplo` with the same number listed twice. When sync runs. Then `{Ana Ejemplo, +34600000001}` appears exactly once. The same number under a different name (`Ana E.`) stays as a separate entry. | Duplicates inside one contact and across contacts; same number different name kept. |
| TC-009 | FR-LOCCONTACTS-006, UC-001 | Unit | Given contacts `Zoe` (`+34600000030`), `Ana` (`+34600000032`), `Ana` (`+34600000031`), `Beto` (`+34600000033`). When sync runs. Then the order is `Ana +34600000031`, `Ana +34600000032`, `Beto +34600000033`, `Zoe +34600000030`. | Same name ordered by number. |
| TC-010 | FR-LOCCONTACTS-006, UC-001 | Integration | Given 5001 contacts with distinct valid numbers, names `c0001`…`c5001` zero-padded. When sync runs. Then the body has exactly 5000 entries, the first is `c0001`, the last is `c5000`, and `c5001` is absent. Given exactly 5000, all 5000 are sent. | Boundary 5000/5001. |
| TC-011 | FR-LOCCONTACTS-007, UC-002 | Unit | Given policy region `ES`. When normalizing `600 000 001`, `+1 555-555-0101`, `0034 600 000 002`. Then results are `+34600000001`, `+15555550101`, `+34600000002`. | National, international `+`, `00` prefix; spaces and dashes. |
| TC-012 | FR-LOCCONTACTS-007, FR-LOCCONTACTS-009, UC-002 | Integration | Given the test server policy returns `200` with `default_region` `US` and the agenda has `555 555 0101`. When sync runs. Then the sync body contains `+15555550101`. | Region taken from the policy. |
| TC-013 | FR-LOCCONTACTS-007, UC-002 | Unit | Every sent number matches `^\+[1-9][0-9]{1,14}$`; a number that would normalize to a leading `0` after `+` (e.g. `+0 600 000 001`) is not sent. | E.164 shape, first digit not `0`. |
| TC-014 | FR-LOCCONTACTS-008, UC-002 | Unit | Given `+15555550101` (unassigned example number). When sync runs. Then it is sent. Given `abc`, `12`, `*123#`, empty string. Then none is sent and no error is raised. | Possible-length rule, not assigned-number rule; service codes. |
| TC-015 | FR-LOCCONTACTS-009, UC-002 | Integration | Given a sync. When it runs. Then the server sees `GET /policies/device-test-001/call` before `POST /contacts/device-test-001/sync`, and the contacts are read after the policy request (fake source records the read time/order). Two consecutive syncs each request the policy. | Order policy → read → send; per-sync policy request. |
| TC-016 | FR-LOCCONTACTS-009, UC-002 | Integration | Given a first sync where the policy answers `200` region `US`, then a second sync where the policy answers `503`. When the second sync runs with agenda `555 555 0101`. Then it is sent as `+15555550101` (last obtained region). | Non-200 keeps last region. |
| TC-017 | FR-LOCCONTACTS-009, UC-002 | Integration | Given the policy never answered `200` (server down, or `404`, or malformed body) and the agenda has `600 000 001`. When sync runs. Then the body has `+34600000001` (region `ES`) and the sync is still sent. | Never obtained → `ES`; unreachable policy does not block the sync. |
| TC-018 | FR-LOCCONTACTS-009, FR-LOCCONTACTS-021, UC-002 | Integration | Given a policy `200` with region `US`. When the service/store is recreated (new objects, same preference storage, simulating process/device restart) and the policy then fails. Then a sync of `555 555 0101` is still sent as `+15555550101`. | Persistence of the region across restart. |
| TC-019 | FR-LOCCONTACTS-010, UC-003 | Integration | Given permission granted and the location service starts (fresh process, as after boot or process death). When the service start runs. Then exactly one sync is sent without any agenda change and without waiting. | Cold start; start after boot. |
| TC-020 | FR-LOCCONTACTS-011, UC-001 | Integration | Given a running sync scheduler. When the agenda changes once. Then nothing is sent at 9 s and exactly one sync is sent at 10 s of virtual time (contains the new contact). Also for a contact changed and a contact deleted. | Add / change / delete; 10 s boundary. |
| TC-021 | FR-LOCCONTACTS-011, FR-LOCCONTACTS-014, UC-001 | Integration | Given three agenda changes at t=0, t=4 s and t=8 s (the last one removes a contact). When time advances to t=17 s. Then no send before t=18 s, exactly one send at t=18 s, and its body is the agenda as left after the third change. | Debounce restarts on each change; final state only. |
| TC-022 | FR-LOCCONTACTS-012, UC-003 | Integration | Given a sync accepted (`200`) at t=0 and no agenda change. When time advances to 24 h − 1 s. Then no new sync. At 24 h, one sync is sent. | Boundary 24 h; no change needed. |
| TC-023 | FR-LOCCONTACTS-012, FR-LOCCONTACTS-015, UC-003 | Integration | Given a sync at t=0 that fails (`503`) and a retry at 30 s that is accepted at t=30 s. When time advances. Then the next periodic sync is at t=30 s + 24 h, not at 24 h from the first (failed) attempt. | 24 h counts from last accepted, not last attempt. |
| TC-024 | FR-LOCCONTACTS-012, FR-LOCCONTACTS-021, UC-003 | Integration | Given a sync accepted at t=0, then the process is recreated at t=10 h with the same storage. When time reaches 24 h after t=0. Then the periodic sync happens at that moment (the start sync at t=10 h also happens by TC-019). | Next-due time persists across restart. |
| TC-025 | FR-LOCCONTACTS-013, UC-001, UC-004 | Integration | Given the agenda has `Ana Ejemplo`; a sync is attempted and fails with `503`; before the retry the agenda is changed (the contact renamed `Ana Nueva`) without notifying the observer. When the retry fires. Then the body contains `Ana Nueva` and not `Ana Ejemplo`; the fake source was read again for the retry. | Retry never reuses an old read. |
| TC-026 | FR-LOCCONTACTS-014, UC-001, UC-003 | Integration | Given a sync in flight (the test server holds the response). When three more reasons arrive (two changes and the 10 s debounce expiry). Then at no moment are two POSTs in flight; after the first completes exactly one more sync follows, with the agenda as it is then (total two POSTs). | Concurrency; several reasons collapse to one. |
| TC-027 | FR-LOCCONTACTS-014, UC-003 | Integration | Given the service start and a periodic reason arriving at the same virtual instant. When both fire. Then at most one request is in flight and the total number of POSTs equals the number of non-overlapping runs (never two simultaneous). | Reasons coinciding. |
| TC-028 | FR-LOCCONTACTS-015, UC-004 | Integration | Given the test server answers `503` to every sync. When a reason triggers a sync and time advances. Then attempts happen at t=0, 30 s, 90 s (30+60), 210 s (…+120), then +240, +480, +960, +1800 and again +1800 s (cap 30 min); the gap never exceeds 1800 s. | Doubling; cap; consecutive failures. |
| TC-029 | FR-LOCCONTACTS-015, UC-004 | Integration | Given failures with three different causes in turn: server down (connection refused), no response (timeout), `503`. When each happens. Then each is treated as a failure and retried with the growing wait; a `404` and a `500` also fail. A `200` is the only success. | Each failure cause; non-200 codes. |
| TC-030 | FR-LOCCONTACTS-015, UC-004 | Integration | Given two consecutive failures (wait now 120 s) and then a `200`. When a later reason makes a sync fail again. Then the first retry of that new failure comes 30 s later (wait reset to 30 s). | Reset after accepted sync. |
| TC-031 | FR-LOCCONTACTS-016, UC-004 | Integration | Given a pending retry with 20 s of 30 s waited (and a case with the wait at 1200 s). When the fake network-available signal fires. Then a sync is sent immediately (same virtual instant), without advancing the clock to the end of the wait. With no pending retry, a network-available signal sends nothing. | Early retry on network return; no spurious sync. |
| TC-032 | FR-LOCCONTACTS-017, UC-004 | Integration | Given a pending retry (wait 120 s). When the agenda changes. Then the retry does not fire at its original time; exactly one sync is sent 10 s after the change (agenda as left), and no extra sync is sent when the old retry time passes. | Change supersedes retry; no double send. |
| TC-033 | FR-LOCCONTACTS-015, UC-004 (A3) | Integration | Given the device is not enrolled (the server answers the sync with an error status such as `403` or `404`). When a sync runs. Then it is retried with the same 30 s, 60 s… schedule and no message reaches the user (no notification or status change). | No enrolment treated as any failure. |
| TC-034 | FR-LOCCONTACTS-018, UC-005 | Integration | Given permission `READ_CONTACTS` not granted. When service start, an agenda change, the 24 h time and a network-available signal occur. Then the server receives zero requests to `/contacts/device-test-001/sync`, the fake source is never read, and no retry is scheduled (advancing 2 h sends nothing). | Every trigger; never an empty list for lack of permission. |
| TC-035 | FR-LOCCONTACTS-018, UC-005 | Integration | Given no permission at start, then the permission is granted at t=1 h without a restart. When time passes with no new reasons. Then nothing is sent until the next reason (an agenda change gives a sync after 10 s; or the service start / 24 h). | Granted later: next reason only. |
| TC-036 | FR-LOCCONTACTS-018, UC-004 (E1), UC-005 | Integration | Given a failing sync with a retry pending, then the permission is revoked during the wait. When the retry time arrives. Then the agenda is not read, nothing is sent to `/contacts/…/sync` and no further retry is scheduled. | Permission lost during backoff. |
| TC-037 | FR-LOCCONTACTS-019, UC-001, UC-005 | Integration | Given permission granted and the agenda has no contacts (and, in a second case, only contacts without valid numbers). When sync runs. Then the body is exactly `{"contacts":[]}`. | Empty agenda; only invalid entries. |
| TC-038 | FR-LOCCONTACTS-020, UC-007 | Integration | Given the fake agenda with `Ana Ejemplo` and `600 000 001`, a log capture for every level, and runs with success, `503`, connection refused, timeout, invalid numbers and a malformed policy. When all runs finish. Then no captured log line or exception message contains `Ana Ejemplo`, `600 000 001`, `+34600000001` or `+15555550101`. | Failure paths and error messages; every log level. |
| TC-039 | FR-LOCCONTACTS-021, UC-003, UC-007 | Integration | Given a sync with contacts that have recognisable names and numbers. When it finishes. Then everything in the preference/file storage written by the locator (keys and values, dumped) contains none of those names or numbers, and contains only the default region (`ES`/`US`) and the next-sync timing. | Dump of all storage; no cache of the photo. |
| TC-040 | FR-LOCCONTACTS-022, UC-004, UC-005, UC-007 | Integration | Given tracking, one-shot fix, offline queue upload and command connection running against fakes, while contact sync is (a) in flight, (b) failing with `503`, (c) without permission. When fixes are produced and commands arrive. Then positions are still delivered with the same count and content as without sync, one-shot fixes are answered, queued positions are flushed in order, the command connection stays open and the clock-kiosk behaviour is unchanged. | Each of the three sync states. |
| TC-041 | FR-LOCCONTACTS-022, UC-004, UC-007 | Integration | Given a failing contact sync (`503`) and offline mode. When the offline queue is inspected. Then it contains no item for the contacts sync, and after the retry succeeds the queue contents are unchanged. | Contact sync never queued. |
| TC-042 | FR-LOCCONTACTS-022, UC-007 | Unit | Given the contacts source throws (e.g. a security error or a null cursor). When a sync is attempted. Then the exception does not propagate to the location service: tracking continues and the sync is treated as a failure without leaking data (see TC-038). | Failure of the read does not take down the service. |
| TC-043 | FR-LOCCONTACTS-023, UC-006, UC-007 | Unit | Given the existing manifest test (FR-FGSERVICE-009) with the new allow-list. When it parses `AndroidManifest.xml`. Then `android.permission.READ_CONTACTS` is declared and accepted; the declared set equals the previous allowed set plus exactly `READ_CONTACTS`; `READ_CALL_LOG` and `WRITE_CONTACTS` are absent. | Exactly one addition. |
| TC-044 | FR-LOCCONTACTS-023, UC-007 | Unit | Given a manifest fixture declaring an extra permission outside the list (e.g. `READ_CALL_LOG`, `WRITE_CONTACTS`, `READ_SMS`). When the manifest test's check runs. Then it fails and names the permission. | Negative: unknown permission still fails. |
| TC-045 | FR-LOCCONTACTS-024, UC-006 | Unit (doc check) | Given `apps/locator/README.md`. When a test reads it. Then it contains a contacts-sync section that mentions: name and number only, E.164 and the policy default region, the three triggers (start, change with 10 s of calm, every 24 hours), retry (30 s doubling to 30 min), the behaviour without permission, a root command granting `READ_CONTACTS` (`pm grant com.jorge.locator android.permission.READ_CONTACTS`), and the three new manual-checklist items (contact with two numbers, deleted contact disappears, change without network sent when it returns). Example values are obviously fake. | Each required item asserted separately. |
| TC-046 | FR-LOCCONTACTS-001, FR-LOCCONTACTS-010, FR-LOCCONTACTS-011, FR-LOCCONTACTS-009, UC-001 | End-to-end flow (JVM, real HTTP) | Flow "new contact". Given permission granted, policy region `ES`, a running service. When the person adds `Ana Ejemplo` with `600 000 001` and `+1 555-555-0101`. Then 10 s later the server saw `GET /policies/device-test-001/call` then one `POST /contacts/device-test-001/sync` returning `200` with the whole agenda including `{Ana Ejemplo, +34600000001}` and `{Ana Ejemplo, +15555550101}`. | Whole-agenda snapshot, not a delta. |
| TC-047 | FR-LOCCONTACTS-013, FR-LOCCONTACTS-015, FR-LOCCONTACTS-016, FR-LOCCONTACTS-017, UC-004 | End-to-end flow (JVM, real HTTP) | Flow "no network". Given airplane mode (network signal down, server refusing). When the person deletes a contact. Then the first send fails, retries come at 30 s and 90 s with no success, and when the network signal returns a sync is sent immediately with the agenda without that contact and answered `200`; the next failure afterwards would wait 30 s again. | Delete while offline; resume on network. |
| TC-048 | FR-LOCCONTACTS-010, FR-LOCCONTACTS-012, UC-003 | End-to-end flow (JVM, real HTTP) | Flow "periodic". Given service start at t=0 (accepted), no agenda change. When 24 h pass. Then exactly two POSTs in total (start and +24 h), the second with the identical agenda; and a third at +48 h. | Repeated periodic cycles. |

## Coverage by requirement

| FR | Cases |
|---|---|
| FR-LOCCONTACTS-001 | TC-001, TC-046 |
| FR-LOCCONTACTS-002 | TC-002, TC-004 |
| FR-LOCCONTACTS-003 | TC-003, TC-004 |
| FR-LOCCONTACTS-004 | TC-005, TC-006, TC-007 |
| FR-LOCCONTACTS-005 | TC-008 |
| FR-LOCCONTACTS-006 | TC-009, TC-010 |
| FR-LOCCONTACTS-007 | TC-011, TC-012, TC-013 |
| FR-LOCCONTACTS-008 | TC-003, TC-004, TC-014 |
| FR-LOCCONTACTS-009 | TC-012, TC-015, TC-016, TC-017, TC-018, TC-046 |
| FR-LOCCONTACTS-010 | TC-019, TC-046, TC-048 |
| FR-LOCCONTACTS-011 | TC-020, TC-021, TC-046 |
| FR-LOCCONTACTS-012 | TC-022, TC-023, TC-024, TC-048 |
| FR-LOCCONTACTS-013 | TC-025, TC-047 |
| FR-LOCCONTACTS-014 | TC-021, TC-026, TC-027 |
| FR-LOCCONTACTS-015 | TC-023, TC-028, TC-029, TC-030, TC-033, TC-047 |
| FR-LOCCONTACTS-016 | TC-031, TC-047 |
| FR-LOCCONTACTS-017 | TC-032, TC-047 |
| FR-LOCCONTACTS-018 | TC-034, TC-035, TC-036 |
| FR-LOCCONTACTS-019 | TC-037 |
| FR-LOCCONTACTS-020 | TC-038 |
| FR-LOCCONTACTS-021 | TC-018, TC-024, TC-039 |
| FR-LOCCONTACTS-022 | TC-040, TC-041, TC-042 |
| FR-LOCCONTACTS-023 | TC-043, TC-044 |
| FR-LOCCONTACTS-024 | TC-045 |

## Coverage by use case

| UC | Cases |
|---|---|
| UC-LOCCONTACTS-001 | TC-001…TC-010, TC-020, TC-021, TC-025, TC-026, TC-037, TC-046 |
| UC-LOCCONTACTS-002 | TC-011…TC-018 |
| UC-LOCCONTACTS-003 | TC-019, TC-022, TC-023, TC-024, TC-027, TC-039, TC-048 |
| UC-LOCCONTACTS-004 | TC-025, TC-028…TC-033, TC-036, TC-040, TC-041, TC-047 |
| UC-LOCCONTACTS-005 | TC-034, TC-035, TC-036, TC-037, TC-040 |
| UC-LOCCONTACTS-006 | TC-043, TC-045 |
| UC-LOCCONTACTS-007 | TC-038, TC-039, TC-040, TC-041, TC-042, TC-043, TC-044 |
