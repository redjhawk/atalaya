# Locked test problem: TC-040 under `busybox sh`

`sh agent/tests/run.sh` passes (263 tests, 0 failures) and shellcheck is clean. `busybox sh agent/tests/run.sh` fails
one check every run:

```
FAIL TC-040 only one kiosk loop ticks
  expected: 1
  actual:   0
```

Cause: `start_service` in `agent/tests/run.sh` (line ~518) writes the fake `sleep` to `$WORK/bin/sleep` and runs
`sh "$module/service.sh"` in a new process. Under busybox with standalone applets (the case #215 fixed elsewhere with
`use_fakes_as_functions`), the child `sh` is the busybox applet and `sleep` resolves to the busybox applet before
`PATH`; the shell functions installed by `use_fakes_as_functions` are not inherited by the new process. The fake
`sleep` never runs, so no `sleep 1` call is recorded (the loops really sleep and keep running), and the bounded wait
in `start_service` times out. This came from merging main (#216) into this branch: the `start_service` side of the
conflict predates the busybox fix.

The module cannot fix this: it calls `sleep` as any script must, and the spec (`technical.md`, "kiosk_loop does
`kiosk_tick; sleep`") gives no other seam.

Suggested test fix: make the fake `sleep` win in the child shell too, e.g. run the service under the same mechanism
(`sh -c '. fakes-as-functions; . "$module/service.sh"'`, or have `start_service` source a file that defines `sleep()`
and the other fakes as functions before sourcing `service.sh`), or force applets off for the child
(`BUSYBOX`-independent: call the service with an explicit non-busybox `sh` when one exists).
