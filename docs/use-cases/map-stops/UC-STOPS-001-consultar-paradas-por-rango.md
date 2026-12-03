# UC-STOPS-001: Consultar las paradas de un device en un rango

Especificación: `docs/specifications/map-stops/functional.md`.

## Actor

Cliente HTTP del panel: la página del mapa (UC-STOPS-002, UC-STOPS-003) o la persona del panel desde su navegador,
tras el login interactivo del edge.

## Precondiciones

- El device está dado de alta (con huella o revocado) y ha enviado fixes de ejemplo por `POST /telemetry`.
- La petición llega al listener del panel.

## Flujo principal

1. El cliente pide `GET /locations/{device}/stops?from=<ms>&to=<ms>` con `from` y `to` enteros decimales mayores o
   iguales que 0, en milisegundos Unix, y `to` mayor que `from`
   (p. ej. `GET /locations/device-ejemplo/stops?from=1700000000000&to=1700086400000`).
2. El server comprueba los parámetros como en `GET /locations/{device}` (FR-STOPS-010).
3. El server comprueba que el device existe.
4. El server toma solo los fixes de ese device con `from <= ts < to`, por `ts` ascendente y, a igualdad de `ts`, en el
   orden en que los recibió (FR-STOPS-006, FR-STOPS-008).
5. Desde el primer fix, el server busca las paradas: con un fix de partida, alarga la secuencia mientras cada fix
   siguiente esté a 100 m o menos del fix de partida y la corta en el primero que esté a más de 100 m o al acabar el
   rango (FR-STOPS-002).
6. Si entre el `ts` del fix de partida y el del último fix de la secuencia hay más de 10 min, la secuencia es una
   parada y la búsqueda sigue con el fix siguiente a su último fix; si no, sigue con el fix siguiente al fix de
   partida (FR-STOPS-001, FR-STOPS-002).
7. El server responde `200 OK` con `{"stops": [...]}`; cada parada tiene exactamente `from` (el `ts` del fix de
   partida), `to` (el `ts` de su último fix), `lat` y `lon` (las del fix de partida), ordenadas por `from` ascendente
   (FR-STOPS-003, FR-STOPS-004, FR-STOPS-005, FR-STOPS-007).

   Ejemplo: fixes a 10:00, 10:05, 10:12 y 10:20 en el mismo sitio → una parada de 10:00 a 10:20 en la posición del fix
   de las 10:00.

## Flujos alternativos

- **A1. Sin paradas**: el rango no tiene fixes, o ninguna secuencia abarca más de 10 min (p. ej. fixes a 10:00 y
  10:08, o a 10:00 y 10:10 exactamente, en el mismo sitio). En el paso 7 el server responde `200 OK` con
  `{"stops": []}` (FR-STOPS-001, FR-STOPS-009).
- **A2. Un fix lejano corta la secuencia**: fixes a 10:00 y 10:06 en un sitio, a 10:08 a 150 m y a 10:20 de vuelta en el
  primer sitio → ninguna parada. Un fix a 90 m del fix de partida no la corta (FR-STOPS-002).
- **A3. Varias paradas**: dos paradas en sitios distintos del mismo rango salen las dos, ordenadas por inicio y sin
  compartir ningún fix (FR-STOPS-002, FR-STOPS-007).
- **A4. Parada en curso al final del rango**: la parada termina en el `ts` de su último fix del rango; los fixes del
  mismo sitio fuera del rango ni la alargan ni empiezan otra (FR-STOPS-003, FR-STOPS-006).
- **A5. Con cabecera de huella**: la petición lleva la cabecera de huella; el panel no la tiene en cuenta y la
  respuesta es la misma que sin ella (FR-STOPS-011).

## Flujos de error

- **E1. Parámetros inválidos**: falta `from` o `to`, alguno no es un entero decimal mayor o igual que 0, o `to` no es
  mayor que `from`. En el paso 2 el server responde `400 Bad Request`, aunque el device no exista (FR-STOPS-010).
- **E2. Device inexistente**: con parámetros válidos, en el paso 3 el server responde `404 Not Found` (FR-STOPS-010).
- **E3. Falla la base de datos**: el server responde `503 Service Unavailable` (FR-STOPS-010).
- **E4. Petición al device API**: `GET /locations/{device}/stops` recibe `404 Not Found` en el device API, con o sin
  cabecera de huella (FR-STOPS-012).

## Postcondiciones

- Ningún dato cambia: ni fixes, ni devices, ni último contacto (FR-STOPS-011).
- La respuesta nunca contiene paradas calculadas con fixes de otro device o de fuera del rango.

## Requisitos cubiertos

FR-STOPS-001, FR-STOPS-002, FR-STOPS-003, FR-STOPS-004, FR-STOPS-005, FR-STOPS-006, FR-STOPS-007, FR-STOPS-008,
FR-STOPS-009, FR-STOPS-010, FR-STOPS-011, FR-STOPS-012.
