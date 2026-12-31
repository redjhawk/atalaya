# Test cases — #265 (agent part of #204)

Scope: the contract (`docs/specifications/device-info/contract.md`) says the `agent` module takes no part in
`REQUEST_DEVICE_INFO`: it never talks to the network, receives no command and sends no reply. The technical
specification (`docs/specifications/device-info/technical.md`) lists the Magisk agent as "not affected". No
`FR-`/`UC-` requirement of the change is implemented in `agent/`, so the contract examples (command delivery, reply
POST, panel routes) have no consumer or provider in this component, and no contract test applies here: they belong to
`server` (provider) and `locator` (consumer, next use case of #143).

What this component must still prove is that the change does not cross its boundary. Level: integration through
`agent/tests/run.sh` (the scripts are run with fake Android commands in PATH; no device).

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-001 | Contract: agent takes no part (contract.md, intro) | Integration (`agent/tests/run.sh`) | Given the module as shipped after this change. When the repository scan of `agent/module` for network commands and URLs runs (the existing "module never talks to the network" check). Then it reports no hit (empty output). | A device-information reply must not be sent from the module: no `curl`, `wget`, `nc`, URL or the route `/device-info/` appears in any script or `.prop`. |
| TC-002 | Contract: agent takes no part; SCOPE.md (no covert capture) | Integration (`agent/tests/run.sh`) | Given the module as shipped. When the capture scan runs (the existing "module never captures" check). Then it reports no hit. | Gathering IMEI/ICCID/SIM number must not be added to the module as a side effect: no script runs `service call iphonesubinfo`, `getprop` of SIM/IMEI identifiers or `dumpsys telephony.registry` (grep of `agent/module` finds none). |
| TC-003 | Contract: command not handled by the agent | Integration (`agent/tests/run.sh`) | Given the module as shipped. When `agent/module` is searched for `REQUEST_DEVICE_INFO` and `request_id`. Then there are no matches. | Other command types already handled by the module keep their existing tests unchanged. |
| TC-004 | Non-regression | Integration | When the full suite runs under `sh` and under `busybox sh`, and shellcheck with `-s sh` runs on the scripts. Then every existing check passes and shellcheck reports nothing. | Both shells. |

No test code is needed beyond what exists if the implementation changes nothing in `agent/`; TC-003 and the
IMEI/SIM part of TC-002 are the only new assertions, to be added to `agent/tests/run.sh`.
