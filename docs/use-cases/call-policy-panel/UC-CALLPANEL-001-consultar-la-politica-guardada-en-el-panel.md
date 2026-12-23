# UC-CALLPANEL-001: Consultar la política guardada en el panel

Especificación: `docs/specifications/call-policy-panel/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge (o la propia página de la política, que usa esta ruta).

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona envía `GET /policies/{device}/call` en el panel.
2. El server comprueba que el device existe.
3. El server lee la política guardada del device; si no tiene ninguna, usa la política por defecto
   (`OFF`, sin números, región `ES`).
4. El server responde `200 OK` con la política en el mismo formato que la consulta del device. Tras un
   `PUT /policies/{device}/call` aceptado, es exactamente la política guardada, con los números en el mismo orden.

## Flujos alternativos

- **A1. Cabecera de huella** (paso 1): no se tiene en cuenta; la respuesta es la misma con o sin ella.
- **A2. Otros devices** (paso 3): la respuesta solo contiene datos del device de la ruta.
- **A3. Device API** (paso 1): `GET /policies/{device}/call` también existe en el device API, con el mismo
  comportamiento de UC-CALLPOLICY-001.

## Flujos de error

- **E1. Device inexistente** (paso 2): responde `404 Not Found`.
- **E2. Fallo de la base de datos** (pasos 2 y 3): responde `503 Service Unavailable`.
- **E3. `PUT` en el device API**: sigue recibiendo `404` o `405` y no cambia nada.

## Postcondiciones

- La consulta no cambia ningún dato, tampoco el último contacto del device.

## Requisitos cubiertos

FR-CALLPANEL-001, FR-CALLPANEL-002, FR-CALLPANEL-014, FR-CALLPANEL-015, FR-CALLPANEL-016, FR-CALLPANEL-040.
