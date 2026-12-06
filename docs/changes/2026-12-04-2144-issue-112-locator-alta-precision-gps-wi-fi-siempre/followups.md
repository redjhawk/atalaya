# Follow-ups of #112

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Tracker.kt (~line 135 and openMoving ~line 169) decides the request kind by mode in two pl

Tracker.kt (~line 135 and openMoving ~line 169) decides the request kind by mode in two places. Extract a small helper such as `currentKind()` so a later change touches one place.

## R1-02 Tracker.kt ~line 169: the openMoving KDoc repeats the mode/parameter list from the class K

Tracker.kt ~line 169: the openMoving KDoc repeats the mode/parameter list from the class KDoc. Keep the detail in one place and reference it from the other.
