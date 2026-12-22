# Issue #127 [#118] Gestionar franjas de bloqueo y estado de bloqueo en el server

Part of #118

**Outcome**
El server guarda las franjas de bloqueo (`LockSchedule`) y el estado real de bloqueo (`LockState`) de cada device, y empuja los comandos `LOCK`/`UNLOCK` por la conexión de comandos, con la cola como fallback.

**Comportamiento**
- `GET` y `PUT /policies/{device}/lock-schedules` solo en el listener del panel (8081) para el panel; el device obtiene las franjas por una ruta del listener de device (8080), identificado por la huella del certificado (ADR 0003).
- `PUT` reemplaza el conjunto de franjas (días de la semana, inicio, fin, enabled; pueden cruzar la medianoche).
- Comandos `LOCK`/`UNLOCK` con `reason: schedule|manual` y ack estándar; el ack actualiza `LockState` (`NORMAL|LOCKED`, origen `SCHEDULE|MANUAL`, desde cuándo).
- Un LOCK/UNLOCK manual manda sobre la franja en curso hasta el siguiente cambio de franja.

**Criterios de aceptación**
- Tests de integración: reemplazo de franjas, validación, comando encolado y empujado, ack que cambia el estado real (no el deseado).
- Ninguna ruta de device en el panel ni al revés.

**Componente:** server.

## Comments by trusted authors

### redjhawk at 2026-12-21T21:11:43Z

Respuestas:

1. **c)** Los dos: el server crea los `LOCK`/`UNLOCK` con `reason: schedule` con su reloj y los empuja por la conexión de comandos (con la cola como fallback), y el device además aplica las franjas sin red.
2. **a)** Una zona fija configurable del server, `Europe/Madrid` por defecto, igual para todos los devices.
3. Se acepta la propuesta: `POST /policies/{device}/lock` y `POST /policies/{device}/unlock` con `reason: manual`, que responden como forzar actualización.
   - a) Si ya hay uno pendiente del mismo tipo, se devuelve ese (`200`, como `REQUEST_LOCATION`); no se crea otro.
   - b) Si hay uno pendiente del tipo contrario, se anula el pendiente y se crea el nuevo: manda siempre la última orden.
4. **b)** `GET /policies/{device}/lock-state` devuelve el estado real (confirmado por el ack: `state`, `origin`, `since`) y el deseado (`desired`, según franjas y orden manual).
5. Se acepta la propuesta: tras un `LOCK`/`UNLOCK` manual, el server no crea comandos `schedule` hasta el siguiente inicio o fin de cualquier franja habilitada.
   - a) Un `PUT` de franjas termina la anulación manual: mandan de inmediato las franjas nuevas.
   - b) No se envía el `UNLOCK` redundante de fin de franja si el device ya está desbloqueado por orden manual.
6. **a)** Al guardar franjas que cubren el instante actual, el server crea en ese momento un `LOCK` con `reason: schedule`. Además, al cambiar las franjas el server avisa al device por la conexión de comandos para que vuelva a leerlas.

### redjhawk at 2026-12-22T12:02:34Z

`jiff` 1.1.1 ya está en `server/Cargo.toml` y `Cargo.lock` de `main` (PR #181), con la feature `tzdb-bundle-always`: la base de zonas va dentro del binario estático y no depende de `/usr/share/zoneinfo`. Lo he comprobado con musl: 22:00 Europe/Madrid = 21:00Z en invierno y 20:00Z en verano, y `Europe/Nowhere` se rechaza. En jiff 1.x la conversión de hora local a instante es `TimeZone::to_zoned_datetime`, o `to_ambiguous_zoned_datetime(..).compatible()` para FR-LOCK-029. Sigue con la especificación técnica.

