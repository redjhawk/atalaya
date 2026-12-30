# Blocking review findings (round 2)

## R2-01 [spec] `docs/specifications/locator-anti-theft-tracking/technical.md:38`

R1-01 is only partly fixed. Triage asked the code stage to revert its edit of technical.md (TS-ATTRACK-005 and the CommandChannel section). Round 2 reverted the CommandChannel section and the sequential `carryOutAndAck`, but the TS-ATTRACK-005 row is still rewritten in the PR diff. The original row says the query runs in `Listener.onOpen` "after `acks.flush` and `acks.pending`", and the rewrite says "after `acks.flush` and before `acks.pending`". The two sections of the same file now disagree too: the restored CommandChannel section still says the query comes after the pending `forEach`. The code (CommandChannel.kt onOpen) calls `antiTheftStatus?.statusChanged()` before `acks.pending`. That matches the edited row, not the specified one. Fix: restore the TS-ATTRACK-005 row to its main version, which is outside the editable paths. Then make the code follow it by moving the query after `acks.pending(...)?.forEach { execute(...) }`. If the earlier order really is needed, send the change back to the technical-specification stage.

Triage: Verified: the PR diff still rewrites the TS-ATTRACK-005 row of technical.md (outside the code stage's editable paths) from 'after acks.flush and acks.pending' to 'before acks.pending', and the code follows the edited order. The specified order is the main version; the code must match it and the spec edit must be reverted.

