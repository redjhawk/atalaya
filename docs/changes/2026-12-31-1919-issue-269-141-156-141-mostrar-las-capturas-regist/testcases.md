# Test cases — #156 capturas del modo antirrobo en el panel, component `agent`

The technical specification (`docs/specifications/burst-panel/technical.md`) and the contract
(`docs/specifications/burst-panel/contract.md`) state that the `agent` component is **not affected**: the module never
talks to the network, never captures, and does not consume the burst-panel routes. This change therefore adds no
requirement (`FR-`) or use case (`UC-`) for the agent, and no behaviour to the module. The cases below are guards that
prove the module stays unaffected. They run in `agent/tests/run.sh` (shell, fake Android commands in `PATH`, no device)
at unit level; the module scripts are the unit. Expected values are literals.

Component part numbered from `TC-001`; the IDs here are local to this component part.

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-001 contract | contract `GET /anti-theft/{device}/bursts`, `GET /anti-theft/{device}/bursts/{burst}/{file}`, `GET /anti-theft-captures/{device}` (none consumed) | unit | Given the module scripts `agent/module/*.sh` and `agent/module/lib/*.sh`. When searched for the contract's route fragments `anti-theft`, `bursts`, `front_photo`, `back_photo`, `captures`. Then there are no matches: the agent neither serves nor fetches the contract routes. | Nested lib scripts included; non-script files (README) excluded. |
| TC-002 contract | contract (no network, no listener) | unit | Given the module. When the existing network check (`network_hits`) runs over `agent/module`. Then its output is empty (no `curl`, `wget`, `nc`, `http://`, `https://`, `8081`, `8080`). | A planted `curl` in a nested lib script still fails the check (existing mutation cases keep passing). |
| TC-003 | SCOPE (no capture) | unit | Given the module. When the existing capture check (`capture_hits`) runs over `agent/module`. Then its output is empty: no `screencap`, `screenrecord`, camera, audio, record or message-store reads. | Shows that displaying captures in the panel adds no capture command to the agent. |
| TC-004 | FR-AGENTPERM (permissions unchanged) | unit | Given a fake locator declaring all its permissions. When the permission grant runs. Then the recorded `pm grant` calls in `$WORK/calls` are exactly the eight permissions already granted before this change, no more, no fewer. | Revoked permission is regranted; permission the installed locator does not declare is skipped. |
| TC-005 | whole agent suite | unit | When `sh agent/tests/run.sh` runs under dash and `busybox sh agent/tests/run.sh`, and `shellcheck -x -s sh` over the scripts. Then all existing checks pass with zero failures and no new fake Android command was needed. | Both shells; shellcheck clean. |
