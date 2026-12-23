# Feature path: página «Bloqueo» del panel (issue #130)

Starting data: the test device, enrolled with its example fingerprint when the server starts, without lock schedules,
without lock commands and without an open command connection. Fake values only. The verifier drives the panel the way
the lock page does: it opens the page and makes the same panel requests the page makes; the device side uses the
device API with the test device's example fingerprint.

What the page shows in the browser (labels, «(día siguiente)», policy status text, last-command text, links,
loading and error indicators, kept edits after a rejection) and the 10 s refresh while the tab is visible belong to
the panel browser tests. The stored ack time on a repeated ack belongs to the integration tests.

## 1. Open the lock page and save lock schedules

1. The panel person opens the device list. Each device entry links to its lock page; the map page of the test device
   links to it too.
2. The panel person opens the lock page of the test device. The page loads.
3. The page asks for the device's lock schedules. It receives an empty set.
4. The page asks for the lock state. It receives `state` `NORMAL`, `origin` and `since` empty, `desired` `NORMAL` and
   `last_command` empty.
5. The panel person saves one disabled schedule, Monday to Friday from 22:00 to 07:00. The save succeeds and returns
   that schedule, with its days in week order.
6. The page asks for the schedules again. It receives the same schedule.
7. The panel person saves a schedule with no days. The save is rejected with a text naming the problem; asking for
   the schedules still returns the schedule from step 5.

## 2. Manual lock confirmed by the device

1. The panel person presses «Bloquear ahora». The response is a `LOCK` with `reason` `manual` in `pending` (the
   device is not connected).
2. The page asks for the lock state. It receives `state` `NORMAL`, `desired` `LOCKED`, and `last_command` that `LOCK`,
   `manual`, `pending`, with its creation time and no ack time.
3. The device asks for its commands with its fingerprint, receives the `LOCK` and confirms it with `ok`.
4. The page asks for the lock state. It receives `state` `LOCKED`, `origin` `MANUAL`, `since` a moment ago, `desired`
   `LOCKED`, and `last_command` the same `LOCK` with `status` `ok` and an ack time a moment ago.

## 3. Manual unlock rejected by the device

1. The panel person presses «Desbloquear ahora». The response is an `UNLOCK` with `reason` `manual`.
2. The page asks for the lock state. It receives `state` `LOCKED`, `desired` `NORMAL` and `last_command` that
   `UNLOCK` without ack time.
3. The device asks for its commands, receives the `UNLOCK` and confirms it with `error`.
4. The page asks for the lock state. It receives `state` still `LOCKED`, `desired` `NORMAL`, and `last_command` the
   `UNLOCK` with `status` `error` and an ack time a moment ago.
