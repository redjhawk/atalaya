# Follow-ups of #87

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-03 Extract a `stopPoll()` helper in `server/static/map.js` and call it from `load()` (~l.120)

Extract a `stopPoll()` helper in `server/static/map.js` and call it from `load()` (~l.120), `armPoll()` (~l.162) and the visibilitychange handler (~l.212).

## R1-04 Add a `show(state, fixes)` helper in `server/static/map.js` doing `layers.clearLayers(); d

Add a `show(state, fixes)` helper in `server/static/map.js` doing `layers.clearLayers(); draw(fixes); setState(state); showRefresh(state); dayState = state`, used by `load()` and both branches of `applyPoll()` (~l.199).
