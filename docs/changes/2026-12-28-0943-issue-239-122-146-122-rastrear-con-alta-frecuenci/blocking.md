# Blocking review findings (round 3)

## R3-01 [spec] `docs/specifications/locator-anti-theft-tracking/technical.md:38`

Blocking finding R2-01 is still not fixed. Triage R2-01 said: 'Restore the TS-ATTRACK-005 row ... to its main version, and in CommandChannel.kt Listener.onOpen move the anti-theft query after `acks.pending(...)?.forEach { execute(...) }`.' Since 3ff223b, the commits changed no code under apps/. They rewrote the specification again. The row now says 'after acks.flush and before acks.pending, calls antiTheft?.refresh() and waits for it', and the CommandChannel.kt section was edited the same way. On main the row says 'after acks.flush and acks.pending'. So the PR still changes the fixed technical specification so that it matches the code, which is outside the paths the code stage may edit. Fix: revert both edits in technical.md (git show main:docs/specifications/locator-anti-theft-tracking/technical.md), and in CommandChannel.kt onOpen call antiTheftStatus?.statusChanged() after the acks.pending(...)?.forEach { execute(...) } loop.

Triage: git diff main shows the PR rewrites TS-ATTRACK-005 and the CommandChannel.kt section of the fixed technical.md to 'before acks.pending', which is outside the code stage's editable paths and changes the spec to fit the code. Both edits must be reverted to main.

## R3-02 [spec] `apps/locator/app/src/main/java/com/jorge/locator/commands/CommandChannel.kt:246`

Same as R2-01, still open. TS-ATTRACK-005 on main says: '(3) Listener.onOpen of the command connection, after acks.flush and acks.pending, calls antiTheft?.refresh()'. The code still queries before acks.pending: `acks.flush(base, id)` is followed by `antiTheftStatus?.statusChanged()`, and only then by `acks.pending(base, id)?.forEach`. Fix: move the call after the pending loop.

Triage: CommandChannel.kt onOpen calls antiTheftStatus?.statusChanged() at line 246, before acks.pending(...)?.forEach at line 249; TS-ATTRACK-005 on main requires the query after acks.flush and acks.pending. Move the call after the pending loop.

