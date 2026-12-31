# Test cases: alarm from the panel, component `agent` (issue #261, part of #199)

## Scope of this component's part

The parent catalogue (`docs/changes/2026-12-31-0827-issue-199-142-hacer-sonar-y-parar-la-alarma-desde/testcases.md`,
TC-001..054) has no case for the agent. `docs/specifications/anti-theft-alarm/technical.md` says the Magisk agent is
**not affected** and `contract.md` leaves the siren and the device side to the next use case of #142. No `FR-ALARM-*` or
`UC-ALARM-*` requirement asks the agent for behaviour. So this change adds **no agent behaviour**, and the cases below
only prove that the boundaries the contract relies on still hold. The module never talks to the network, so it does not
produce or parse the contract's JSON. It needs no new Android command, so no new fake.

All cases are level "integration" in the sense of `agent/tests/run.sh`: the real scripts, fake Android commands in
`PATH` that record calls in `$WORK/calls`. Numbers start at TC-101 so they never clash with the parent's. All values are
fake (`dev-a`, `fp-a`, `1700000000000`). The "Covers" column lists the parent IDs the case supports.

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-101 | FR-ALARM-033, contract | integration | **Contract.** Given the module scripts (`service.sh`, `lib/*.sh`, `customize.sh`). When the existing network check runs over them. Then it finds no network command or URL, in particular none of the contract's routes (`/commands/`, `/anti-theft-alarm/`, `/ack`, `/reports`), so the agent neither fetches `SOUND_ALARM`/`STOP_ALARM` nor posts a report. | Existing network check unchanged and still green; a planted `curl http://x/anti-theft-alarm/dev-a/reports` fails it. |
| TC-102 | FR-ALARM-033, contract | integration | **Contract.** Given the same scripts. When the existing capture check runs. Then it reports nothing: no camera, microphone, screen, message or `sound`/`siren` capture or playback command. | Planted `audio`, `record` still fail it. |
| TC-103 | FR-ALARM-033, contract | integration | **Contract.** Given a fake `am`, `pm`, `cmd`, `settings`, `dumpsys`. When one full watchdog cycle runs (locator present, permissions granted, kiosk applied or restored). Then `$WORK/calls` has no `SOUND_ALARM`, `STOP_ALARM`, `ringtone`, `media`, `audio`, `cmd media_session`, `settings put system volume*` or `input keyevent` for volume/power keys. | Repeated cycles; locator removed and reinstalled. |
| TC-104 | contract | integration | **Contract.** Given the locator declares only some of the eight permissions in `LOCATOR_PERMISSIONS`. When the cycle runs. Then `pm grant` is called only for the declared ones among the eight already listed, and no permission is added for the alarm (the contract needs none). | Fallback "all eight" when `dumpsys` gives nothing; permission revoked is re-granted. |
| TC-105 | FR-ALARM-033 | integration | Given the kiosk is applied. When the cycle runs and the foreground is the alarm screen of the clock app. Then the existing "alarm screen stays allowed" behaviour holds: the agent does not close or replace it (same assertions as the current kiosk foreground cases). | Alarm, emergency dialer and incoming call all still allowed. |
| TC-106 | contract | integration | **Contract.** Given `agent/README.md`. When a test reads it. Then it still states that the module never talks to the network and never touches an alarm, the volume or power keys, and lists exactly eight locator permissions. | Presence of each statement; no mention of `SOUND_ALARM`. |
| TC-107 | none (hygiene) | integration | Given the files of this change under `agent/`. When the fake-data scan runs. Then no real-looking fingerprint, hostname, token or coordinates appear. | Existing scope and secrets checks stay green. |

## Contract examples and the agent

Each example of `contract.md` is either a server answer or a device request. The agent is neither: the locator app
sends the acks and reports in the next use case of #142. TC-101 to TC-103 are the contract tests of this side: the agent
must not issue the example requests (`GET /commands/dev-a`, `POST /commands/dev-a/ack`,
`POST /anti-theft-alarm/dev-a/reports`) nor parse their answers. When the siren use case needs the agent (for example
a permission), it will bring its own contract change and test cases.

## Coverage

No `FR-` or `UC-` ID is assigned to the agent, so none is left uncovered. The five commands of the gate (shellcheck,
`sh agent/tests/run.sh`, `busybox sh agent/tests/run.sh`) must stay green: TC-101 to TC-107 are cases of the existing
suite that the implementer runs unchanged, plus the planted-line variants where marked.
