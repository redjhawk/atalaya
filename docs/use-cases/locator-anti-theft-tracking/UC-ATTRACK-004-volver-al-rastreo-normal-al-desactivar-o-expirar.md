# UC-ATTRACK-004: Volver al rastreo normal al desactivar o al llegar el fin

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Persona del panel (desactiva) o el paso del tiempo (fin). Locator.

## Precondiciones

- El locator está en rastreo de alta frecuencia con una activación conocida.
- La batería está en 72 % sin cargar.

## Flujo principal (desactivación)

1. La persona del panel desactiva el modo antirrobo (UC-ANTITHEFT-003). El server crea `ANTI_THEFT_CHANGED`.
2. El locator consulta el estado y obtiene `{"active": false, "ends_at": null}`; responde con el ack `ok`.
3. En ese momento sale del rastreo de alta frecuencia (FR-ATTRACK-003).
4. El rastreo sigue como al arrancar el servicio: en movimiento, con la petición del modo de batería (rastreo normal) y
   la cuenta de falta de movimiento empezando ahora; la petición de alta frecuencia termina antes o al abrirse la
   nueva y nunca hay dos activas (FR-ATTRACK-007).
5. Como mucho 1 min después, el locator envía una muestra con `moving` (FR-ATTRACK-030, FR-TRKSTATUS-012).
6. Los puntos ya enviados siguen en el histórico y el mapa.

## Flujos alternativos

- **A1. Llega `ends_at` sin red ni otro estado**: al llegar el reloj del locator a `ends_at`, sale por sí solo, sin
  ninguna petición al server. En el instante exacto de `ends_at` ya no está en alta frecuencia. Los puntos y las muestras
  pendientes se envían al volver la red (FR-ATTRACK-002, FR-ATTRACK-012).
- **A2. Llega `ends_at` con 12 % sin cargar**: el modo de batería es rastreo reducido y la salida va a él, no a rastreo
  normal (FR-ATTRACK-007, FR-ATTRACK-024).
- **A3. Estado `active` `true` con `ends_at` vencido**: sale (FR-ATTRACK-005).
- **A4. El server expira la activación**: no crea ningún comando (FR-ANTITHEFT-047); el locator sale por A1 al llegar su
  reloj a `ends_at`, o antes si consulta el estado por otro de los momentos de FR-ATTRACK-025.

## Flujos de error

- **E1. La consulta falla**: sigue UC-ATTRACK-005; el locator sale al llegar `ends_at` (A1).

## Postcondiciones

- El locator está en el rastreo de siempre, con una única petición activa.
- La notificación no cambió en ningún momento (UC-ATTRACK-009).

## Requisitos cubiertos

FR-ATTRACK-002, FR-ATTRACK-003, FR-ATTRACK-005, FR-ATTRACK-007, FR-ATTRACK-024, FR-ATTRACK-030.
