# UC-DEVINFO-003: Entregar el comando y conservar la petición pendiente

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Device (simulado). Secundario: server.

## Precondiciones

- Hay una petición `pending` con su `REQUEST_DEVICE_INFO` (UC-DEVINFO-001 o UC-DEVINFO-002).

## Flujo principal

1. Con la conexión de comandos abierta, el server envía el comando por ella en menos de 1 s; sin ella, queda `pending`
   y el device lo recibe al abrir la conexión o en `GET /commands/{device}` (FR-DEVINFO-014).
2. El comando tiene exactamente `id`, `type`, `request_id`, `status` y `created_at` (FR-DEVINFO-013).
3. Entregarlo no cambia la petición, que sigue en `pending` (FR-DEVINFO-014).
4. El device confirma con ack `ok` por la conexión o por HTTP; la petición sigue en `pending` hasta la respuesta
   (FR-DEVINFO-021).

## Flujos alternativos

- **A1. Device sin red**: la petición sigue `pending` y su comando se sigue entregando por mucho tiempo que pase
  (3 horas, tras un reinicio del server), también tras desactivar o expirar el modo (FR-DEVINFO-011).
- **A2. Desactivar o expirar el modo**: no cambia ninguna petición ni su comando (FR-DEVINFO-012).
- **A3. Otros comandos**: el comando no cuenta como pendiente para ningún otro, ni al revés (FR-DEVINFO-015).
- **A4. Ack `error`**: ver UC-DEVINFO-005.

## Flujos de error

- **E1. Ack de un comando anulado**: `404` (FR-DEVINFO-016, FR-COMMAND-018).

## Postcondiciones

- La petición solo la cambian la respuesta del device o el ack `error` de su comando.

## Requisitos cubiertos

FR-DEVINFO-011 a FR-DEVINFO-015.
