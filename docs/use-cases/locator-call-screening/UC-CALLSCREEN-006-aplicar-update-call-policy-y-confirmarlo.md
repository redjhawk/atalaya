# UC-CALLSCREEN-006: Aplicar `UPDATE_CALL_POLICY` y confirmarlo

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Locator; la persona del panel cambió la política (UC-CALLPOLICY-002).

## Precondiciones

- El server creó un comando `UPDATE_CALL_POLICY` para el device.
- El locator lo recibe por la conexión de comandos o en los pendientes que consulta al conectarse.

## Flujo principal

1. El locator recibe `UPDATE_CALL_POLICY` con un `id`.
2. Pide su política con `GET /policies/{device}/call`; el server responde `200`.
3. El locator guarda la política y la aplica a las llamadas siguientes.
4. Responde con un ack `ok` del `id` del comando, por la conexión de comandos o, si no está abierta, por HTTP.

## Flujos alternativos

- **A1. `id` repetido** (paso 1): no se aplica de nuevo; se responde con el mismo ack.
- **A2. Política `OFF`** (paso 3): la siguiente llamada a cualquier número se establece; ack `ok`.

## Flujos de error

- **E1. Restricción activa sin el rol de Android que filtra llamadas** (paso 4): la política queda guardada y el ack es
  `error`.
- **E2. Respuesta distinta de `200`, sin red o cuerpo inválido** (paso 2): conserva la política guardada, nada cambia y
  el ack es `error`.

## Postcondiciones

- El comando queda confirmado con `ok` o `error`.
- La política guardada solo ha cambiado si el server respondió `200` válido.

## Requisitos cubiertos

FR-CALLSCREEN-014, FR-CALLSCREEN-015, FR-CALLSCREEN-016, FR-CALLSCREEN-017.
