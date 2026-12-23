# UC-LOCKPANEL-005: Ver el estado de bloqueo real, el deseado y el de la política

Especificación: `docs/specifications/lock-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página de bloqueo de un device que existe está abierta.

## Flujo principal

1. La página carga `GET /policies/{device}/lock-state` (UC-LOCK-008, UC-LOCKPANEL-007).
2. Muestra el estado de bloqueo: «Bloqueado» (`LOCKED`) o «Normal» (`NORMAL`), el origen («por franja» o «manual») y
   desde cuándo, como `dd/mm/aaaa hh:mm` en la zona del navegador.
3. Muestra aparte «Estado deseado: Bloqueado» o «Estado deseado: Normal», aunque difiera del estado de bloqueo.
4. Muestra el estado de la política: «Política: aplicada» si `state` es igual a `desired`.
5. Muestra el último comando de bloqueo: tipo («Bloquear» o «Desbloquear»), `reason`, estado («pendiente», «enviado»,
   «ok», «error») y hora de creación; con ack, su hora y resultado.

## Flujos alternativos

- **A1. Device sin ack previo** (paso 2): con `origin` y `since` en `null`, muestra «Normal», dice que el device aún no
  ha confirmado ningún bloqueo, y no muestra origen ni hora.
- **A2. Política pendiente** (paso 4): `state` distinto de `desired` y el último comando en `pending` o `sent`, o sin
  comando: «Política: pendiente».
- **A3. Política con error** (paso 4): `state` distinto de `desired` y el último comando con `status` `error`: «Política:
  no aplicada (el device respondió con error)».
- **A4. Comando sin ack** (paso 5): con `acked_at` `null` y `status` `pending` o `sent`, indica que no hay ack todavía.
- **A5. Sin comandos** (paso 5): con `last_command` `null`, dice «Sin comandos de bloqueo».
- **A6. Ack sin hora** (paso 5): un comando confirmado antes de guardarse la hora del ack (`acked_at` `null` con
  `status` `ok` o `error`) se muestra sin hora de ack.

## Flujos de error

- **E1. Falla la primera carga** (paso 1) y **E2. device inexistente**: ver UC-LOCKPANEL-001 (E2, E3).

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-LOCKPANEL-017, FR-LOCKPANEL-018, FR-LOCKPANEL-019, FR-LOCKPANEL-031, FR-LOCKPANEL-032.
