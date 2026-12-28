# Test problem: `AntiTheftContractTest` TC-078 and TC-079

All other tests of the suite pass (691 of 693) with the implementation in this branch. The two failing tests cannot
pass with any implementation.

## 1. `deliveredAgain` can never count a new query (TC-078 and TC-079)

`deliveredAgain()` calls `settleQueries()` after receiving the message. `settleQueries()` polls
`api.statusRequests` (via `nextQuery(300)`) until it is empty, so it removes every query that arrived, including the
query of the reconnection (FR-ATTRACK-025, TC-032). It then returns `api.statusRequests.size`, which is therefore
always `0`. The tests expect `before + 1` (TC-078) and `queries - before == 1` (TC-079), with `before` also read
right after a `settleQueries()`, i.e. `0`. Observed: `0` in every run.

Fix: count the queries drained (e.g. make `settleQueries()` return how many it polled and add them), or read
`statusRequests.size` without draining.

## 2. TC-078/079 and TC-075/076 require opposite orders of the connection-open query

- TC-075 and TC-076 read `antiTheft.known` and `savedBytes()` right after `connected()` + `nextQuery()`, and only
  then queue the next answer. That is race-free only when the open query has fully completed before the client asks
  `GET /commands/{device}` (what `connected()` waits for). With the query after the pending list (the order the
  technical specification named), these two tests fail: `known` is still `NONE`, and the open query takes the
  answer meant for the notice.
- TC-078 and TC-079 (`pendingOverHttp`) hold the *first* status answer and expect `connected()` (which waits for
  `GET /commands`) to return while it is held, and both pending commands to be acked over HTTP. With the query before
  the pending list, `connected()` blocks on the held answer until the 5 s gate times out, the pending commands then run
  while the socket is still open, and `REQUEST_LOCATION` (id 9) is acked over the connection: `nextAck()` gives `null`.

The implementation uses flush → anti-theft query → pending list (TC-075/076 pass). `pendingOverHttp` should hold the
query of the pending `ANTI_THEFT_CHANGED` instead of the first one (e.g. let the open query through, then hold), or
not wait for `GET /commands` while the open query is held.
