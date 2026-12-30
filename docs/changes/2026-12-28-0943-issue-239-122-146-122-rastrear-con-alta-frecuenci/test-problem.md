# Locked tests contradict TS-ATTRACK-005

TS-ATTRACK-005 (main version, restored as blocking finding R2-01 asks) says that `Listener.onOpen` queries the anti-theft state "after `acks.flush` and `acks.pending`". With `CommandChannel.onOpen` following that order, two locked tests in `apps/locator/app/src/test/java/com/jorge/locator/antitheft/AntiTheftContractTest.kt` (class `AntiTheftTrackingContractTest`) fail:

- `TC-075 the inactive example with a null ends_at is valid, leaves the mode and is acked ok`: expected `before == AntiTheftState(true, 1800003600000)`, got `AntiTheftState(false, null)`.
- `TC-076 every answer outside the contract is a failed query, acked error, the state unchanged`: fails for all nine answers.

Why: the tests need the query of the connection open to have finished when `AntiTheftChannelRig.connected()` returns. `connected()` returns as soon as the `GET` of pending commands arrives (`api.commands.pendingRequests.poll`), and `d.api.nextQuery()` returns when the status request arrives, not when its answer has been applied. That holds only when the query runs *before* `acks.pending`. The rig's `pendingOverHttp` says the same thing ("The query of the connection open passes; the query of the pending notice is held", `holdStatusAnswers(skip = 1)`): the open query has to come before the pending commands run.

So the locked tests specify "after `acks.flush`, before `acks.pending`", and the technical specification specifies "after `acks.flush` and `acks.pending`". One of them has to change. Either the technical-specification stage adopts the earlier order (the round-1 code order: the known state is fresh before pending commands run), or the tests stage makes the rig wait for the open query's answer to be applied (for example, wait until `antiTheft.known` changes or until `refresh()` returns) before it sends the notice.

The code currently follows the specified order (query after `acks.pending(...)?.forEach { execute(...) }`) and the TS-ATTRACK-005 row is restored to its main version.
