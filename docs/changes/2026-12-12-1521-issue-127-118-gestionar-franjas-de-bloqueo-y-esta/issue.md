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

