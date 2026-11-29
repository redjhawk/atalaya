# Cola de comandos: forzar actualización, consulta y ack

Origen: issue #16 (padre #2). Depende de #12: el alta de devices y la comprobación de huella del
device API (`docs/specifications/device-enrolment/functional.md`,
`docs/specifications/telemetry-intake/functional.md`). Decisión de identidad:
`docs/adr/0003-device-mtls-behind-cloudflare.md`.

## Propósito

Desde el panel se pide un fix fresco del device (**forzar actualización**). La petición queda en el
server como un **comando** `REQUEST_LOCATION` pendiente. El device consulta sus comandos por HTTP, los
recibe una sola vez y confirma cada uno con un **ack** que lo deja en `ok` o `error`. Es la vía de
respaldo que funciona sin WebSocket.

## Actores

- **Persona del panel**: quien usa el panel, tras el login interactivo del edge. El server no hace
  login propio en el panel.
- **Device** (a través del locator): consulta y confirma sus comandos por el device API, identificado
  por la huella que reenvía el edge.

## Alcance

- `POST /locations/{device}/refresh` en el panel: crea un comando `REQUEST_LOCATION` pendiente.
- `GET /commands/{device}` en el device API: entrega los comandos pendientes y los marca como enviados.
- `POST /commands/{device}/ack` en el device API: deja un comando enviado en `ok` o `error`.
- Documentación del formato de comando y de ack en `server/README.md`.

## Exclusiones

- Entrega por WebSocket, avisos push y reintentos automáticos de entrega.
- Otros tipos de comando (`pm disable-user`, etc.).
- Lo que hace el device al recibir el comando (obtener y enviar el fix es cosa del locator y de
  `POST /telemetry/{device}`).
- Listar, cancelar o borrar comandos desde el panel; mostrar el estado de un comando en el mapa.
- Caducidad de comandos: un comando enviado sin ack sigue en `enviado` indefinidamente.
- Texto o detalle del error en el ack: campos adicionales del cuerpo se ignoran y no se guardan.
- Último contacto: consultar comandos o enviar un ack no cambia el último contacto del device.

## Comando

Un comando tiene:

- `id`: entero positivo asignado por el server, único entre todos los comandos.
- `type`: tipo de orden; en este cambio siempre `REQUEST_LOCATION`.
- `status`: estado del comando, uno de `pending` (pendiente), `sent` (enviado), `ok`, `error`.
- `created_at`: momento de creación, entero en milisegundos desde la época Unix, reloj del server.

Las respuestas que devuelven un comando lo representan como un objeto JSON con exactamente esos
cuatro campos:

```json
{ "id": 7, "type": "REQUEST_LOCATION", "status": "pending", "created_at": 1700000000000 }
```

Transiciones: `pending` → `sent` al entregarlo en `GET /commands/{device}`; `sent` → `ok` o `error`
con un ack. No hay otras transiciones.

## Identidad del device

Las rutas del device API de este cambio comprueban la identidad igual que `POST /telemetry/{device}`:
la cabecera de huella debe ser exactamente la huella registrada para el `{device}` de la ruta en el
momento de la petición.

- **FR-COMMAND-001**: Se rechaza con `401 Unauthorized` una petición a `GET /commands/{device}` o a
  `POST /commands/{device}/ack` sin cabecera de huella, con una huella que no es la de ningún device,
  con la huella de otro device, a un `{device}` que no existe o a un device revocado. La respuesta es
  idéntica en los cinco casos e idéntica a la de `POST /telemetry/{device}` en los mismos casos.
- **FR-COMMAND-002**: La identidad se comprueba antes que el cuerpo y que el id del comando: una
  petición que no supera la comprobación recibe `401` aunque su cuerpo sea inválido o el comando no
  exista.
- **FR-COMMAND-003**: Una petición rechazada con `401` no cambia el estado de ningún comando.

## Forzar actualización (panel)

- **FR-COMMAND-004**: `POST /locations/{device}/refresh` en el panel, para un device dado de alta (con
  huella o revocado) sin ningún comando `REQUEST_LOCATION` en estado `pending`, crea un comando
  `REQUEST_LOCATION` en estado `pending` para ese device y responde `201 Created` con el comando.
- **FR-COMMAND-005**: Si el device ya tiene un comando `REQUEST_LOCATION` en estado `pending`, la
  petición no crea otro: responde `200 OK` con ese comando existente, sin cambios.
- **FR-COMMAND-006**: Un comando en estado `sent`, `ok` o `error` no cuenta como pendiente: tras
  entregarse el comando, una nueva petición crea un comando nuevo con otro `id` (`201`).
- **FR-COMMAND-007**: Peticiones simultáneas para el mismo device dejan como mucho un comando
  `REQUEST_LOCATION` en estado `pending`; todas las respuestas devuelven ese mismo `id`.
