# UC-DELETE-005 Volver a dar de alta un device suprimido

Especificación: `docs/specifications/device-deletion/functional.md`.

## Actor

Operador, en la máquina del server.

## Precondiciones

- `phone-1` fue suprimido (UC-DELETE-001).

## Flujo principal

1. El operador ejecuta `atalaya-server device add phone-1 ...` con la misma huella de ejemplo o con otra
   (UC-ENROL-001).
2. El server crea un device nuevo `phone-1`: sin fixes, muestras, comandos ni último contacto, y con el momento del
   alta de este `device add`.
3. Con su huella, el device vuelve a ser aceptado en el device API.

## Flujos alternativos

- **A1 Huella reutilizada en otro device**: la huella del device suprimido queda libre y el operador puede dar de
  alta con ella cualquier otro device.

## Flujos de error

- Los de UC-ENROL-001.

## Postcondiciones

- El device existe sin datos anteriores y no es suprimible hasta 7 días después.

## Requisitos cubiertos

FR-DELETE-001, FR-DELETE-019.
