# UC-ANTIALERT-006: Las rutas existen solo en su listener

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Cualquier cliente (verificador).

## Precondiciones

- El server está en marcha con el device API (8080) y el panel (8081).

## Flujo principal

1. Un cliente pide por el device API, con o sin huella, `GET` o `PUT /anti-theft/{device}/alert-numbers`,
   `GET /anti-theft/{device}/alerts` o `GET /anti-theft-mode/{device}`.
2. El server responde `404 Not Found` y no cambia nada.
3. Un cliente pide por el panel `GET /anti-theft-alerts/{device}` o `POST /anti-theft-alerts/{device}/results`.
4. El server responde `404 Not Found`.

## Flujos alternativos

- **A1. Ficheros de la página** (paso 1): tampoco existen en el device API.

## Flujos de error

- **E1. Device API sin huella en sus propias rutas**: `401` (UC-ANTIALERT-004 y UC-ANTIALERT-005).

## Postcondiciones

- Los números de aviso no cambian; el device API solo permite leerlos por su ruta propia.

## Requisitos cubiertos

FR-ANTIALERT-003, FR-ANTIALERT-025, FR-ANTIALERT-026.
