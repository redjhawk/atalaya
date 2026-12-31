# Follow-ups of #269

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 TC-001 in `agent/tests/run.sh:1777` reads only one level of `lib/`. Consider searching wit

TC-001 in `agent/tests/run.sh:1777` reads only one level of `lib/`. Consider searching with `find "$module" -name '*.sh'` like `network_hits` so a future `lib/sub/*.sh` is covered, plus a planted-fragment mutation case.

## R1-02 TC-005 at `agent/tests/run.sh:1811` pins the exact list of fakes in `$WORK/bin` and will n

TC-005 at `agent/tests/run.sh:1811` pins the exact list of fakes in `$WORK/bin` and will need editing whenever a later change adds a fake. Consider dropping it in a later change, since a missing fake already fails the suite.

## R1-03 TC-001 at `agent/tests/run.sh:1776` matches broad words (`captures`, `bursts`). If a futur

TC-001 at `agent/tests/run.sh:1776` matches broad words (`captures`, `bursts`). If a future log message trips it, narrow the terms to route-shaped strings such as `/bursts` or `anti-theft/`.
