# Issue #100 [#83] Locator: el rastreo no se detiene si el móvil ya estaba quieto al arrancar

Part of #83

**Problem (seen on the reference device, 2026-12-03)**
- The tracker starts in `MOVING`, with its active request every 2 min / 50 m. It closes the request only when activity recognition reports `STILL`.
- The Activity Transition API (Play services) only reports **transitions**. The first activity it detects after registration is its starting point and produces no event.
- On the device:
  - the locator registered at 00:47:44;
  - Play services detected `STILL` (confidence 100) at about 00:48;
  - the locator never received an `ACTIVITY_TRANSITION` broadcast (none in `dumpsys activity broadcasts history`);
  - the 2-minute `BALANCED_POWER_ACCURACY` request stayed open for 30+ min with the phone on a table.
- So after every start of the service (boot, update, kill), a phone that is already still keeps an active request until it moves and stops again. «Parado = sin peticiones activas» (#83) does not hold, and it wastes the battery saving of #79.

A second finding from the same check:
- The fused request uses the `LocationRequest.Builder` default `waitForAccurateLocation`; the device's dump shows `waitForAccurateLocation`.
- With it, Play services switched the GPS on (`gps provider request HIGH_ACCURACY` for the locator) when the moving request opened.
- Tracking must never use GPS (#83, «Tracking never asks for high accuracy»).

**Work**
1. Stopping must not depend on a first `STILL` event. Two ways, not exclusive:
   - **No-movement timeout:** in `MOVING`, if no point at ≥ 50 m from the last one has been stored for 10 min, handle it as `STILL`: stop point and settle. Movement resumes with the next transition that leaves `STILL`, or a passive reading at ≥ 50 m from the last point.
   - **Initial state:** at start, read the current activity once (for example with a one-off `requestActivityUpdates` result) and treat `STILL` as entering it.
2. Set `setWaitForAccurateLocation(false)` on the fused tracking request.
3. Tests with the fake activity recognition:
   - started already still and never notified → within 10 min no active request remains;
   - after that, a transition that leaves `STILL` → the moving request opens again;
   - the fused request is built without `waitForAccurateLocation` (or an equivalent observable check).

**If left as is**
- On the reference device, tracking keeps an active location request (with a GPS start-up each time it opens) whenever the phone was still when the service started, which is most of the time.
- The battery measurement (#89) would measure this bug, not the design of #79.

**Depends on**
- nada


## Comments by trusted authors

