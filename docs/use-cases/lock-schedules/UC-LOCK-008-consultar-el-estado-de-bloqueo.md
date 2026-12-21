# UC-LOCK-008: Consultar el estado de bloqueo y el estado deseado

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona pide `GET /policies/{device}/lock-state` en el panel.
2. El server comprueba que el device existe.
3. El server responde `200 OK` con `{"state", "origin", "since", "desired"}`: el estado de bloqueo confirmado por el
   ack y el estado deseado en el instante de la petición (orden manual en vigor, o franjas).

## Flujos alternativos

- **A1. Device recién dado de alta** (paso 3): `{"state": "NORMAL", "origin": null, "since": null, "desired":
  "NORMAL"}`.
- **A2. Comando sin ack** (paso 3): tras crearse un `LOCK` sin ack `ok`, `desired` es `LOCKED` y `state` sigue en su
  valor anterior.
- **A3. Cabecera de huella** (paso 1): no se tiene en cuenta.

## Flujos de error

- **E1. Device inexistente** (paso 2): `404 Not Found`.
- **E2. Listener equivocado** (paso 1): llega al device API; `404 Not Found`, con o sin huella.
- **E3. Fallo de la base de datos**: `503 Service Unavailable`.

## Postcondiciones

- Nada cambia: la consulta no modifica el estado ni el último contacto.

## Requisitos cubiertos

FR-LOCK-021, FR-LOCK-024, FR-LOCK-055, FR-LOCK-056, FR-LOCK-057, FR-LOCK-058.
