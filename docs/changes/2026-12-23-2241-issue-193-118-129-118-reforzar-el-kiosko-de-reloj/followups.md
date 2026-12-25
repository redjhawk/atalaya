# Follow-ups of #193

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Replace `kiosk_listed ... || ... && continue` with an `if ...; then continue; fi` in kiosk

Replace `kiosk_listed ... || ... && continue` with an `if ...; then continue; fi` in kiosk_suspend_candidates (agent/module/lib/kiosk.sh:78).

## R1-03 Consider a `kiosk_seen PKG` helper so the suspended/skipped/refused file names live in one

Consider a `kiosk_seen PKG` helper so the suspended/skipped/refused file names live in one place (agent/module/lib/kiosk.sh:78, 158, 240).

## R1-04 Drop `kiosk_applied || return 0` in kiosk_maintain and use an `if` for the WATCH_INTERVAL

Drop `kiosk_applied || return 0` in kiosk_maintain and use an `if` for the WATCH_INTERVAL check in kiosk_tick (agent/module/lib/kiosk.sh:181, 224).

## R1-05 Cache the EMERGENCY role holder or fold it into the allowed list instead of calling `cmd r

Cache the EMERGENCY role holder or fold it into the allowed list instead of calling `cmd role` in kiosk_allowed (agent/module/lib/kiosk.sh:198).
