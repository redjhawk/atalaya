# UC-DEVLIST-002: Volver al listado desde el mapa

Especificación: `docs/specifications/device-list/functional.md`.

## Actor

Persona del panel, en su navegador, tras el login del edge.

## Precondiciones

- La persona tiene abierto el mapa de un device, `/map/dev-a`.

## Flujo principal

1. La persona pulsa «← Devices», visible en la cabecera del mapa (FR-DEVLIST-009).
2. Se abre `/` con el listado de devices (UC-DEVLIST-001).

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-DEVLIST-009.
