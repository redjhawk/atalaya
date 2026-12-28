# No feature path

This change is confined to the agent (`agent/`, the Magisk module): it assigns the call-screening role to the locator
on the device. It adds nothing to the server, the only system the verify stage can drive. Its behaviour is covered by
the behaviour tests in `agent/tests/run.sh` (fake `cmd role`) and by the manual checklist in `agent/README.md`
(FR-AGENTROLE-010).
