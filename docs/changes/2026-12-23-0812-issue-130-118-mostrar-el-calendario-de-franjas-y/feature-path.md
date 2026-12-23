# Feature path: sección de bloqueo del panel (issue #130)

Provisional: depends on the open questions in `questions.md` (where the lock section lives, what the last ack shows,
applied/pending, automatic refresh). This journey will be completed once they are answered.

Starting data: the test device, enrolled with its example fingerprint when the server starts, without lock schedules,
without pending commands and without an open command connection. Fake values only. The verifier drives the panel the
way the lock section does: it opens the section's page and makes the same panel requests the page makes.

What the page shows in the browser (labels, «(día siguiente)», loading and error indicators, kept edits after a
rejection) belongs to the panel browser tests.

## 1. See and save lock schedules

1. The panel person opens the lock section of the test device. The page loads.
2. The section asks for the device's lock schedules. It receives an empty set.
3. The section asks for the lock state. It receives `state` `NORMAL`, `origin` and `since` empty and `desired`
   `NORMAL`.
4. The panel person saves one disabled schedule, Monday to Friday from 22:00 to 07:00. The save succeeds and returns
   that schedule, with its days in week order.
5. The section asks for the schedules again. It receives the same schedule.
6. The panel person saves a schedule with no days. The save is rejected with a text naming the problem; asking for
   the schedules still returns the schedule from step 4.

## 2. Manual lock

1. The panel person presses «Bloquear ahora». The response is a `LOCK` with `reason` `manual` in `pending` (the
   device is not connected).
2. The section asks for the lock state. It receives `state` `NORMAL` and `desired` `LOCKED`.
3. The device asks for its commands with its fingerprint and confirms the `LOCK` with `ok`.
4. The section asks for the lock state. It receives `state` `LOCKED`, `origin` `MANUAL`, `since` a moment ago and
   `desired` `LOCKED`.
5. The panel person presses «Desbloquear ahora». The response is an `UNLOCK` with `reason` `manual`; the lock state
   now has `desired` `NORMAL` and still `state` `LOCKED`.
