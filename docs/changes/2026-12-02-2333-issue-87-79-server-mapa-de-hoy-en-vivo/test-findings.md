# Blocking review findings about the tests (round 1)

## R1-01 [spec] `server/tests/refresh_browser.rs:396`

TC-149 (FR-LIVEMAP-013) says: "The existing «Actualizar ahora» cases TC-040 to TC-051 (`refresh_browser.rs`) keep passing unchanged." The diff changes them: `failed_request` (TC-044/TC-050 helpers) and `failing_checks` now hold the periodic poll with `browser.route(POLL_PATH, Rule::Hold)`. With the poll held, these cases no longer prove that the refresh wait works as before beside a running poll; they would pass even if a poll answer interfered with the map or the refresh indicator while the wait is in progress. Suggested fix: either keep these cases unchanged and make them pass beside the live poll (e.g. assert on the refresh indicator and on the fix the wait selects, which a poll answer showing the same fix does not contradict), or change TC-149 in testcases.md to say the cases are adapted and add a case where the poll answers (not held) during a failed/recovering refresh wait.

Triage: TC-149 (testcases.md:64) requires TC-040 to TC-051 to pass unchanged beside the poll, but the diff adds `browser.route(POLL_PATH, Rule::Hold)` to `failed_request` (refresh_browser.rs:396), so TC-044/TC-045-style cases no longer prove the refresh wait works with the poll running (FR-LIVEMAP-013).

## R1-02 [spec] `server/tests/refresh_browser.rs:675`

Same as the finding on line 396 for `failing_checks` (TC-050): TC-149 requires TC-040 to TC-051 to pass unchanged, but the helper now holds the periodic poll, so TC-050 no longer exercises the refresh wait's checks with the poll running (FR-LIVEMAP-013: "La espera del fix nuevo de «Actualizar ahora» funciona igual que antes ... La consulta periódica no cambia su indicador"). Suggested fix: as above, run the case without holding the poll, or record the adaptation in TC-149 and cover the unheld interaction in a new case.

Triage: Same defect in `failing_checks` (refresh_browser.rs:675): holding the poll means TC-050 no longer checks that the poll leaves the refresh indicator and wait unchanged, as FR-LIVEMAP-013 and TC-149 require.

