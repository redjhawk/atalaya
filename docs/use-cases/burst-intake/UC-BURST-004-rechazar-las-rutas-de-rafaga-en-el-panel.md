# UC-BURST-004: Rechazar las rutas de ráfaga en el panel

Especificación: `docs/specifications/burst-intake/functional.md`.

## Actor

Persona del panel (o cualquier cliente) que llega al listener del panel (8081).

## Precondiciones

- El server está en marcha con sus dos listeners.

## Flujo principal

1. El cliente envía `POST /bursts/{device}` o `PUT /bursts/{device}/{burst}/{file}` al panel, con o sin cabecera de
   huella.
2. El server responde `404 Not Found`: la ruta no existe en ese listener.

## Postcondiciones

- No se registra ninguna ráfaga ni archivo y ningún dato cambia.

## Requisitos cubiertos

FR-BURST-019.
