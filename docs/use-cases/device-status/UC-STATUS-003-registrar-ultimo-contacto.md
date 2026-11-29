# UC-STATUS-003: Registrar el último contacto del device

Especificación: `docs/specifications/device-status/functional.md`.

## Actor

Device, a través del edge, que reenvía la huella de su certificado de cliente en la cabecera de huella (ADR 0003).

## Precondiciones

- El server está en marcha con el device API (puerto 8080) y el panel (puerto 8081).
- El device de ejemplo `dev-ejemplo-1` está dado de alta con una huella de ejemplo.

## Flujo principal

1. El device envía `POST /telemetry/dev-ejemplo-1` con su huella y un lote válido con un fix y dos muestras: una
   más antigua (batería 90, cargando, red `wifi` con señal -50) y otra más reciente (batería 72, sin cargar, red
   `mobile` con señal -90).
2. El server acepta la petición y fija el último contacto de `dev-ejemplo-1` en el momento, según su reloj, en que
   la recibió.
3. La persona del panel consulta el estado (UC-STATUS-002): `last_contact` es ese momento y `sample` es la muestra
   más reciente.

## Flujos alternativos

- **A1. Lote reenviado**: el device reenvía el mismo lote, con `id` ya recibidos. El server lo acepta y el último
  contacto avanza al momento de esta recepción; `sample` no cambia.
- **A2. Muestra más antigua recibida después**: el device envía una muestra con `ts` menor que el de la última
  muestra guardada. El último contacto avanza; `sample` no cambia.
- **A3. Fixes borrados**: se borran todos los fixes de `dev-ejemplo-1`. `GET /status/dev-ejemplo-1` devuelve el
  mismo `last_contact` que antes.

## Flujos de error

- **E1. Petición rechazada**: el server rechaza la petición (p. ej. `400` por un lote mal formado o `401` por una
  huella que no corresponde). El último contacto de ningún device cambia.

## Postcondiciones

- El último contacto del device es el momento de la última petición de telemetría aceptada, guardado aparte de los
  fixes.

## Requisitos cubiertos

FR-STATUS-009, FR-STATUS-010.