- **FR-COMMAND-008**: Un `{device}` que no existe recibe `404 Not Found` y no crea nada.
- **FR-COMMAND-009**: El cuerpo de la petición, si lo hay, se ignora. La cabecera de huella no se
  tiene en cuenta en el panel: con o sin ella, la respuesta es la misma.

## Consulta de comandos (device)

- **FR-COMMAND-010**: `GET /commands/{device}` con la identidad correcta responde `200 OK` con un
  objeto `{"commands": [...]}` que contiene todos los comandos del device en estado `pending`,
  ordenados por `created_at` y, a igualdad, por `id`, ascendentes. Cada comando aparece con
  `status` `sent`.
- **FR-COMMAND-011**: Los comandos devueltos pasan a estado `sent` en la misma operación. Una consulta
  siguiente no los vuelve a devolver.
- **FR-COMMAND-012**: Sin comandos pendientes, la respuesta es `200 OK` con `{"commands": []}`.
- **FR-COMMAND-013**: La respuesta contiene solo comandos del device de la ruta; nunca los de otro
  device.
- **FR-COMMAND-014**: Consultas simultáneas del mismo device entregan cada comando como mucho una
  vez: ningún comando aparece en dos respuestas.

## Ack (device)

Cuerpo JSON:

```json
{ "id": 7, "status": "ok" }
```

- `id`: entero JSON mayor o igual que 1; el `id` del comando.
- `status`: `ok` o `error`.
- Los demás campos se ignoran.

- **FR-COMMAND-015**: `POST /commands/{device}/ack` con la identidad correcta y un cuerpo válido para
  un comando de ese device en estado `sent` lo deja en el estado indicado y responde `200 OK` con el
  comando ya actualizado.
- **FR-COMMAND-016**: Un ack repetido con el mismo `status` que el comando ya tiene (`ok` u `error`)
  responde `200 OK` con el comando, sin cambios. Así un reintento del device no falla.
- **FR-COMMAND-017**: Se rechaza con `409 Conflict`, sin cambiar el comando, el ack de un comando en
  estado `pending` (aún no entregado) o el ack cuyo `status` difiere del estado final que el comando
  ya tiene.
- **FR-COMMAND-018**: Se rechaza con `404 Not Found` el ack de un `id` que no existe o que pertenece a
  otro device. Las dos respuestas son idénticas, para no revelar comandos de otros devices.
- **FR-COMMAND-019**: Se rechaza con `400 Bad Request`, sin cambiar ningún comando, el ack cuyo cuerpo
  no es JSON, no trae `id` o `status`, trae un `id` que no es un entero mayor o igual que 1 (p. ej.
  `"7"`, `7.5`, `0`) o un `status` distinto de `ok` y `error`.

## Listeners

- **FR-COMMAND-020**: `POST /locations/{device}/refresh` solo existe en el panel: en el device API
  recibe `404 Not Found` y no crea nada.
- **FR-COMMAND-021**: `GET /commands/{device}` y `POST /commands/{device}/ack` solo existen en el device
  API: en el panel reciben `404 Not Found`, con o sin cabecera de huella, y no cambian ningún comando.

## Errores del server

- **FR-COMMAND-022**: Si la base de datos falla, las tres rutas responden `503 Service Unavailable` y
  ningún comando cambia de estado a medias: un comando no queda marcado como `sent` sin haberse
  entregado en la respuesta.

## Documentación

- **FR-COMMAND-023**: `server/README.md` documenta las tres rutas con su listener, el objeto comando
  con sus cuatro campos y estados, el cuerpo del ack y cada código de respuesta con su causa, con
  valores de ejemplo evidentes.

## Criterios de aceptación

1. Forzar actualización desde el panel para un device dado de alta responde `201` con un comando
   `REQUEST_LOCATION` en `pending`; repetirlo antes de que el device consulte responde `200` con el
   mismo `id`, y solo existe un comando pendiente.
2. El device, con su huella, consulta y recibe ese comando con `status` `sent`; una segunda consulta
   devuelve `{"commands": []}`.
3. Tras la entrega, forzar actualización otra vez crea un comando nuevo con otro `id`.
4. Un ack `ok` o `error` del comando entregado responde `200` con el comando en ese estado; repetir el
   mismo ack responde `200`; un ack con el otro estado, o de un comando aún pendiente, responde `409`.
5. Sin cabecera, con huella desconocida, con la huella de otro device, a un device inexistente o
   revocado: consulta y ack responden `401` idéntico al de telemetría, y ningún comando cambia.
6. Un device con su propia huella no recibe en la consulta los comandos de otro device, y su ack sobre
   el `id` de un comando de otro device responde `404`, igual que un `id` inexistente.
7. Forzar actualización para un device inexistente responde `404`; cada ruta recibe `404` en el
   listener que no le corresponde.
8. Un ack con cuerpo inválido y la huella correcta responde `400` y no cambia nada.
9. `server/README.md` documenta el formato de comando y de ack.
10. Los tests usan huellas e ids de ejemplo evidentes; el repo no contiene huellas ni ubicaciones
    reales.
