# Blocking review findings (round 1)

## R1-01 [spec] `apps/locator/app/src/main/java/com/jorge/locator/contacts/ContactSync.kt:78`

FR-LOCCONTACTS-011/014: 'Tras un cambio en la agenda ... el locator hace una sincronización cuando han pasado 10 s sin otro cambio' and 'un motivo que llega con una en curso da una sincronización más cuando esta termina'. When agendaChanged() arrives while a sync is running (e.g. after source.read() already happened), arm(DEBOUNCE_MS) installs the debounce timer, but when the run ends settle() calls arm(DAY_MS) / arm(backoffMs), which cancels that debounce timer. The change is then lost until the 24 h sync (or the retry), so the server keeps a stale photo. Fix: in settle(), do not replace a pending debounce timer (e.g. track a `changePending` flag set by agendaChanged and keep/arm the debounce instead of the periodic wake-up), or make agendaChanged while running set `again = true` after the debounce. Add a test: change during an in-flight send (slow MockWebServer response) must produce a second send ~10 s later.

Triage: Verified: agendaChanged() during a run arms the 10 s debounce (ContactSync.kt:46), but settle() then calls arm(DAY_MS/backoff/due) at lines 80-88, and arm() cancels the pending timer, so the change is lost until the next periodic or retry wake-up, violating FR-LOCCONTACTS-011/014.

