# Blocking review findings about the tests (round 1)

## R1-01 [spec] `agent/tests/support.inc:17`

Decision rule 2 ("un error de la herramienta nunca da el check por bueno") and rule 1 are now enforced by logic in agent/tests/support.inc (scan, network_hits, capture_hits, use_fakes_as_functions). That file does not match the locked test-file regex `^agent/tests/.*\.sh$`, so after the tests stage it can be changed freely: a later implementation round could weaken scan() (e.g. treat exit 2 as clean) while run.sh stays locked and green, since TC-017/018/019 only exercise these helpers. Suggested fix: rename it to agent/tests/support.sh (or inline the helpers in run.sh) so the scope-check logic is locked with the tests.

Triage: agent/tests/support.inc holds scan/network_hits/capture_hits, the decision logic of the scope checks, and does not match the locked regex ^agent/tests/.*\.sh$, so the developer can weaken it while run.sh stays green. Test logic must sit in a locked file.

