# Follow-ups of #130

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Move the `let timer = null;` declaration (server/static/lock.js:365) and the other mutable

Move the `let timer = null;` declaration (server/static/lock.js:365) and the other mutable state to the top of the IIFE so that setUnknown (line 53) does not depend on declaration order.

## R1-02 Extract a `withBusy(flag, buttons, fn)` helper in server/static/lock.js (around line 242)

Extract a `withBusy(flag, buttons, fn)` helper in server/static/lock.js (around line 242) and use it in `order` and `save`.

## R1-03 Narrow the README checks in server/tests/lock_panel_readme.rs (line 33) to stable facts, o

Narrow the README checks in server/tests/lock_panel_readme.rs (line 33) to stable facts, or drop them and rely on reviewing the README.
