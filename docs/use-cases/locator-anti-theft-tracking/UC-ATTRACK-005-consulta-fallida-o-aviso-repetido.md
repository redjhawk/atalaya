# UC-ATTRACK-005: Consulta del estado fallida o aviso repetido

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Locator, sin intervención de nadie.

## Precondiciones

- El locator recibe un `ANTI_THEFT_CHANGED` por la conexión de comandos o entre los pendientes de HTTP.
- El locator está en un modo cualquiera (alta frecuencia o no) con su estado conocido.

## Flujo principal

1. El locator pide `GET /anti-theft-status/{device}`.
2. La consulta falla: sin red, error de red, `401`, `503`, otra respuesta distinta de `200`, o cuerpo sin `active`
   booleano y `ends_at` entero o `null` (FR-ATTRACK-006).
3. El estado conocido no cambia y el locator sigue en el modo en que estaba; el `ends_at` conocido sigue aplicándose
   (FR-ATTRACK-002).
4. El locator responde al comando con el ack `error` del `id`, por la conexión o, si no está abierta, por HTTP
   (FR-ATTRACK-026).
5. El locator no reintenta la consulta por sí solo: la siguiente es la del próximo momento de FR-ATTRACK-025
   (siguiente aviso, arranque del servicio o apertura de la conexión de comandos).

## Flujos alternativos

- **A1. Aviso repetido**: un `ANTI_THEFT_CHANGED` con un `id` ya visto no provoca otra consulta; se responde con el
  mismo ack que la primera vez (FR-ATTRACK-026).
- **A2. Sin avisos ni aperturas**: avanzar el reloj 1 hora no provoca ninguna consulta; no hay consulta periódica
  (FR-ATTRACK-025).
- **A3. Reconexión**: al reabrir la conexión de comandos tras perder la red, el locator consulta el estado y se ajusta a
  él (FR-ATTRACK-025).

## Flujos de error

- **E1. El ack tampoco llega** (sin red): se envía por HTTP como los demás comandos al volver la red; el server lo
  gestiona con sus reglas (UC-COMMAND-003).

## Postcondiciones

- El modo del rastreo y el estado conocido no han cambiado por la consulta fallida.

## Requisitos cubiertos

FR-ATTRACK-006, FR-ATTRACK-025, FR-ATTRACK-026.
