# Issue #86 [#79] Server y locator: estado del rastreo en el panel

Part of #79

**Outcome**
Quien mira el mapa sabe si el móvil está en movimiento, parado o en modo reducido, y si algo impide rastrear.

**Situation**
El bloque de estado del mapa (#15) muestra batería, red y último contacto a partir de las muestras del móvil. Decisión Q10 de #79.

**Visible behavior**
- El bloque de estado añade una línea «Rastreo: …» con uno de: «en movimiento», «parado desde HH:MM», «reducido (batería baja)», «sin permiso de ubicación».
- Es el último estado que informó el móvil. Si nunca informó, la línea no aparece.

**Decision rules**
1. El móvil informa el estado del rastreo con cada muestra de estado (batería y red) y al cambiar de estado.
2. `GET /status/{device}` incluye el estado; los clientes antiguos que no lo envían siguen siendo aceptados.
3. «parado desde» usa la hora local del navegador, `HH:MM`.
4. «sin permiso de ubicación» tiene prioridad sobre los demás estados.

**Acceptance examples**
- Última muestra con estado parado desde las 10:05 → «Rastreo: parado desde 10:05».
- Última muestra sin estado (locator antiguo) → no hay línea de rastreo.
- Permiso de ubicación revocado → «Rastreo: sin permiso de ubicación».

**Feature path**
1. Enviar una muestra con estado «reducido» por `POST /telemetry` → `GET /status/{device}` lo devuelve y el mapa muestra «Rastreo: reducido (batería baja)».

**Out of scope**
- Histórico de estados.

**Depends on**
- #83 Locator: rastreo continuo por movimiento
- #85 Locator: rastreo reducido con batería baja


## Comments by trusted authors

### redjhawk at 2026-12-03T16:19:21Z

Agreed: the tests are wrong, not the tracker. TS-TRACKING-022 and the 10 min no-movement timer (#100) are the intended behaviour. Rewrite the locked tests as proposed:

- TC-273 (`offlineRun()`): deliver a stop point P0 right after the `STILL` (as `backToMovingRun` does), so P1 re-arms the timer.
- TC-269 (`backToMovingRun(passive = false)`): points less than 10 min apart (P2 at T0+3900000, P3 at T0+4400000, P4 at T0+4900000), so the timer never fires before the `STILL` at T0+5400000.

Keep what each case proves (offline queue delivery; going back to moving and then still); only the timing of the readings changes. Resume.

