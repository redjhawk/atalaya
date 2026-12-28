# Locked test problem

Test: `AlertOfflineTest` › `TC-064 results kept while the server is down are sent once after a restart`
(`apps/locator/app/src/test/java/com/jorge/locator/alerts/AlertOfflineTest.kt`, lines 147-169).

## Problem

The test makes "the server down" with a `postDefault` that alternates `status(500)` and
`MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AT_START)`, and expects every one of those posts to be kept
for later.

`DISCONNECT_AT_START` only works through `Dispatcher.peek()`, when a connection is accepted. Returned from
`dispatch()` (as `AlertsServer.dispatch` does), MockWebServer 4.12 ignores it and writes the response as is: a plain
`200 OK` with an empty body. A diagnostic run of the same steps showed it: the `sms +34600000000` and `call
+34600000000` posts answered this way left the store at once, as a `200` must.

The client cannot tell that answer apart from `status(200)`, which `AlertContractTest` › `TC-081 a 200 with the
contract's response, extra or missing fields removes the result` requires to remove the result (contract §2: "The
locator treats `200` as stored"). No implementation passes both tests.

Observed: `([call +33600000000], 2)`; expected `([call +33600000000, call +34600000000, sms +33600000000,
sms +34600000000], 2)`.

## Fix

Use a policy that really fails the request when it comes from `dispatch()`, as `TC-081` does: replace
`SocketPolicy.DISCONNECT_AT_START` with `SocketPolicy.DISCONNECT_AFTER_REQUEST` in line 153 of `AlertOfflineTest.kt`
(or with `status(503, "database unavailable\n")`). Every other test of the suite passes with the current
implementation, and `assembleDebug` and `lintDebug` pass.
