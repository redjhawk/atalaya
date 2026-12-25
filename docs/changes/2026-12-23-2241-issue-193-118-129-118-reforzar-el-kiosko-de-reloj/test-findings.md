# Blocking review findings about the tests (round 2)

## R2-01 [standards] `agent/module/lib/kiosk.sh:224`

AGENTS.md rule 3 and factory-testing-rules: the new `restoring` branch, which fixes blocking finding R1-01, has no test. agent/tests/run.sh never references a partial restore followed by a LOCKED tick. Add a test where the home or bar undo fails, then run a tick and assert that the candidates are re-suspended (calls to pm suspend). Do not assert on the marker file.

Triage: The `restoring` branch in kiosk_tick (agent/module/lib/kiosk.sh:224-228), which fixes blocking finding R1-01, is not exercised: TC-034 in agent/tests/run.sh only retries NORMAL after a failed unsuspend and never returns to LOCKED after a partial restore, so the re-suspension of candidates is unproven.

