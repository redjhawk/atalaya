# Issue #98 [#83] Tracker: arrancar el reconocimiento de actividad cuando el permiso llega después

Part of #83

**Problem**
- `Tracker.start()` (`apps/locator/.../tracking/Tracker.kt`) starts activity recognition only if `ACTIVITY_RECOGNITION` is already granted at that moment.
- `start()` does nothing when tracking is already on.
- So if the service starts **before** the permission is granted, recognition never starts. That happens on the first install of a locator that declares it, while the agent hasn't granted it yet (≤ 5 min), or with agent < 0.2.0.
- The tracker then stays in `MOVING` for good, with an active request every 2 min even when the phone is still. It works, but without the battery saving from #79, until the service restarts.

**Work**
- When the permission becomes granted with tracking already running, start recognition. For example, check it on each command or reading of the service, or on the agent's start intent, which is already delivered every cycle when the locator is not running.
- Add a test: tracking started without the permission, the permission granted later, and the next `STILL` closes the active request.

**If left as is**
- On the reference device, until agent 0.2.0 is installed or the locator restarts after the grant, tracking consumes as if the phone were always moving. That defeats Q8 of #79 (battery measurement) and FR «parado = sin peticiones activas».

**Depends on**
- nada


## Comments by trusted authors

### redjhawk at 2026-12-03T16:44:25Z

Merge conflict resolved on the branch (commit 3cbe253): kept both sides in the docs (hybrid accuracy / low battery from main, late grant from #98) and both comment blocks plus `FakeBatteryMonitor` in `Fakes.kt`. Resume.

