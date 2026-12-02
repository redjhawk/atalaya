# Test cases: the locator's permissions granted by the agent (#82)

Specification: `docs/specifications/agent-permissions/functional.md`. Use case: `UC-AGENTPERM-001`.

Fixtures: `agent/tests/run.sh` fakes `pm`, `am`, `pidof`, `getprop` and `dumpsys`. The fake `dumpsys package`
prints the reference device's layout (declared, requested, install and runtime sections) for a given set of
declared and granted permissions. «The five» are `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`,
`ACCESS_BACKGROUND_LOCATION`, `POST_NOTIFICATIONS` and `ACTIVITY_RECOGNITION`; «the four» are the first four.

| TC | FR | Level | Given / When / Then | Test (`agent/tests/run.sh`) |
| --- | --- | --- | --- | --- |
| TC-001 | FR-AGENTPERM-001 | Unit (shell) | Given the locator installed and declaring the five, when the first cycle runs, then `pm grant` runs once for each, `ACTIVITY_RECOGNITION` included. | «first cycle grants the five permissions», «activity recognition is one of them (#82)» |
| TC-002 | FR-AGENTPERM-001 | Unit (shell) | Given a new APK path since the last cycle, when the cycle runs, then the five are granted again. | «an updated locator gets its permissions again» |
| TC-003 | FR-AGENTPERM-002 | Unit (shell) | Given the five declared and `ACCESS_BACKGROUND_LOCATION` revoked, when the cycle runs, then the five are granted. | «a revoked permission is granted again on the next cycle» |
| TC-004 | FR-AGENTPERM-002 | Unit (shell) | Given the five declared and `ACTIVITY_RECOGNITION` revoked, when the cycle runs, then it is granted. | «a revoked activity recognition is granted again (#82)» |
| TC-005 | FR-AGENTPERM-003 | Unit (shell) | Given a locator that declares only the four, when the first cycle runs, then the four are granted, not `ACTIVITY_RECOGNITION`, and the log has no «grant failed». | «a permission the locator does not declare is not granted», «and no grant fails» |
| TC-006 | FR-AGENTPERM-003 | Unit (shell) | Given a locator that declares and has the four, same APK and running, when the cycle runs, then no `pm grant` and nothing is logged. | «an undeclared permission does not count as missing» |
| TC-007 | FR-AGENTPERM-004 | Unit (shell) | Given `dumpsys package` prints nothing, when the cycle runs, then the five are granted. | «unreadable permission state counts as missing: every permission is granted» |
| TC-008 | FR-AGENTPERM-003 | Device (manual) | Given the reference device with today's locator, which does not declare `ACTIVITY_RECOGNITION`, when `wanted_permissions` reads the real `dumpsys package` under mksh, then it returns the four and none is missing; with an empty state it returns the five. | Run on the device during development (see the PR). |
| TC-009 | FR-AGENTPERM-005 | Review | `agent/README.md` lists the five permissions and the rule for undeclared ones. | Review of the PR. |
