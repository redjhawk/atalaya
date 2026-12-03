# Follow-ups of #88

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Restore `const byId = (id) => document.getElementById(id);` in server/static/map.js:29 (wh

Restore `const byId = (id) => document.getElementById(id);` in server/static/map.js:29 (whitespace slip introduced by this PR).

## R1-02 Consider deriving Serialize on stops::Stop and dropping StopOut and the mapping in server/

Consider deriving Serialize on stops::Stop and dropping StopOut and the mapping in server/src/locations.rs:144.

## R1-03 Move the row type (or row-to-Point mapping) into server/src/locations.rs so server/src/sto

Move the row type (or row-to-Point mapping) into server/src/locations.rs so server/src/stops.rs:8 has no sqlx dependency.
