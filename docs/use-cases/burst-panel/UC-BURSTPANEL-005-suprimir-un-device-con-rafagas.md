# UC-BURSTPANEL-005: Consultar tras suprimir un device con ráfagas

Especificación: `docs/specifications/burst-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- El device tenía ráfagas y archivos y se suprimió (UC-BURST-005, UC-DELETE-001).

## Flujo principal

1. Se da de alta de nuevo un device con el mismo id (`device add`).
2. La persona del panel envía `GET /anti-theft/{device}/bursts`.
3. El server responde `200 OK` con `{"bursts": []}`.
4. La persona pide cualquier archivo de una ráfaga antigua y el server responde `404 Not Found`.

## Flujos alternativos

- **A1. Device sin dar de alta de nuevo** (paso 2): `404 Not Found` (device inexistente).

## Flujos de error

- Ninguno propio.

## Postcondiciones

- No queda ninguna ráfaga ni archivo del device suprimido.

## Requisitos cubiertos

FR-BURSTPANEL-011, FR-BURSTPANEL-009.
