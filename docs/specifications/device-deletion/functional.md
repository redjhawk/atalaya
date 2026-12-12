# Supresión de un device desde el panel

Origen: issue #117. Depende de `device-list` (listado de devices, `FR-DEVLIST`), `device-enrolment` (alta por CLI,
`FR-ENROL`), `telemetry-intake` (identificación por huella), `device-status` (último contacto, `FR-STATUS-009`),
`command-queue` y `command-websocket` (comandos y conexión de comandos). Decisión de identidad:
`docs/adr/0003-device-mtls-behind-cloudflare.md`.

## Propósito

El operador quita del panel un device que ya no se usa (móvil cambiado, locator reinstalado con otro id del device,
device retirado). Tras la **supresión** no queda ningún dato del device en el server y su huella deja de valer para
hablar con el device API.

## Actores

- **Operador**, como persona del panel: usa el listado de devices en un navegador, tras el login interactivo del
  edge. El server no hace login propio en el panel.
- **Device** (a través del locator): tras la supresión, sus peticiones al device API se rechazan.

## Alcance

- Momento del alta guardado para cada device.
- Regla de los 7 días: qué device es **suprimible**.
- Ruta de supresión en el panel y su efecto en todas las tablas del device, en una sola transacción.
- Acción **Suprimir** y su confirmación en el listado de devices.
- Cierre de la conexión de comandos del device suprimido.
- Documentación de la ruta en `server/README.md` y de la revocación del certificado en Cloudflare en
  `docs/OPERATIONS.md`.

## Exclusiones

- Revocar el certificado en la CA de Cloudflare desde el server: el server no tiene credenciales de Cloudflare.
- Supresión automática de devices inactivos.
- Supresión por línea de comandos.
- Suprimir desde la página del mapa.
- Deshacer una supresión, papelera o copia de los datos suprimidos.
- Cambios en el locator o en el agente.

## Definiciones

- **Momento del alta**: hora del server, en Unix ms, en que `device add` creó el device.
- **Referencia de inactividad** de un device: su último contacto (FR-STATUS-009) o, si nunca ha contactado, su
  momento del alta.
- **Suprimible**: device cuya referencia de inactividad es anterior en más de 7 días (604 800 000 ms) a la hora
  actual del server. Exactamente 7 días no basta.

## Momento del alta

- **FR-DELETE-001**: `atalaya-server device add` guarda el momento del alta del device creado. `set-fingerprint` y
  `revoke` no lo cambian.
- **FR-DELETE-002**: Un device dado de alta antes de esta versión, que no tiene momento del alta guardado, toma como
  momento del alta el instante en que el server actualizado a esta versión abre por primera vez la base de datos. Así
  nunca resulta suprimible antes de tiempo.

## Regla de los 7 días

- **FR-DELETE-003**: Un device es suprimible solo si se cumple la definición de suprimible, esté con huella o
  revocado.
- **FR-DELETE-004**: Un device que nunca ha contactado se mide desde su momento del alta: dado de alta hace 10 días
  y sin contacto, es suprimible; dado de alta hace 6 días y sin contacto, no lo es.
- **FR-DELETE-005**: Un device con último contacto se mide desde ese último contacto, sea cual sea su momento del
  alta: visto hace 8 días es suprimible; visto hace 6 días no lo es.

## Ruta de supresión (panel)

`POST /devices/{device}/delete` en el panel. El cuerpo, si lo hay, se ignora. La cabecera de huella no se tiene en
cuenta: con o sin ella, la respuesta es la misma.

- **FR-DELETE-006**: Para un device suprimible, la ruta borra el device y responde `204 No Content`.
- **FR-DELETE-007**: Para un device que existe y no es suprimible, la ruta responde `409 Conflict` y no borra ni
  cambia nada.
- **FR-DELETE-008**: Para un `{device}` que no existe, también uno ya suprimido, la ruta responde `404 Not Found` y no
  borra nada.
- **FR-DELETE-009**: Si la base de datos falla, la ruta responde `503 Service Unavailable`.
- **FR-DELETE-010**: La ruta tiene la misma protección que forzar actualización (`FR-COMMAND-004`): existe solo en el
  panel, tras el login del edge.
- **FR-DELETE-011**: La ruta solo existe en el panel: en el device API recibe `404 Not Found`, con o sin cabecera de
  huella, y no borra nada. Ninguna ruta del device API suprime un device.

## Efecto de la supresión

- **FR-DELETE-012**: Tras una supresión aceptada, el server no guarda ningún dato del device: ni su alta (id, nombre,
  huella, momento del alta, último contacto), ni sus fixes, ni sus muestras, ni sus comandos con sus acks, en ninguna
  tabla.
- **FR-DELETE-013**: La supresión no toca ningún dato de otro device.
- **FR-DELETE-014**: La supresión es todo o nada: si falla en cualquier punto, el device y todos sus datos siguen
  como estaban y la ruta responde `503`.
