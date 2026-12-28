# Locked test needs behaviour the specification does not state

Test: `AntiTheftContractTest` › `TC-078 the HTTP list example is queried and acked by POST, each command by its type, once per id`
(`apps/locator/app/src/test/java/com/jorge/locator/antitheft/AntiTheftContractTest.kt:186`).

Blocking finding R1-01 asked for the technical.md edit of round 0 to be reverted, and that is done. The code now
follows the specification as written:

- TS-ATTRACK-005, row (3): `Listener.onOpen` calls `antiTheft?.statusChanged()` after `acks.flush` and before
  `acks.pending`. This row was already in the red commit and was not edited.
- The pending commands of the HTTP list go through `execute(...)` as before (#32). Each one is launched in parallel.

With that code, 692 of 693 tests pass. TC-078 fails:

```
expected: [[{"id":8,"status":"ok"}, {"id":9,"status":"ok"}], AntiTheftState(active=true, endsAt=1800003600000), {"id":8,"status":"ok"}, 1]
but was:  [[{"id":8,"status":"ok"}, null] ...
```

The ack of command 9 (`REQUEST_LOCATION`) never reaches `POST /commands/.../ack`: it runs in parallel with command 8
while the connection is still open, so it is acked over the connection. The test only passes when the pending commands
run in list order, each carried out and acked before the next one starts. Then command 9 runs after the connection
drops and is acked by HTTP. That is the round 0 change from `execute` to a sequential `carryOutAndAck`, and R1-01
rejected it because the specification never says it.

Either the test or the specification must change, and the code stage can change neither:

- The specification stage adds the rule "pending commands of the list run in list order, one after the other"
  (CommandChannel section and TS-ATTRACK-005). The round 0 implementation then fits as it was. Or
- The test stops depending on whether command 9 is acked over the connection or over HTTP. For example, it could
  accept the ack of 9 on either path.
