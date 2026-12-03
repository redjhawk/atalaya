# UC-STOPS-002: Ver las paradas del día y el detalle de un punto en el mapa

Especificación: `docs/specifications/map-stops/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- El device está dado de alta y ha enviado por `POST /telemetry` fixes de ejemplo del día que se va a ver, entre ellos
  los de una parada de 20 min (p. ej. 10:00, 10:05, 10:12 y 10:20 en el mismo sitio).

## Flujo principal

1. La persona del panel abre el mapa del device (`GET /map/{device}`) en ese día (UC-MAP-001, UC-MAP-002).
2. La página pide los fixes del día y sus paradas (UC-STOPS-001).
3. La página muestra la traza, la última posición y un punto pulsable en la `lat`/`lon` de cada fix del día, el de la
   última posición incluido (FR-STOPS-015).
4. La página muestra un marcador de parada en la posición de cada parada del día, distinguible a simple vista del
   marcador de la última posición (FR-STOPS-013).
5. La persona del panel pulsa el marcador de la parada; la página muestra «parado de 10:00 a 10:20», con las horas en
   la zona horaria del navegador y en formato `HH:MM` (FR-STOPS-014).
6. La persona del panel pulsa un punto del recorrido, p. ej. el de un fix de las 11:03:20 con `acc` 35; la página
   muestra «11:03:20 · ±35 m», con la hora en `HH:MM:SS` y `acc` redondeado al metro más próximo (FR-STOPS-015).

## Flujos alternativos

- **A1. Día con fixes y sin paradas**: p. ej. fixes a 10:00 y 10:08 en el mismo sitio. En el paso 4 la página no
  muestra ningún marcador de parada; la traza, la última posición y los puntos se ven igual (FR-STOPS-016).
- **A2. Varias paradas**: en el paso 4 la página muestra un marcador por parada, cada uno con su propio rango horario
  al pulsarlo (FR-STOPS-013, FR-STOPS-014).

## Flujos de error

- **E1. Día sin fixes**: la página muestra el mensaje de FR-MAP-018, sin marcadores de parada ni puntos
  (FR-STOPS-018).
- **E2. Device inexistente**: la página se muestra como en FR-MAP-020, sin marcadores de parada ni puntos
  (FR-STOPS-018).
- **E3. Falla la carga**: si falla la carga de los fixes o la de las paradas (error del server o de la red), la página
  muestra el mensaje de error de FR-MAP-021, sin marcadores de parada ni puntos (FR-STOPS-018).

## Postcondiciones

- La página muestra las paradas y los puntos del día seleccionado, o el mensaje que explica por qué no los muestra.
- Ningún dato del server cambia.

## Requisitos cubiertos

FR-STOPS-013, FR-STOPS-014, FR-STOPS-015, FR-STOPS-016, FR-STOPS-018.
