# UC-MAP-003: Consultar los fixes de un device en un rango

Especificación: `docs/specifications/location-map/functional.md`.

## Actor

Cliente HTTP del panel: la página del mapa (UC-MAP-001, UC-MAP-002) o la persona del panel desde su
navegador, tras el login interactivo del edge.

## Precondiciones

- El device está dado de alta (con huella o revocado) y ha enviado fixes de ejemplo.
- La petición llega al listener del panel.

## Flujo principal

1. El cliente pide `GET /locations/{device}?from=<ms>&to=<ms>` con `from` y `to` enteros decimales
   mayores o iguales que 0, en milisegundos desde la época Unix, y `to` mayor que `from`
   (p. ej. `GET /locations/device-ejemplo?from=1700000000000&to=1700086400000`).
2. El server comprueba los parámetros e ignora cualquier otro parámetro de consulta.
3. El server comprueba que el device existe.
4. El server responde `200 OK` con `{"fixes": [...]}`: todos los fixes de ese device con
   `from <= ts < to`, y ninguno más ni de otro device (FR-MAP-001, FR-MAP-004).
5. Los fixes van ordenados por `ts` ascendente y, a igualdad de `ts`, en el orden en que el server los
   recibió (FR-MAP-002).
6. Cada fix tiene exactamente `lat`, `lon`, `acc`, `ts` y `prov`, con los valores que envió el device
   (FR-MAP-003).

## Flujos alternativos

- **A1. Rango sin fixes**: en el paso 4 el server responde `200 OK` con `{"fixes": []}` (FR-MAP-005).
- **A2. Con cabecera de huella**: la petición lleva la cabecera de huella; el panel no la tiene en
  cuenta y la respuesta es la misma que sin ella (FR-MAP-009).

## Flujos de error

- **E1. Parámetros inválidos**: falta `from` o `to`, alguno no es un entero decimal mayor o igual que 0
  (p. ej. `-1`, `1.5`, `abc`, vacío), o `to` no es mayor que `from`. En el paso 2 el server responde
  `400 Bad Request`, aunque el device no exista (FR-MAP-006).
- **E2. Device inexistente**: con parámetros válidos, en el paso 3 el server responde `404 Not Found`
  (FR-MAP-007).
- **E3. Falla la base de datos**: el server responde `503 Service Unavailable` (FR-MAP-008).
- **E4. Petición al device API**: `GET /locations/{device}` recibe `404 Not Found` en el device API,
  con o sin cabecera de huella (FR-MAP-025).

## Postcondiciones

- Ningún dato cambia: ni fixes, ni devices, ni último contacto (FR-MAP-010).

## Requisitos cubiertos

FR-MAP-001, FR-MAP-002, FR-MAP-003, FR-MAP-004, FR-MAP-005, FR-MAP-006, FR-MAP-007, FR-MAP-008,
FR-MAP-009, FR-MAP-010, FR-MAP-025.
