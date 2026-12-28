# UC-ATTRACK-002: Rastrear cada 30 s, quieto o en movimiento

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Locator, sin intervención de nadie. La persona del panel ve los puntos.

## Precondiciones

- El locator está en rastreo de alta frecuencia (UC-ATTRACK-001).
- El reconocimiento de actividad dice `STILL` y el device está sobre una mesa.
- Hay red.

## Flujo principal

1. La fuente de ubicación da una lectura cada 30 s en el mismo sitio.
2. Cada lectura de la petición se guarda como punto del rastreo, aunque esté a menos de 50 m del punto anterior
   (FR-ATTRACK-010).
3. Cada punto entra en la cola offline como fix sin muestra, con su ID de cliente, y se envía en el momento; el server lo
   confirma con `200` como mucho 1 min después de su lectura (FR-ATTRACK-012).
4. En 10 min hay al menos 19 puntos. El `STILL` y los 10 min sin moverse no terminan la petición, no se pide punto de
   parada y la falta de movimiento no se aplica (FR-ATTRACK-009).
5. La persona del panel ve los puntos en la traza del día, en la consulta de fixes por rango y en el mapa de hoy en
   vivo, sin cambios en esas rutas (FR-ATTRACK-013).

## Flujos alternativos

- **A1. El device se mueve**: un cambio de actividad no cambia la petición; sigue una por 30 s (FR-ATTRACK-009).
- **A2. Lectura pasiva de otra app**: se guarda si está a 50 m o más del último punto; no cambia la petición
  (FR-ATTRACK-011).
- **A3. «Actualizar ahora»**, `REQUEST_LOCATION` u orden del shell root: hacen el fix one-shot de siempre; su fix no se
  guarda además como punto y la petición sigue durante y después (FR-ATTRACK-016).
- **A4. Sin red**: los puntos esperan en la cola y se envían al volver la red, sin duplicados (FR-ATTRACK-012).

## Flujos de error

- **E1. El server no confirma** (`503`, red caída): los puntos siguen en la cola y se reenvían con sus reglas
  (UC-OFFQUEUE-003).

## Postcondiciones

- La petición del rastreo de alta frecuencia sigue abierta y es la única del rastreo.
- Ningún log contiene coordenadas (UC-ATTRACK-009).

## Requisitos cubiertos

FR-ATTRACK-009, FR-ATTRACK-010, FR-ATTRACK-011, FR-ATTRACK-012, FR-ATTRACK-013, FR-ATTRACK-016.
