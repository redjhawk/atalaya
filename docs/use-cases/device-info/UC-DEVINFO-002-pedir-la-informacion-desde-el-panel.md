# UC-DEVINFO-002: Pedir la información desde el panel

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Persona del panel, con su sesión.

## Precondiciones

- El device tiene una activación vigente del modo antirrobo y su petición actual no está en `pending` (o no tiene).

## Flujo principal

1. La persona del panel pulsa «Pedir información»: `POST /anti-theft/{device}/device-info/request`.
2. El server crea una petición en `pending` con `requested_by` `panel` y `requested_at` la hora de la petición, y un
   comando `REQUEST_DEVICE_INFO` en `pending`; responde `201 Created` con la petición (FR-DEVINFO-007).
3. La última información anterior sigue visible con su fecha (UC-DEVINFO-008).

## Flujos alternativos

- **A1. Petición actual en `pending`**: no crea petición ni comando; `200 OK` con la petición actual, sin cambios
  (FR-DEVINFO-008).
- **A2. Peticiones simultáneas**: como mucho una petición `pending` y un solo comando nuevo; todas las respuestas
  devuelven el mismo `id` (FR-DEVINFO-010).
- **A3. Petición actual en `error`**: con el modo vigente se crea otra (FR-DEVINFO-007, FR-DEVINFO-021).
- **A4. Sin avisos**: no manda SMS ni llamadas (FR-DEVINFO-022).

## Flujos de error

- **E1. Sin activación vigente** (nunca activado, desactivado o con el fin ya pasado): `409 Conflict` con un texto que
  dice que el modo antirrobo no está activo; no se crea ni cambia nada, y la última información sigue igual. Esta
  comprobación va antes que la de la petición `pending` (FR-DEVINFO-008, FR-DEVINFO-009).
- **E2. Device inexistente**: `404`; no se crea nada (FR-DEVINFO-028).
- **E3. Fallo de la base de datos**: `503`; no queda una petición sin su comando (FR-DEVINFO-030).

## Postcondiciones

- Como mucho una petición `pending` por device, con su `REQUEST_DEVICE_INFO`.

## Requisitos cubiertos

FR-DEVINFO-007 a FR-DEVINFO-010, FR-DEVINFO-021 (reintento tras `error`), FR-DEVINFO-022, FR-DEVINFO-028 a
FR-DEVINFO-030.
