# UC-KIOSK-005: Conservar la orden en vigor tras reiniciar el locator o el device

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Locator; el proceso muere o el device se reinicia.

## Precondiciones

- Hay una orden en vigor (`LOCK` o `UNLOCK`) y franjas guardadas.

## Flujo principal

1. El proceso del locator muere o el device se reinicia (p. ej. a las 23:30 dentro de una franja, sin red).
2. Al arrancar, el locator comprueba si desde que recibió la orden hubo algún cambio de franja de las franjas
   guardadas.
3. No lo hubo: aplica la orden en vigor (el kiosko vuelve con un `LOCK`; sigue oculto con un `UNLOCK`).

## Flujos alternativos

- **A1. Hubo un cambio de franja** (paso 3): descarta la orden y aplica el estado de las franjas.

## Flujos de error

- Ninguno: sin red no hay mensaje de error para la persona.

## Postcondiciones

- El estado del kiosko tras el arranque es el que habría sin reinicio.

## Requisitos cubiertos

FR-KIOSK-021, FR-KIOSK-022.