- **FR-DELETE-015**: La comprobación de suprimible y el borrado son una sola operación. Si un lote del device se
  acepta mientras se pide su supresión, ocurre una de dos: el lote queda guardado y la supresión se rechaza con
  `409`, o la supresión se completa y el lote se rechaza con `401`. Nunca quedan fixes, muestras o comandos de un
  device sin su alta.
- **FR-DELETE-016**: Si el device tiene una conexión de comandos abierta cuando se suprime, el server la cierra.
- **FR-DELETE-017**: Tras la supresión, toda petición del device al device API (`POST /telemetry/{device}`,
  `GET /commands/{device}`, `POST /commands/{device}/ack`, la conexión de comandos) se rechaza exactamente igual que
  la de un device sin alta, con su huella anterior o con cualquier otra.
- **FR-DELETE-018**: Tras la supresión, el device no aparece en `GET /devices`, y `GET /status/{device}`,
  `GET /locations/{device}`, sus paradas y `POST /locations/{device}/refresh` responden `404`. La página de su mapa
  muestra el mensaje de device inexistente (FR-MAP-020).
- **FR-DELETE-019**: Tras la supresión, `atalaya-server device add` con el mismo id, y con la misma huella o con otra,
  crea un device nuevo, sin fixes, muestras, comandos ni último contacto, y con el momento del alta de ese nuevo
  `device add`. La huella del device suprimido queda libre para cualquier alta.

## Listado de devices

`GET /devices` (FR-DEVLIST-001) incluye para cada device el campo booleano `deletable`: si es suprimible según la
hora del server en el momento de la respuesta.

- **FR-DELETE-020**: Cada entrada del listado con `deletable: true` muestra una acción **Suprimir**. Las entradas con
  `deletable: false` no la muestran.
- **FR-DELETE-021**: Pulsar **Suprimir** no borra nada todavía: el panel pide confirmación con un texto que nombra el
  device por su nombre (como texto, nunca como HTML), dice que se borran todos sus datos y que no se puede deshacer, y
  recuerda revocar su certificado en Cloudflare, que el server no revoca.
- **FR-DELETE-022**: Si la persona cancela la confirmación, no se envía ninguna petición y el listado no cambia.
- **FR-DELETE-023**: Si confirma, el panel pide la supresión. Mientras espera la respuesta, la acción de ese device no
  se puede volver a pulsar.
- **FR-DELETE-024**: Con respuesta `204`, el panel vuelve a cargar el listado y el device ya no aparece.
- **FR-DELETE-025**: Con cualquier otra respuesta o un error de red, el panel muestra «No se ha podido suprimir el
  device.» y vuelve a cargar el listado; el device sigue en él si el server no lo borró.

## Documentación

- **FR-DELETE-026**: `server/README.md` documenta `POST /devices/{device}/delete` (listener, regla de los 7 días, qué
  borra y cada código con su causa) y el campo `deletable` de `GET /devices`, con valores de ejemplo evidentes.
- **FR-DELETE-027**: `docs/OPERATIONS.md` explica que la supresión no revoca el certificado del device en la CA de
  Cloudflare y cómo revocarlo allí a mano.

## Flujos

- **Éxito**: el operador abre el listado; un device visto hace 8 días muestra **Suprimir**. Lo pulsa, lee la
  confirmación con el nombre del device, el aviso de borrado sin vuelta atrás y el recordatorio de Cloudflare, y
  confirma. El listado se recarga sin el device; su mapa dice que el device no existe.
- **Device reciente**: un device visto hace 6 días no muestra **Suprimir**; una petición directa de supresión recibe
  `409` y no borra nada.
- **Cancelación**: el operador cancela la confirmación; nada cambia.
- **Error**: la base de datos falla a mitad; la ruta responde `503`, el panel muestra el mensaje de error y el device
  sigue en el listado con todos sus datos.

## Criterios de aceptación

1. Device visto hace 8 días: `deletable: true` y **Suprimir** visible; tras confirmar, desaparece del listado y la
   base de datos no tiene ninguna fila suya en ninguna tabla, mientras los datos de otro device siguen intactos.
2. Device visto hace 6 días, o exactamente hace 7 días: `deletable: false`, sin **Suprimir**; un `POST` directo de
   supresión responde `409` y no borra nada.
3. Device dado de alta hace 10 días que nunca contactó: suprimible; dado de alta hace 6 días sin contacto: no.
4. Device suprimido que envía `POST /telemetry/{device}` con su huella anterior: rechazado igual que un device sin
   alta. Su conexión de comandos abierta se cierra al suprimirlo.
5. Un fallo a mitad de la supresión deja el device y todos sus datos intactos y responde `503`.
6. La ruta de supresión en el device API responde `404` y no borra nada; un device inexistente en el panel responde
   `404`.
7. Tras suprimirlo, `device add` con el mismo id crea un device nuevo sin datos anteriores.
8. Cancelar la confirmación no envía ninguna petición.
9. Los tests y ejemplos usan ids, nombres y huellas de ejemplo evidentes; el repo no contiene huellas ni ubicaciones
   reales.
