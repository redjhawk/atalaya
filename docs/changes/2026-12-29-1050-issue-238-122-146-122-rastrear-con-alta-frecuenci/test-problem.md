# Locked test problem

Test: `server/tests/anti_theft_notice.rs::tc_012_a_pending_notice_arrives_when_the_connection_opens` (TC-012).

The test is flaky. It passes when run alone and failed once in the full suite:

```
assertion `left == right` failed
  left: (Some((Number(1), String("ANTI_THEFT_CHANGED"))), 0)
 right: (Some((Number(1), String("ANTI_THEFT_CHANGED"))), 1)
```

Cause: the command connection marks a command `sent` only after its message has been written
(`server/src/command_connection.rs::try_send_command`: `UPDATE … SET status = 'sent'`, then `socket.send`, then
`tx.commit()`). That ordering is the existing FR-WS rule: if the write fails, the transaction rolls back and the command
stays `pending`. On the handshake path (`flush_pending`) no caller waits for that commit. So the client can receive the
message before the server commits `sent`. The test reads `notices_in(&env, DEV_A, "sent")` straight after
`recv_command`, without waiting, so it sometimes still sees the command as `pending`.

TC-011 avoids this because `Connections::deliver` waits for the commit before the panel's activate answers. The ack test
of TC-011 already waits with `eventually`.

Fix (test side): wait for the status, as the other connection tests do, e.g.
`eventually(|| async { notices_in(&env, DEV_A, "sent").await.len() == 1 }).await`. Everything else in the change stays
as it is.

Implementation state: everything else is done. All other new tests and the rest of the suite pass, and clippy and fmt
are clean.
