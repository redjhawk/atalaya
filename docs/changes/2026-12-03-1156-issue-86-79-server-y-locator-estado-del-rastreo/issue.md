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

