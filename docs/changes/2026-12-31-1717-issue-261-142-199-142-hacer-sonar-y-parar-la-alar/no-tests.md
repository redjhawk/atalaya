# No failing tests for this change

This change adds no agent behaviour. `docs/specifications/anti-theft-alarm/technical.md` says the Magisk agent is not
affected. No `FR-ALARM-*` or `UC-ALARM-*` requirement asks the agent for anything, and `testcases.md` says the same:
"this change adds **no agent behaviour**". TC-101 to TC-107 only check that the boundaries the contract relies on still
hold (no network, no capture or sound, no alarm/volume/key calls, the same eight permissions, alarm screens still
allowed under the kiosk, the README boundaries, fake data only).

These guards are in `agent/tests/run.sh` and already pass on the base branch, as they should. No implementation can
turn them from red to green, because there is nothing to implement. The red gate cannot apply to this change.
