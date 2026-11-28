# UC-WS-004: Mantener viva y cerrar la conexión de comandos

Especificación: `docs/specifications/command-websocket/functional.md`.

## Actores

- Server: mantiene la conexión viva y la cierra.
- Device, a través del locator: responde a los pings o cierra la conexión.
- Operador del server: lo detiene (Ctrl-C o `SIGTERM`).

## Precondiciones

- El device tiene la conexión de comandos abierta (UC-WS-001).

## Flujo principal

1. Mientras la conexión está abierta, el server envía un ping WebSocket por ella al menos cada
   30 segundos.
2. El device responde con un pong (o envía otro mensaje).
3. La conexión sigue abierta y el device sigue conectado.

## Flujos alternativos

- **A1. El device cierra la conexión**: el device deja de estar conectado. Los comandos nuevos quedan
  en `pending` hasta la siguiente conexión o consulta HTTP.
- **A2. Device sin respuesta** (paso 2): el server no recibe nada del device, ni pong ni otro mensaje,
  durante 60 segundos. Cierra la conexión y el device deja de estar conectado; los comandos nuevos
  quedan en `pending`.
- **A3. Conexión nueva del mismo device**: una apertura nueva aceptada cierra esta conexión
  (UC-WS-001, A2).
- **A4. Device revocado o huella cambiada**: al ir a enviar un comando o aplicar un ack, el server
  cierra la conexión (UC-WS-002, E1; UC-WS-003, E3).
- **A5. El server se detiene**: con Ctrl-C o `SIGTERM`, el server cierra la conexión y termina en menos
  de 5 segundos. Los comandos en `pending` siguen en `pending`.

## Postcondiciones

- Mientras el device responde, la conexión sigue abierta.
- Tras el cierre, el device no está conectado y ningún comando pendiente se ha perdido ni ha pasado a
  `sent`.

## Requisitos cubiertos

FR-WS-019, FR-WS-020, FR-WS-021, FR-WS-022, FR-WS-023, FR-WS-026.
