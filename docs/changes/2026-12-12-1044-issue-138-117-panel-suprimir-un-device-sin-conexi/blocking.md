# Blocking review findings (round 1)

## R1-01 [spec] `docs/specifications/device-deletion/technical.md:174`

The technical specification is an input of the code stages, and `docs/specifications/**` is outside the paths they may edit (server/src, tests, migrations, static, README). This diff rewrites its 'Manual follow-up' section to describe what the implementation did. Evidence: lines 174-177 changed in this PR. Fix: revert this hunk. If the spec needs updating, a stage that owns the specification should change it.

Triage: The diff changes docs/specifications/device-deletion/technical.md (8 lines), a specification input outside the paths code stages may edit. That is unrelated work mixed into this PR.

