# UC-LOCK-007: El device confirma un LOCK o UNLOCK y cambia el estado de bloqueo

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Device, identificado por la huella que reenvía el edge.

## Precondiciones

- El device tiene un `LOCK` o `UNLOCK` en `sent` (entregado por HTTP o por la conexión de comandos).

## Flujo principal

1. El device aplica el comando y envía un ack `ok` por `POST /commands/{device}/ack` o por la conexión de comandos.
2. El server pasa el comando de `sent` a `ok`.
3. Si es un `LOCK`, `state` pasa a `LOCKED`; si es un `UNLOCK`, a `NORMAL`. `origin` pasa a `SCHEDULE` o `MANUAL`
   según el `reason` del comando.
4. Si `state` cambió, `since` pasa a ser la hora del server; si ya era el del comando, `since` no cambia y solo cambia
   `origin`.
5. La respuesta devuelve el comando con sus cinco campos (`id`, `type`, `reason`, `status`, `created_at`).

## Flujos alternativos

- **A1. Ack tardío** (paso 3): un ack `ok` de un `LOCK`/`UNLOCK` anterior (por `created_at` y, a igualdad, por `id`) al
  último cuyo ack ya cambió el estado deja el comando en `ok` pero no cambia el estado de bloqueo.
- **A2. Ack de `RELOAD_LOCK_SCHEDULES`** (paso 3): no cambia el estado de bloqueo.
- **A3. Estado deseado distinto** (paso 3): el estado de bloqueo es el confirmado, no el deseado; el ack no cambia
  `desired`.

## Flujos de error

- **E1. Ack `error`, repetido o rechazado** (paso 2): un ack `error`, uno repetido y uno rechazado (`400`, `401`,
  `404`, `409` o los casos de FR-WS-015) no cambian el estado de bloqueo. Crear, anular, entregar o enviar el
  comando tampoco.
- **E2. Fallo de la base de datos** (paso 2 a 4): el comando no queda en `ok` sin cambiar el estado, ni al revés.
- **E3. Otro device** (paso 3): el ack solo cambia el estado de bloqueo de su propio device.

## Postcondiciones

- Éxito: el estado de bloqueo refleja lo que el device confirmó.

## Requisitos cubiertos

FR-LOCK-013, FR-LOCK-015, FR-LOCK-016, FR-LOCK-017, FR-LOCK-018, FR-LOCK-019, FR-LOCK-020, FR-LOCK-024,
FR-LOCK-054.
