# UC-CALLPANEL-003: Consultar la foto de la agenda en el panel

Especificación: `docs/specifications/call-policy-panel/functional.md`.

## Actor

Persona del panel (a través de la página o directamente).

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona envía `GET /contacts/{device}` en el panel.
2. El server comprueba que el device existe.
3. El server lee la foto de la agenda del device y la hora de su última sincronización aceptada.
4. El server responde `200 OK` con `{"synced_at": ..., "contacts": [{"name": ..., "number": ...}, ...]}`: los
   contactos tal como llegaron y en su orden, repetidos incluidos.

## Flujos alternativos

- **A1. Device que nunca sincronizó** (paso 3): responde `{"synced_at": null, "contacts": []}`.
- **A2. Envío aceptado** (paso 3): cada `POST /contacts/{device}/sync` aceptado fija `synced_at` en la hora del
  server y `contacts` en la lista de ese envío; un envío con `"contacts": []` fija `synced_at` y deja `contacts`
  vacía.
- **A3. Envío rechazado** (paso 3): no cambia ni `synced_at` ni `contacts`.
- **A4. Cabecera de huella** (paso 1): no se tiene en cuenta.
- **A5. Otros devices**: la respuesta solo contiene datos del device de la ruta.

## Flujos de error

- **E1. Device inexistente** (paso 2): responde `404 Not Found`.
- **E2. Fallo de la base de datos** (pasos 2 y 3): responde `503 Service Unavailable`.
- **E3. Device API** (paso 1): la ruta no existe; responde `404 Not Found`, con o sin cabecera de huella.
- **E4. Intento de cambiar la agenda desde el panel**: `POST /contacts/{device}/sync` en el panel sigue recibiendo
  `404`, y `GET /contacts/{device}` no admite otros métodos. El panel no tiene ninguna forma de cambiar la foto.

## Postcondiciones

- La consulta no cambia ningún dato.
- Registrar la hora de una sincronización no cambia el último contacto del device.
- No se guarda ni se muestra ningún registro de llamadas ni de intentos.

## Requisitos cubiertos

FR-CALLPANEL-011, FR-CALLPANEL-012, FR-CALLPANEL-013, FR-CALLPANEL-014, FR-CALLPANEL-015, FR-CALLPANEL-016,
FR-CALLPANEL-017, FR-CALLPANEL-040, FR-CALLPANEL-041.
