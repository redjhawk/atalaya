# UC-KIOSK-006: Arrancar el servicio y aplicar las franjas guardadas

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Locator (servicio de ubicación al arrancar el device o tras morir el proceso).

## Precondiciones

- El servicio de ubicación arranca. Puede haber franjas guardadas y una orden en vigor.

## Flujo principal

1. El locator aplica en seguida el estado del kiosko con las franjas guardadas y la orden en vigor, sin esperar a la
   red.
2. Pide sus franjas con `GET /lock-schedules/{device}`.
3. El server responde `200`: el locator las guarda.
4. Si son distintas de las guardadas, termina la orden en vigor; si son iguales, la orden sigue.
5. Vuelve a aplicar el estado del kiosko.

## Flujos alternativos

- **A1. Primera vez** (paso 1): sin franjas guardadas ni orden, el estado es `NORMAL`.

## Flujos de error

- **E1. Sin red, sin alta o respuesta distinta de `200`** (paso 3): el locator sigue con las franjas guardadas, sin
  mensaje para la persona.
- **E2. Fichero de franjas ilegible** (paso 1): cuenta como sin franjas guardadas.

## Postcondiciones

- Las franjas guardadas solo cambian con una respuesta `200` y se conservan tras reiniciar el locator o el device.

## Requisitos cubiertos

FR-KIOSK-022, FR-KIOSK-024, FR-KIOSK-025, FR-KIOSK-009.
