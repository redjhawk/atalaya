# Locked tests that contradict TS-ATTRACK-005

Blocking findings R3-01/R3-02 require, as TS-ATTRACK-005 on main says, that `Listener.onOpen` queries the anti-theft
state after `acks.flush` and `acks.pending(...)?.forEach { execute(...) }`. With that order (now in
`CommandChannel.kt`), two locked tests fail:

- `AntiTheftContractTest.kt` › `AntiTheftTrackingContractTest` › `TC-075 the inactive example with a null ends_at is
  valid, leaves the mode and is acked ok` (assertion at line 305).
- `AntiTheftContractTest.kt` › `AntiTheftTrackingContractTest` › `TC-076 every answer outside the contract is a failed
  query, acked error, the state unchanged` (assertion at line 343).

Why: both tests rely on `AntiTheftChannelRig.connected()` returning only after the open query is finished. It only
waits for the `GET /commands/pending` request (`api.commands.pendingRequests.poll`). That guarantee holds only when the
open query runs, and is awaited, before `acks.pending`, which is the order the reviewers rejected. With the specified
order, the open query is still in flight when `connected()` returns:

1. `d.api.nextQuery()` returns as soon as the request is recorded. `AntiTheftTrackingApi.dispatch` adds to
   `statusRequests` before it polls `statusAnswers`.
2. The test then adds its answer (`INACTIVE_EXAMPLE` or a wrong answer) to `statusAnswers`. The open query, which
   should get the `fallback` (`ACTIVE_EXAMPLE`), can take that answer instead. `before`/`saved` are also read before
   the open query has saved its state.

Fix needed in the tests: after `connected()` and `nextQuery()`, wait until the open query has finished (for example
`waitFor { d.antiTheft.known == activeExample && d.savedBytes() != null }`) before queueing the next answer. Or
`connected()` can wait for the status query and its result, not only the pending request.
