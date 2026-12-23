# UC-KIOSK-007: Recargar las franjas al recibir RELOAD_LOCK_SCHEDULES

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Locator; la persona del panel ha guardado franjas nuevas y el server envía el comando.

## Precondiciones

- El locator recibe un `RELOAD_LOCK_SCHEDULES`.

## Flujo principal

1. El locator pide sus franjas con `GET /lock-schedules/{device}`.
2. El server responde `200`: el locator guarda el conjunto recibido.
3. Termina la orden en vigor, si la hay.
4. Aplica el estado de las franjas nuevas y reprograma el siguiente cambio de franja.
5. Responde con un ack `ok`.

## Flujos alternativos

- Ninguno.

## Flujos de error

- **E1. Sin red o respuesta distinta de `200`** (paso 2): conserva las franjas guardadas y la orden en vigor, no
  cambia el kiosko y responde con un ack `error`.

## Postcondiciones

- Éxito: las franjas guardadas son las del server. Error: nada cambia.

## Requisitos cubiertos

FR-KIOSK-023, FR-KIOSK-025.
