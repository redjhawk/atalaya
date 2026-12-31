# Información del device en el modo antirrobo

Origen: issue #204 (padre #143). Se apoya en `anti-theft-mode` (`FR-ANTITHEFT`, #145), `anti-theft-alerts`
(`FR-ANTIALERT`, página del modo antirrobo), `command-queue` (`FR-COMMAND`), `command-websocket` (`FR-WS`) y
`device-deletion` (`FR-DELETE`). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`.
Cambio sensible (adyacente al modo antirrobo): requiere revisión humana.

## Propósito

Durante un robo, la persona del panel ve la batería, la red, el operador, la SIM y el IMEI del device, con la fecha y
la hora de cada respuesta, para localizarlo y para una denuncia. El server pide esta **información del device** al
activarse el modo antirrobo y cada vez que la persona del panel pulsa «Pedir información» con el modo activo. Mientras
el device no responde, la petición queda **pendiente** sin caducar; cada respuesta queda guardada.

## Actores

- **Persona del panel**: ve la información del device y pide otra en la página del modo antirrobo. No hay permisos por
  cuenta (#119): lo que pide se registra como hecho por `panel`.
- **Server**: crea la petición de información al activarse el modo, la envía por la cola de comandos y guarda cada
  respuesta.
- **Device** (en este cambio, un device simulado): recibe la petición por la cola de comandos y responde por el device
  API, identificado por la huella que reenvía el edge.

## Alcance

- Petición automática al activar el modo antirrobo y ruta del panel para pedirla otra vez.
- Comando `REQUEST_DEVICE_INFO` y ruta del device API para responder.
- Rutas del panel para consultar la información actual y todas las respuestas guardadas.
- Bloque «Información del device» en la página del modo antirrobo (`/anti-theft-mode/{device}`).
- Documentación en `server/README.md`.

## Exclusiones

- La respuesta del móvil (siguiente use case de #143): aquí el device es simulado.
- Cambios de SIM y SMS de identificación (otros use cases de #143).
- La vista del historial completo en el panel (#153): aquí las respuestas se guardan y se consultan por una ruta.
- SMS, llamadas o cualquier aviso a los números de aviso por la petición o la respuesta.
- Pedir información sin activación vigente; caducidad de la petición; información periódica sin petición.
- Ocultar o recortar el IMEI o el ICCID: se muestran completos.

## Conceptos

- **Petición de información** (*device info request*): orden del server al device de que le dé su información. Tiene un
  `id` propio, único en el server, quién la pidió (`requested_by`: `server` al activarse el modo, `panel` al pulsar
  «Pedir información») y un estado (`status`): `pending` (pendiente: el device aún no ha respondido), `answered`
  (respondida) o `error` (el device respondió con ack `error` a su comando).
- **Petición actual** de un device: su petición más reciente (por `requested_at` y, a igualdad, por `id`).
- **Respuesta de información** (*device info reply*): lo que el device envía al responder una petición: batería, red,
  operador, SIM e IMEI, con la hora en que el server la recibió. Pertenece a la activación del modo antirrobo vigente
  al recibirla, o a ninguna (historial general del device).
- **Última información**: la respuesta de información más reciente del device (por `received_at` y, a igualdad, por
  `id`), de cualquier activación o de ninguna.
- **No disponible**: un dato que el device no da (falta o es `null` en la respuesta).

Todas las horas son enteros en milisegundos desde la época Unix, reloj del server.

## Objetos

**Petición de información**:

```json
{ "id": 9, "status": "pending", "requested_by": "server", "requested_at": 1700000000000, "ended_at": null }
```

- **FR-DEVINFO-001**: La petición tiene exactamente `id`, `status` (`pending`, `answered` o `error`), `requested_by`
  (`server` o `panel`), `requested_at` (hora en que se creó) y `ended_at` (hora de la respuesta con `answered`, hora del
  ack con `error`, `null` con `pending`).

**Respuesta de información**:

```json
{
  "id": 4,
  "request_id": 9,
  "activation_id": 7,
  "received_at": 1700000060000,
  "battery": { "level": 57, "charging": true },
  "network": { "type": "mobile", "generation": "4G" },
  "operator": "Operador de ejemplo",
  "sim": { "inserted": true, "iccid": "8900000000000000000", "number": "+15555550101" },
  "imei": "000000000000000"
}
```

- **FR-DEVINFO-002**: La respuesta tiene exactamente `id`, `request_id`, `activation_id` (la activación vigente al
  recibirla, con la definición de vigente de FR-ANTITHEFT-032, o `null` si no había ninguna), `received_at` (hora en que
  el server la recibió), `battery` (`level`, `charging`), `network` (`type`, `generation`), `operator`, `sim`
  (`inserted`, `iccid`, `number`) e `imei`. Los objetos `battery`, `network` y `sim` siempre están con todos sus
  campos; cada dato que el device no dio es `null`.
- **FR-DEVINFO-003**: El server guarda y devuelve cada dato tal como lo envió el device: el IMEI, el ICCID y el número
  completos, sin recortar ni enmascarar.

## Pedir la información

### Al activar el modo

- **FR-DEVINFO-004**: Una activación que crea una activación nueva (`201`, FR-ANTITHEFT-001, FR-ANTITHEFT-003, y
  también la hecha desde el device, FR-ANTITHEFT-043) crea una petición de información en `pending` con
  `requested_by` `server` y `requested_at` la hora de la activación, y un comando `REQUEST_DEVICE_INFO` en `pending`
  para el device, salvo que la petición actual ya esté en `pending`: entonces no crea ninguna petición ni ningún
  comando.
- **FR-DEVINFO-005**: No crean ninguna petición: una activación que responde `200` con la vigente (FR-ANTITHEFT-002,
  FR-ANTITHEFT-033), la renovación, la desactivación, la expiración, las peticiones rechazadas y las consultas.
- **FR-DEVINFO-006**: La activación, su petición y su comando se guardan juntos: si la base de datos falla, la
  respuesta es `503` (FR-ANTITHEFT-024) y no queda ni la activación sin su petición ni una petición sin su activación
  o sin su comando.

### Desde el panel: «Pedir información»

`POST /anti-theft/{device}/device-info/request`. El cuerpo, si lo hay, se ignora; la cabecera de huella no se tiene
en cuenta. Vale para un device dado de alta, con huella o revocado.

- **FR-DEVINFO-007**: Con una activación del modo antirrobo vigente y la petición actual que no está en `pending` (o
  sin ninguna), crea una petición en `pending` con `requested_by` `panel` y `requested_at` la hora de la petición, y un
  comando `REQUEST_DEVICE_INFO` en `pending` para el device, y responde `201 Created` con la petición.
- **FR-DEVINFO-008**: Si la petición actual está en `pending` (la haya creado el server o el panel, en la activación
  vigente o antes), no crea ninguna petición ni ningún comando: responde `200 OK` con la petición actual, sin cambios.
  La comprobación del modo va antes: sin activación vigente responde `409` aunque haya una petición en `pending`.
- **FR-DEVINFO-009**: Sin activación vigente (nunca activado, desactivado o con el fin ya pasado, con la misma
  definición de vigente que FR-ANTITHEFT-032), responde `409 Conflict` con un texto que dice que el modo antirrobo no
  está activo, y no crea ni cambia nada: ni petición ni comando. La última información sigue igual.
- **FR-DEVINFO-010**: Peticiones simultáneas para el mismo device (desde el panel, y también con una activación
  simultánea) dejan como mucho una petición en `pending` y un solo `REQUEST_DEVICE_INFO` nuevo; todas las respuestas
  `200`/`201` devuelven el mismo `id` de petición.

### La petición pendiente

- **FR-DEVINFO-011**: Una petición en `pending` no caduca: sigue en `pending`, y su comando se sigue entregando, por
  mucho tiempo que pase, también después de desactivarse o expirar la activación y tras un reinicio del server. Solo
  la cambian la respuesta del device (FR-DEVINFO-016) o el ack `error` de su comando (FR-DEVINFO-021).
- **FR-DEVINFO-012**: Desactivar o expirar el modo no cambia ninguna petición ni su comando.

## Comando `REQUEST_DEVICE_INFO`

- **FR-DEVINFO-013**: `REQUEST_DEVICE_INFO` se representa con exactamente `id`, `type`, `request_id`, `status` y
  `created_at`, en `GET /commands/{device}`, por la conexión de comandos y en la respuesta del ack, como `SOUND_ALARM`
  con su `alarm_id` (FR-ALARM-030).
- **FR-DEVINFO-014**: Se entrega y se confirma con las reglas de cualquier comando: con la conexión de comandos abierta
  se envía por ella en menos de 1 segundo (FR-WS-008); sin ella queda en `pending` y se entrega al abrir la conexión
  (FR-WS-007) o en `GET /commands/{device}` (FR-COMMAND-010); se confirma con un ack por la conexión o por HTTP
  (FR-COMMAND-015 a FR-COMMAND-019). Entregarlo no cambia la petición.
- **FR-DEVINFO-015**: No cuenta como pendiente para ningún otro comando (forzar actualización, `UPDATE_CALL_POLICY`,
  `LOCK`/`UNLOCK`, `ANTI_THEFT_CHANGED`, `RELOAD_ANTI_THEFT`, `SOUND_ALARM`, `STOP_ALARM`), ni esos para la petición de
  información. Solo se crea para el device de la petición.

## Responder (device API)

`POST /device-info/{device}/replies`, con la identidad del device como en FR-ANTITHEFT-017 y FR-ANTITHEFT-019. Cuerpo
JSON:

```json
{
  "request_id": 9,
  "battery": { "level": 57, "charging": true },
  "network": { "type": "mobile", "generation": "4G" },
  "operator": "Operador de ejemplo",
  "sim": { "inserted": true, "iccid": "8900000000000000000", "number": "+15555550101" },
  "imei": "000000000000000"
}
```

| Campo | Regla |
| --- | --- |
| `request_id` | Entero mayor o igual que 1. Obligatorio. |
| `battery` | Objeto. Opcional: si falta o es `null`, todos sus datos son no disponibles. |
| `battery.level` | Entero entre 0 y 100, ambos incluidos (porcentaje), o `null`. Opcional. |
| `battery.charging` | Booleano o `null`. Opcional. |
| `network` | Objeto. Opcional, como `battery`. |
| `network.type` | `wifi`, `mobile` (datos móviles) o `null`. Opcional. |
| `network.generation` | `2G`, `3G`, `4G` o `5G`, o `null`. Opcional; debe faltar o ser `null` si `type` no es `mobile`. |
| `operator` | Texto de 1 a 64 caracteres, o `null`. Opcional. |
| `sim` | Objeto. Opcional, como `battery`. |
| `sim.inserted` | Booleano o `null`. Opcional. |
| `sim.iccid` | Texto de 1 a 32 caracteres, o `null`. Opcional; debe faltar o ser `null` si `inserted` es `false`. |
| `sim.number` | Texto de 1 a 32 caracteres, o `null`. Opcional; debe faltar o ser `null` si `inserted` es `false`. |
| `imei` | Texto de 1 a 32 caracteres, o `null`. Opcional. |

Los campos desconocidos se ignoran.

- **FR-DEVINFO-016**: Con la identidad correcta y un cuerpo válido cuya `request_id` es una petición del device en
  `pending`, guarda una respuesta con `received_at` la hora de la petición HTTP, `activation_id` la activación vigente
  en ese instante (o `null`) y los datos enviados (los que faltan, `null`); deja la petición en `answered` con
  `ended_at` esa misma hora; y responde `201 Created` con la respuesta. Responde igual con la petición en `pending`
  aunque su comando no se haya entregado todavía; ese comando, si sigue en `pending`, queda anulado (no se entrega
  nunca y su ack recibe `404`, FR-COMMAND-018).
- **FR-DEVINFO-017**: Una respuesta que llega sin activación vigente (por ejemplo 3 horas después, con el modo ya
  terminado) se guarda igual, con `activation_id` `null`: queda en el historial general del device y pasa a ser la
  última información.
- **FR-DEVINFO-018**: Si la petición ya está en `answered`, responde `200 OK` con la respuesta ya guardada para ella y
  no guarda otra ni cambia nada, aunque el cuerpo traiga otros datos (gana la primera; un reintento no falla). Si está
  en `error`, responde `409 Conflict` y no cambia nada.
- **FR-DEVINFO-019**: Se rechaza con `400 Bad Request`, sin cambiar nada, un cuerpo que no es JSON o no es un objeto, o
  que no cumple la tabla: sin `request_id` entero mayor o igual que 1, un dato de un tipo o un valor distinto de los
  permitidos, un texto vacío o más largo que su límite, `generation` sin `type` `mobile`, o `iccid` o `number` con
  `inserted` `false`.
- **FR-DEVINFO-020**: Una `request_id` que no existe o que es de otro device recibe `404 Not Found`; las dos respuestas
  son idénticas. El cuerpo se valida antes de buscar la petición: un cuerpo inválido recibe `400` aunque su
  `request_id` no exista. Sin identidad correcta (sin cabecera de huella, huella desconocida, huella de otro device, `{device}`
  que no existe, device revocado) responde `401 Unauthorized`, idéntico al de `POST /telemetry/{device}`, antes de
  mirar el cuerpo, y no cambia nada.

### Ack del comando

- **FR-DEVINFO-021**: El ack `error` de un `REQUEST_DEVICE_INFO` cuya petición está en `pending` deja la petición en
  `error` con `ended_at` la hora del ack; con el modo vigente, «Pedir información» puede crear otra (FR-DEVINFO-007).
  El ack `ok` no cambia la petición: sigue en `pending` hasta la respuesta. Un ack de un comando cuya petición ya está
  en `answered` o en `error` sigue las reglas del ack (FR-COMMAND-015 a FR-COMMAND-019) para el comando, pero no cambia
  la petición.

### Lo que no hace

- **FR-DEVINFO-022**: Pedir la información y responderla no mandan SMS ni hacen llamadas: no crean `RELOAD_ANTI_THEFT`
  ni `ANTI_THEFT_CHANGED`, no registran ningún evento del modo ni ningún aviso del modo antirrobo. La activación sigue
  creando sus comandos de siempre (FR-ANTITHEFT-044, FR-ANTIALERT-022), y ninguno más por la petición salvo el
  `REQUEST_DEVICE_INFO`.
- **FR-DEVINFO-023**: La respuesta no cambia el último contacto del device, ni su estado del device (FR-STATUS), ni sus
  muestras ni sus fixes.

## Consultas (panel)

La cabecera de huella no se tiene en cuenta. No cambian nada.

- **FR-DEVINFO-024**: `GET /anti-theft/{device}/device-info` responde `200 OK` con
  `{"request": <petición actual>, "reply": <última información>}`; cada uno es `null` si no hay ninguno.
- **FR-DEVINFO-025**: `GET /anti-theft/{device}/device-info/replies` responde `200 OK` con `{"replies": [...]}`: todas
  las respuestas de información del device, de la más reciente a la más antigua por `received_at` (y, a igualdad, por
  `id` descendente), cada una con su `activation_id` (`null` en el historial general). Sin respuestas,
  `{"replies": []}`.
- **FR-DEVINFO-026**: Lo que devuelven las consultas coincide con la última respuesta de «Pedir información», de la
  activación y de la respuesta del device, y con el efecto de los acks ya aceptados.
- **FR-DEVINFO-027**: El objeto activación de `FR-ANTITHEFT` (también en `history`) sigue con sus seis campos: la
  petición y las respuestas no se añaden a él.

## Devices, errores y listeners

- **FR-DEVINFO-028**: Un `{device}` que no existe recibe `404 Not Found` en las rutas del panel de este cambio y no se
  crea nada.
- **FR-DEVINFO-029**: Las peticiones y respuestas de un device no afectan a las de otro.
- **FR-DEVINFO-030**: Si la base de datos falla, las rutas de este cambio responden `503 Service Unavailable` y no
  queda nada a medias: ni una petición sin su comando, ni una respuesta guardada con la petición en `pending`, ni una
  petición en `answered` sin su respuesta, ni un ack que cambia el comando sin la petición, ni al revés.
- **FR-DEVINFO-031**: `POST /anti-theft/{device}/device-info/request`, `GET /anti-theft/{device}/device-info` y
  `GET /anti-theft/{device}/device-info/replies` solo existen en el panel: en el device API reciben `404 Not Found`,
  con o sin cabecera de huella, y no crean ni cambian nada.
- **FR-DEVINFO-032**: `POST /device-info/{device}/replies` solo existe en el device API: en el panel recibe
  `404 Not Found`, con o sin cabecera de huella, y no cambia nada.
- **FR-DEVINFO-033**: Las peticiones y las respuestas son datos del device a efectos de la supresión (FR-DELETE-012):
  tras suprimirlo no queda ninguna, y un `device add` posterior con el mismo id empieza con `{"request": null,
  "reply": null}` y `{"replies": []}`. La purga de la retención no las borra, por antiguas que sean.

## Página del modo antirrobo: bloque «Información del device»

- **FR-DEVINFO-034**: La página del modo antirrobo (FR-ANTIALERT-057) tiene un bloque «Información del device». Con el
  modo activo muestra el botón «Pedir información»; con el modo inactivo no lo muestra. El resto del bloque se muestra
  siempre, con el modo activo o inactivo.
- **FR-DEVINFO-035**: El bloque muestra el estado de la petición actual:
  - sin petición: «Información: sin pedir»;
  - `pending`: «Información: pendiente»;
  - `answered`: «Información: recibida»;
  - `error`: «Información: el device no pudo darla».
- **FR-DEVINFO-036**: Debajo muestra la última información, también mientras la petición actual está pendiente o en
  error. Sin ninguna respuesta: «Sin información recibida». Con ella, la fecha y la hora de `received_at` en la zona del
  navegador, «Recibida el dd/mm/aaaa a las hh:mm:ss», y una línea por dato:
  - «Batería: N %»;
  - «Cargando: sí» o «Cargando: no»;
  - «Red: wifi» o «Red: datos móviles»;
  - «Tipo de red: 4G» (el valor de `generation`);
  - «Operador: …»;
  - «SIM: insertada» o «SIM: no insertada»;
  - «ICCID: …», «Número: …» e «IMEI: …», completos.
  Un dato `null` se muestra como «<etiqueta>: no disponible» (por ejemplo «ICCID: no disponible»). Los textos que envía
  el device se muestran literalmente, como texto, nunca como HTML.
- **FR-DEVINFO-037**: Mientras espera la respuesta de «Pedir información», el botón no se puede pulsar. Tras la
  respuesta (`201` o `200`), la página muestra la petición devuelta («Información: pendiente») y sigue mostrando la
  última información. Un `409` muestra su texto (el modo antirrobo no está activo); otro fallo, «No se pudo pedir la
  información»; el estado mostrado no cambia.
- **FR-DEVINFO-038**: El bloque se actualiza con la consulta de la página cada 10 s con la pestaña visible
  (FR-ANTIALERT-066), y tras activar, renovar o desactivar desde la página: tras activar muestra la petición creada al
  activarse; al desactivarse el modo el botón desaparece y la última información sigue visible. Si falla su carga, la
  página dice que no se pudo cargar la información del device y lo demás sigue funcionando (FR-ANTIALERT-067).

## Documentación y datos de ejemplo

- **FR-DEVINFO-039**: `server/README.md` documenta la petición de información (cuándo se crea, que no caduca, que no se
  duplica mientras hay una pendiente), sus estados, el comando `REQUEST_DEVICE_INFO` con `request_id`, la ruta de
  respuesta del device con sus campos y reglas, la respuesta guardada con `activation_id` (historial del modo o
  general), las rutas del panel con su listener, que no avisa por SMS ni llamada, y cada código de respuesta con su
  causa, con valores de ejemplo evidentes.
- **FR-DEVINFO-040**: Los tests y la documentación usan ids, huellas, IMEI, ICCID, números y horas de ejemplo
  evidentes; el repo no contiene ninguno real.

## Flujos

- **Activar y responder**: la persona del panel activa el modo → «Información: pendiente», un `REQUEST_DEVICE_INFO`
  para el device; el device lo recibe y responde → «Información: recibida» con la batería, la red, el operador, la SIM
  y el IMEI y la hora de recepción.
- **Volver a pedir**: con el modo activo, «Pedir información» → `201`, «pendiente», la información anterior sigue
  visible con su fecha; pulsarlo otra vez → `200`, la misma petición; el device responde → los datos nuevos con la
  nueva hora.
- **Device sin red**: «Pedir información» → «pendiente»; se desactiva el modo; 3 horas después el device responde → la
  respuesta se guarda con `activation_id` `null` y se muestra como última información.
- **Dato que falta**: el device responde sin ICCID → «ICCID: no disponible».
- **Modo inactivo**: `POST /anti-theft/{device}/device-info/request` → `409`, ninguna petición ni comando nuevo; la
  página no muestra el botón y sigue mostrando la última información.
- **Error**: el device responde con ack `error` al comando → «Información: el device no pudo darla»; con el modo
  activo se puede volver a pulsar «Pedir información».

## Criterios de aceptación

Con el reloj del server controlado por la prueba donde interviene el paso del tiempo:

1. Activar el modo (`201`, desde el panel o el device) deja una petición `pending` de `server` y un
   `REQUEST_DEVICE_INFO` con su `request_id`; activar con una vigente, renovar, desactivar y expirar no crean ninguna;
   con una petición ya `pending`, activar no crea otra.
2. Con el modo vigente, «Pedir información» responde `201` con una petición `pending` de `panel`; repetirlo con una
   petición `pending` responde `200` con la misma y no crea ningún comando; peticiones simultáneas dejan una sola.
3. Sin activación vigente, «Pedir información» responde `409` y no crea petición ni comando.
4. La respuesta del device a una petición `pending` responde `201`, la deja `answered` y guarda la respuesta con
   `received_at`, sus datos y el `activation_id` vigente; repetirla responde `200` con la primera, sin guardar otra.
5. Una petición `pending` sigue `pending` tras desactivar el modo y tras pasar 3 horas; la respuesta entonces se guarda
   con `activation_id` `null` y es la última información.
6. Un dato que falta o es `null` se guarda como `null` y la página lo muestra «no disponible» («ICCID: no disponible»);
   el IMEI y el ICCID se devuelven y se muestran completos.
7. Cuerpos inválidos `400`, petición ajena o inexistente `404`, identidad incorrecta `401` idéntico al de telemetría;
   una respuesta a una petición en `error` `409`.
8. El ack `error` deja la petición en `error`; el ack `ok` no la cambia.
9. Pedir y responder no crean `RELOAD_ANTI_THEFT` ni `ANTI_THEFT_CHANGED` ni avisos, y la respuesta no cambia el
   último contacto.
10. Cada ruta existe solo en su listener; un device inexistente recibe `404` en el panel; suprimir el device borra sus
    peticiones y respuestas; la purga no las borra.
11. En el navegador, la página muestra «Pedir información» solo con el modo activo, los estados de FR-DEVINFO-035 y la
    última información con su fecha y hora, también mientras hay una petición pendiente y con el modo inactivo.
