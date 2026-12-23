# UC-CALLPANEL-002: Consultar el estado de aplicación de la política

Especificación: `docs/specifications/call-policy-panel/functional.md`.

## Actor

Persona del panel (a través de la página o directamente). El device interviene al confirmar con un ack.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona envía `GET /policies/{device}/call-state` en el panel.
2. El server comprueba que el device existe.
3. El server toma el comando `UPDATE_CALL_POLICY` más reciente del device (por `created_at` y, a igualdad, por `id`)
   y el último ack de la política con hora conocida.
4. El server responde `200 OK` con `{"state": ..., "last_ack": ...}`:
   - `PENDING` si el comando está en `pending` o `sent`.
   - `APPLIED` si está en `ok`, con `last_ack` `{"status": "ok", "at": <hora del server>}`.
   - `ERROR` si está en `error`, con `last_ack` de `status` `error`.
   - `NONE` si el device no tiene ningún `UPDATE_CALL_POLICY`, con `last_ack` `null`.

## Flujos alternativos

- **A1. Cambio de política nuevo** (paso 3): un `PUT` que crea un `UPDATE_CALL_POLICY` nuevo vuelve a poner `state` en
  `PENDING` y conserva el `last_ack` anterior. Un `PUT` que no crea comando no cambia ni `state` ni `last_ack`.
- **A2. Ack de un comando que no es el más reciente** (paso 3): cambia `last_ack` pero no `state`.
- **A3. Ack repetido**: no cambia la hora de `last_ack`.
- **A4. Ack rechazado** (`400`, `401`, `404`, `409` o los casos de FR-WS-015) o ack de otro tipo de comando
  (`REQUEST_LOCATION`, `LOCK`, `UNLOCK`, `RELOAD_LOCK_SCHEDULES`): no cambia ni `state` ni `last_ack`.
- **A5. Comando anterior a este cambio** (paso 3): un `UPDATE_CALL_POLICY` que quedó en `ok` o `error` antes cuenta
  para `state` pero no da `last_ack`, porque su hora no se conoce.
- **A6. Cabecera de huella** (paso 1): no se tiene en cuenta.
- **A7. Otros devices**: la respuesta solo contiene datos del device de la ruta.

## Flujos de error

- **E1. Device inexistente** (paso 2): responde `404 Not Found`.
- **E2. Fallo de la base de datos** (pasos 2 y 3): responde `503 Service Unavailable`.
- **E3. Device API** (paso 1): la ruta no existe; responde `404 Not Found`, con o sin cabecera de huella.

## Postcondiciones

- La consulta no cambia ningún dato.
- Registrar la hora de un ack no cambia el último contacto del device.

## Requisitos cubiertos

FR-CALLPANEL-003, FR-CALLPANEL-004, FR-CALLPANEL-005, FR-CALLPANEL-006, FR-CALLPANEL-007, FR-CALLPANEL-008,
FR-CALLPANEL-009, FR-CALLPANEL-010, FR-CALLPANEL-014, FR-CALLPANEL-015, FR-CALLPANEL-016, FR-CALLPANEL-017,
FR-CALLPANEL-040.
