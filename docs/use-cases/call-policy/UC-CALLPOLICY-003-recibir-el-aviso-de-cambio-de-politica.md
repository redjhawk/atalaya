# UC-CALLPOLICY-003: El device recibe el aviso de cambio de política

Especificación: `docs/specifications/call-policy/functional.md`.

## Actor

Device (a través del locator).

## Precondiciones

- El device tiene un comando `UPDATE_CALL_POLICY` en `pending`, creado por UC-CALLPOLICY-002.

## Flujo principal

1. Con la conexión de comandos abierta, el server envía el comando por ella en menos de 1 segundo y lo pasa a `sent`.
   El comando tiene los cuatro campos de cualquier comando (`id`, `type`, `status`, `created_at`) y no lleva la
   política.
2. El device consulta la política con `GET /policies/{device}/call` (UC-CALLPOLICY-001).
3. El device confirma el comando con un ack por la conexión; el comando pasa a `ok`.

## Flujos alternativos

- **A1. Device desconectado** (paso 1): el comando queda en `pending` y se entrega al abrir la conexión o en
  `GET /commands/{device}`, donde pasa a `sent`.
- **A2. Ack por HTTP** (paso 3): el device confirma el comando por HTTP, con el mismo resultado.
- **A3. Nuevo cambio ya entregado**: si el comando anterior ya no está en `pending`, un cambio posterior que difiera
  de la política vigente crea un comando nuevo con otro `id`.

## Flujos de error

- Los de UC-WS-001 a UC-WS-004, UC-COMMAND-002 y UC-COMMAND-003: el comando sigue sus reglas sin excepción.

## Postcondiciones

- El comando está en `sent`, `ok` o `error` según el flujo, y el device conoce que debe consultar su política.

## Requisitos cubiertos

FR-CALLPOLICY-012, FR-CALLPOLICY-010 (creación de un comando nuevo tras la entrega).
