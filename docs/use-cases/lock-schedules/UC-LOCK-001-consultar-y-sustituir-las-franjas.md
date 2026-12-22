# UC-LOCK-001: Consultar y sustituir las franjas de bloqueo de un device

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona consulta las franjas: `GET /policies/{device}/lock-schedules` en el panel.
2. El server comprueba que el device existe y responde `200 OK` con `{"schedules": [...]}`; un device sin franjas
   guardadas devuelve `{"schedules": []}`.
3. La persona envía el conjunto nuevo: `PUT /policies/{device}/lock-schedules` con `{"schedules": [...]}`; cada franja
   tiene `days`, `start`, `end` y `enabled`.
4. El server comprueba que el device existe y que el cuerpo es válido (ver UC-LOCK-002).
5. El server sustituye todo el conjunto de franjas del device por el del cuerpo, en una sola operación, junto con los
   comandos que la acompañan (UC-LOCK-006).
6. El server responde `200 OK` con el conjunto guardado: mismo orden de franjas y de `days`, solo los cuatro campos.
   Un `GET` posterior devuelve lo mismo.

## Flujos alternativos

- **A1. Vaciar las franjas** (paso 3): `{"schedules": []}` deja al device sin franjas.
- **A2. Franja que cruza la medianoche** (paso 4): con `start` posterior a `end` se acepta; bloquea de `start` del día
  indicado a `end` del día siguiente.
- **A3. Franja deshabilitada** (paso 5): con `enabled: false` se guarda y se devuelve, pero nunca bloquea.
- **A4. Otro device** (pasos 3 a 6): el `PUT` no cambia las franjas, el estado deseado ni los comandos de otro device.
- **A5. `PUT` simultáneos** (paso 5): dos `PUT` para el mismo device dejan guardado exactamente el conjunto de uno de
  ellos, nunca una mezcla.
- **A6. Cabecera de huella** (pasos 1 y 3): no se tiene en cuenta; la respuesta es la misma con o sin ella.

## Flujos de error

- **E1. Device inexistente** (paso 2 o 4): `404 Not Found` en `GET` y en `PUT`; no se guarda nada. En `PUT` el `404`
  tiene prioridad sobre un cuerpo inválido.
- **E2. Listener equivocado** (pasos 1 y 3): la petición llega al device API. Responde `404 Not Found` y no guarda ni
  crea nada.
- **E3. Fallo de la base de datos** (pasos 2 a 5): `503 Service Unavailable`; el conjunto no queda a medias ni se
  guardan las franjas sin sus comandos, o al revés.

## Postcondiciones

- Éxito del `PUT`: el device tiene exactamente las franjas del cuerpo.
- Error: las franjas guardadas siguen como estaban.

## Requisitos cubiertos

FR-LOCK-001, FR-LOCK-002, FR-LOCK-003, FR-LOCK-004, FR-LOCK-007, FR-LOCK-008, FR-LOCK-009, FR-LOCK-021, FR-LOCK-024.
