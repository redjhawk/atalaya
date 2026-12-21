# UC-LOCK-004: Pedir un bloqueo o desbloqueo manual

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona pide `POST /policies/{device}/lock` o `POST /policies/{device}/unlock` en el panel.
2. El server comprueba que el device existe.
3. El server comprueba que el device no tiene un `LOCK`/`UNLOCK` en `pending`.
4. El server crea un comando del tipo de la ruta con `reason` `manual`, `pending`, y pone la orden manual en vigor: el
   estado deseado pasa al del tipo, aunque una franja cubra el instante.
5. Si el device tiene la conexión de comandos abierta, el server le envía el comando por ella.
6. El server responde `201 Created` con el comando (`id`, `type`, `reason`, `status`, `created_at`): `sent` si se
   envió por la conexión, `pending` si no hay conexión o el envío falló.

## Flujos alternativos

- **A1. Ya hay uno pendiente del mismo tipo** (paso 3): no crea otro; responde `200 OK` con ese comando, el mismo
  `id`, y lo envía por la conexión si está abierta. Si su `reason` era `schedule`, pasa a `manual`. La orden manual
  queda en vigor.
- **A2. Hay uno pendiente del tipo contrario** (paso 3): ese comando queda anulado (deja de existir, no se entrega y su
  ack recibe `404`); el flujo sigue en el paso 4 y responde `201`: manda la última orden.
- **A3. El anterior ya se entregó** (paso 3): un comando en `sent`, `ok` o `error` no cuenta como pendiente; se crea
  uno nuevo con otro `id` (`201`) y no se anula.
- **A4. Peticiones simultáneas** (pasos 3 y 4): dejan como mucho un `LOCK`/`UNLOCK` en `pending`, y la orden manual en
  vigor es la del tipo de ese comando.
- **A5. Device revocado** (paso 4): se crea igualmente y queda `pending` hasta que el device pueda recibirlo; la
  orden manual se pone en vigor.
- **A6. Cuerpo o cabecera de huella** (paso 1): se ignoran; la respuesta es la misma con o sin ellos.
- **A7. Orden anterior en vigor** (paso 4): una petición nueva sustituye a la anterior orden manual.

## Flujos de error

- **E1. Device inexistente** (paso 2): `404 Not Found`; no crea nada.
- **E2. Listener equivocado** (paso 1): llega al device API; `404 Not Found` con o sin huella; no crea nada.
- **E3. Fallo de la base de datos** (pasos 2 a 4): `503 Service Unavailable`; no anula el pendiente sin crear el
  nuevo, ni al revés.

## Postcondiciones

- Éxito: el device tiene un único `LOCK`/`UNLOCK` en `pending` o ya enviado, el devuelto; la orden manual está en
  vigor hasta el siguiente cambio de franja o `PUT` de franjas (UC-LOCK-005, UC-LOCK-006).
- Error: nada se ha creado, anulado ni cambiado.

## Requisitos cubiertos

FR-LOCK-013, FR-LOCK-014, FR-LOCK-021, FR-LOCK-024, FR-LOCK-031, FR-LOCK-035, FR-LOCK-036, FR-LOCK-037,
FR-LOCK-038, FR-LOCK-039, FR-LOCK-040, FR-LOCK-041, FR-LOCK-042, FR-LOCK-043, FR-LOCK-044.
