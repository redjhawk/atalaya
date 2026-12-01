# UC-OFFQUEUE-005: Ver el último envío y los elementos en cola en la pantalla de estado

Especificación: `docs/specifications/locator-offline-queue/functional.md`.

## Actor

Persona del device (o el operador al desplegarlo), en el device.

## Precondiciones

- El locator está instalado. El último lote confirmado con `200` llegó el 01/12/2026 a las 20:15 en la zona horaria
  del device, y la cola tiene 7 elementos.

## Flujo principal

1. La persona abre el locator desde el lanzador (UC-LOCSTATUS-001).
2. La pantalla lee en ese momento el último lote confirmado y el número de elementos en la cola (FR-OFFQUEUE-031).
3. Muestra «Último envío al server: 01/12/2026 20:15» (FR-OFFQUEUE-029) y «Elementos en cola: 7»
   (FR-OFFQUEUE-030), junto al resto de la pantalla de estado.
4. Mientras la pantalla está en primer plano, esos datos no cambian, aunque el locator envíe o encole algo
   (FR-OFFQUEUE-031).

## Flujos alternativos

- **A1. Nunca hubo un lote confirmado**: «Último envío al server» muestra «sin datos» (FR-OFFQUEUE-029). Es lo que se
  ve en el device hasta #28 y #29.
- **A2. Vuelta a primer plano**: la persona sale del locator, entretanto se confirma un lote y la cola se vacía, y
  vuelve; la pantalla muestra la hora nueva y «Elementos en cola: 0» (FR-OFFQUEUE-031).
- **A3. Envíos fallidos**: tras `400`, `401`, `503` o un envío sin respuesta, «Último envío al server» sigue mostrando
  la hora del último `200` (FR-OFFQUEUE-029).
- **A4. Reinicio**: tras reiniciar el locator o el device, la pantalla muestra la misma hora del último lote
  confirmado y los elementos que conserva la cola (FR-OFFQUEUE-004, FR-OFFQUEUE-029).

## Flujos de error

No hay estados de carga ni de error ni notificaciones: los datos son locales.

## Postcondiciones

- La persona sabe cuándo confirmó el server el último lote y cuántos elementos esperan en la cola.
- La pantalla sigue siendo solo lectura (FR-OFFQUEUE-031).

## Requisitos cubiertos

FR-OFFQUEUE-004, FR-OFFQUEUE-029, FR-OFFQUEUE-030, FR-OFFQUEUE-031, FR-LOCSTATUS-006.
