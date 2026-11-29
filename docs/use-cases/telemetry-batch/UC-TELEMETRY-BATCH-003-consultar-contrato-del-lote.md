# UC-TELEMETRY-BATCH-003: Consultar el contrato del lote

Especificación: `docs/specifications/telemetry-batch/functional.md`.

## Actor

**Desarrollador del locator**: programa el envío de la cola offline.

## Requisitos cubiertos

FR-TELEMETRY-BATCH-011.

## Precondiciones

- El repositorio incluye `server/README.md`.

## Flujo principal

1. El desarrollador abre `server/README.md`.
2. Encuentra el formato del lote de `POST /telemetry/{device}`: las listas `fixes` y `samples` y los campos de cada
   fix y cada muestra, con un ejemplo de valores ficticios.
3. Encuentra las reglas de entrada y los límites: 500 fixes y 500 muestras por lote, 1 MiB por cuerpo, formato del ID
   de cliente.
4. Encuentra la respuesta de éxito: `200` con los ID de cliente del lote en orden, también los ya recibidos.
5. Encuentra el significado de cada estado de error y si conviene reenviar: `401` y `503` sí; `400` no, porque el
   mismo cuerpo nunca se aceptará.
6. Programa el locator para partir la cola en lotes dentro de los límites, borrar los ID confirmados y reenviar solo
   tras `401`, `503` o un ack perdido.

## Flujos alternativos

- Ninguno.

## Flujos de error

- **E1. Contrato ausente o incompleto**: si `server/README.md` no describe el cuerpo, las reglas, los límites o las
  respuestas, el criterio de aceptación 12 de la especificación no se cumple.

## Postcondiciones

- El desarrollador conoce el contrato completo del lote sin leer el código del server.
