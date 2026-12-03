# Locked test is wrong: TC-144

`server/tests/live_map_browser.rs::tc_144_an_unknown_device_never_polls` asserts
`browser.requests_to("/locations/") == 1`. Since #88 (stops on the map, now on main) a
day load makes two requests: `/locations/{device}?from…` (fixes) and
`/locations/{device}/stops?from…` (stops). With no poll at all the count is 2:

```
left:  ("El device no existe.", 2)
right: ("El device no existe.", 1)
```

The owner's comment of 2026-12-03 on #87 (issue.md) asks exactly for this fix: count only
the device's fixes requests, e.g. the `/locations/device-inexistente?` prefix. The property
(no poll for an unknown device) stays the same.

Everything else passes: fmt, clippy and the whole server suite (only TC-144 fails) with the
implementation restored from the merge commit 6cdd15b (`server/static/map.js` with the
live poll redrawing the day's stops, and `server/README.md`).
