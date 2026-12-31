# Alarma del modo antirrobo: hacer sonar y parar desde el panel

Origen: issue #199 (padre #142). Se apoya en `anti-theft-mode` (`FR-ANTITHEFT`, #145), `anti-theft-alerts`
(`FR-ANTIALERT`, página del modo antirrobo), `command-queue` (`FR-COMMAND`), `command-websocket` (`FR-WS`) y
`device-deletion` (`FR-DELETE`). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`.
Cambio sensible (adyacente al SOS y al modo antirrobo): requiere revisión humana.

## Propósito

Con el modo antirrobo de un device vigente, la persona del panel hace sonar a todo volumen el móvil (la **alarma**) para
encontrarlo o espantar a quien lo tenga, y la para. El panel muestra en todo momento el **estado de la alarma** tal como
lo confirma el device: el server nunca da por hecho que suena o que paró sin que el device lo diga, salvo cuando la
orden no llegó a entregarse. Cada alarma queda registrada.

## Actores

- **Persona del panel**: hace sonar y para la alarma y ve su estado en la página del modo antirrobo. No hay permisos por
  cuenta (#119): lo que pide se registra como hecho por `panel`.
- **Server**: crea las órdenes `SOUND_ALARM` y `STOP_ALARM`, las anula o las deja caducar, manda `STOP_ALARM` al
  cerrarse la activación, y guarda el estado y el registro de cada alarma.
- **Device** (en este cambio, un device simulado): recibe las órdenes por la cola de comandos, las confirma con su ack
  e informa por el device API de que la alarma paró por otro motivo y de los intentos de PIN fallidos.

## Alcance

- Rutas del panel para hacer sonar, parar y consultar la alarma, y su registro.
- Comandos `SOUND_ALARM` y `STOP_ALARM`, y la ruta del device API de los informes de la alarma.
- Bloque «Alarma» en la página del modo antirrobo (`/anti-theft-mode/{device}`).
- Documentación en `server/README.md`.

## Exclusiones

- La sirena en el móvil (siguiente use case de #142): aquí el device es simulado.
- El PIN de alarma y pararla desde el móvil (use cases 3 y 4 de #142). El server solo recibe lo que el device informe.
- Hacerla sonar con el modo antirrobo sin activación vigente; flash, pantalla o sonido personalizado.
- La vista del historial en el panel (#153): aquí la alarma solo se registra y se consulta por una ruta.
- SMS, llamadas o cualquier aviso a los números de aviso por la alarma.
- Duración configurable: siempre 15 minutos.

## Conceptos

- **Alarma** (*alarm*): cada vez que la persona del panel pide hacer sonar el device y el server crea una orden nueva.
  Pertenece a la activación del modo antirrobo vigente en ese momento. Tiene un `id` propio, único en el server.
- **Alarma actual** de un device: su alarma más reciente (por `requested_at` y, a igualdad, por `id`), sea de la
  activación vigente o de una cerrada.
- **Estado de la alarma** (`status`): `pending` (pendiente: la orden de hacer sonar existe y el device aún no la ha
  confirmado), `ringing` (sonando: el device confirmó con ack `ok`), `stopped` (parada) o `error` (el device respondió
  con ack `error` a la orden de hacer sonar).
- **Motivo de parada** (`stop_reason`): `panel` («desde el panel»), `timeout` («a los 15 minutos»), `pin` («con el PIN
  en el móvil»), `mode_ended` («por fin del modo») o `expired_undelivered` («caducada sin entregar»).
- **Entregada**: la orden `SOUND_ALARM` de la alarma salió hacia el device (su comando pasó de `pending` a `sent`, por
  `GET /commands/{device}` o por la conexión de comandos).
- **Caducidad de la orden**: 15 minutos (900 000 ms) desde `requested_at`. Una orden `SOUND_ALARM` no entregada en ese
  plazo ya no se entrega.
- **Duración de la sirena**: 15 minutos desde que empezó a sonar; la cuenta el device. `ends_at` es `started_at` más
  900 000 ms.

Todas las horas son enteros en milisegundos desde la época Unix, reloj del server, salvo el `at` de un intento de PIN
fallido, que es del reloj del device.

## Objeto alarma

```json
{
  "id": 3,
  "activation_id": 7,
  "status": "ringing",
  "requested_by": "panel",
  "requested_at": 1700000000000,
  "started_at": 1700000005000,
  "ends_at": 1700000905000,
  "ended_at": null,
  "stop_reason": null,
  "stop_request": { "by": "panel", "at": 1700000300000, "status": "sent" },
  "pin_failures": [ { "at": 1700000100000 } ]
}
```

- **FR-ALARM-001**: El objeto alarma tiene exactamente estos campos:
  - `id`, `activation_id` (la activación vigente al pedirla), `status` y `requested_by` (siempre `panel`);
  - `requested_at`: hora en que se pidió hacerla sonar;
  - `started_at`: hora del ack `ok` de su `SOUND_ALARM`; `null` si nunca sonó;
  - `ends_at`: `started_at` + 900 000; `null` si `started_at` es `null`;
  - `ended_at`: hora en que pasó a `stopped` o a `error`; `null` en `pending` y `ringing`;
  - `stop_reason`: el motivo de parada con `stopped`; `null` en los demás estados;
  - `stop_request`: la orden de parar más reciente de la alarma, `{by, at, status}`, con `by` `panel` (pulsó «Parar»)
    o `server` (fin del modo), `at` la hora en que se creó y `status` el estado de su comando `STOP_ALARM` (`pending`,
    `sent`, `ok`, `error`); `null` si nunca se creó ninguna;
  - `pin_failures`: los intentos de PIN fallidos informados por el device, por `at` ascendente; `[]` sin ninguno.

## Hacer sonar (panel)

`POST /anti-theft/{device}/alarm/sound`. El cuerpo, si lo hay, se ignora; la cabecera de huella no se tiene en cuenta.

- **FR-ALARM-002**: Con una activación del modo antirrobo vigente y sin alarma actual en `pending` ni en `ringing`, crea
  una alarma en `pending` (`requested_by` `panel`, `requested_at` la hora de la petición, de la activación vigente) y un
  comando `SOUND_ALARM` en `pending` para el device, y responde `201 Created` con la alarma.
- **FR-ALARM-003**: Si la alarma actual está en `pending` o en `ringing` (sea de la activación vigente o de una
  cerrada), no crea ninguna alarma ni ningún comando: responde `200 OK` con la alarma actual, sin cambios.
- **FR-ALARM-004**: Sin activación vigente (nunca activado, desactivado o con el fin ya pasado, con la misma definición
  de vigente que FR-ANTITHEFT-032), responde `409 Conflict` con un texto que dice que el modo antirrobo no está activo,
  y no crea ni cambia nada: ni alarma ni comando.
- **FR-ALARM-005**: Tras una alarma en `stopped` o en `error`, hacer sonar con el modo vigente crea otra alarma con otro
  `id` (`201`); la anterior no cambia.
- **FR-ALARM-006**: Peticiones simultáneas para el mismo device dejan como mucho una alarma en `pending` o `ringing` y un
  solo `SOUND_ALARM` nuevo; todas las respuestas devuelven el mismo `id` de alarma.

## Entrega, caducidad y confirmación de la orden de hacer sonar

- **FR-ALARM-007**: `SOUND_ALARM` se entrega con las reglas de cualquier comando: con la conexión de comandos abierta se
  envía por ella en menos de 1 segundo (FR-WS-008); sin ella queda en `pending` y se entrega al abrir la conexión
  (FR-WS-007) o en `GET /commands/{device}` (FR-COMMAND-010). Entregarla no cambia el estado de la alarma: sigue
  `pending` hasta el ack.
- **FR-ALARM-008**: Una orden `SOUND_ALARM` en `pending` cuando llega su caducidad (`requested_at` + 900 000) ya no se
  entrega nunca: ni por `GET /commands/{device}` ni por la conexión de comandos, tampoco en el instante exacto de la
  caducidad. Queda anulada (deja de existir, como en FR-LOCK-039; su ack recibe `404`) y la alarma pasa a `stopped` con
  `stop_reason` `expired_undelivered` y `ended_at` igual a `requested_at` + 900 000.
- **FR-ALARM-009**: El server registra la caducidad por sí solo como mucho 1 minuto después de llegar, sin ninguna
  petición; si estaba parado, al arrancar la alarma aparece caducada con `ended_at` igual a `requested_at` + 900 000, no
  la hora del arranque. Una orden entregada antes de su caducidad no caduca: un device que vuelve a los 10 minutos la
  recibe y la confirma con normalidad.
- **FR-ALARM-010**: El ack `ok` de un `SOUND_ALARM` (por HTTP o por la conexión, FR-COMMAND-015, FR-WS-014) deja la
  alarma en `ringing` con `started_at` la hora del ack y `ends_at` 15 minutos después, si estaba en `pending`.
- **FR-ALARM-011**: El ack `error` de un `SOUND_ALARM` deja la alarma en `error` con `ended_at` la hora del ack, si
  estaba en `pending`.
- **FR-ALARM-012**: Un ack de un `SOUND_ALARM` cuya alarma ya está en `stopped` o en `error` sigue las reglas del ack
  (FR-COMMAND-015 a FR-COMMAND-019) para el comando, pero no cambia la alarma.

## Parar (panel)

`POST /anti-theft/{device}/alarm/stop`. Cuerpo y cabecera de huella como en hacer sonar. Actúa sobre la alarma actual.

- **FR-ALARM-013**: Con el modo vigente y la alarma actual en `pending` con su `SOUND_ALARM` aún no entregado, anula ese
  `SOUND_ALARM` (no se entrega nunca; su ack recibe `404`), deja la alarma en `stopped` con `stop_reason` `panel` y
  `ended_at` la hora de la petición, no crea ningún `STOP_ALARM` y responde `200 OK` con la alarma.
- **FR-ALARM-014**: Con el modo vigente y la alarma actual en `ringing`, o en `pending` con su `SOUND_ALARM` ya
  entregado, crea un comando `STOP_ALARM` en `pending` para el device, fija `stop_request` a `{by: "panel", at: <hora de
  la petición>, status: "pending"}` y responde `200 OK` con la alarma, cuyo `status` no cambia hasta que el device
  confirma (FR-ALARM-017).
- **FR-ALARM-015**: Si la alarma actual ya tiene un `STOP_ALARM` en `pending` o en `sent`, no crea otro: responde
  `200 OK` con la alarma, sin cambios. Tras un ack `error` del `STOP_ALARM`, pulsar «Parar» otra vez crea uno nuevo.
- **FR-ALARM-016**: Sin activación vigente, o sin alarma actual en `pending` ni en `ringing`, responde `409 Conflict`
  con un texto que dice cuál de los dos casos es (el modo antirrobo no está activo / no hay alarma que parar), y no crea
  ni cambia nada.
- **FR-ALARM-017**: El ack `ok` de un `STOP_ALARM` deja su alarma en `stopped`, si estaba en `pending` o en `ringing`,
  con `ended_at` la hora del ack y `stop_reason` `panel` si `stop_request.by` es `panel` o `mode_ended` si es `server`.
  El ack `error` de un `STOP_ALARM` no cambia el estado de la alarma. En los dos casos `stop_request.status` pasa a ser
  el del comando.
- **FR-ALARM-018**: Si la alarma pasa a `ringing` (ack `ok` de su `SOUND_ALARM`) después de crearse su `STOP_ALARM`,
  queda `ringing` hasta el ack `ok` del `STOP_ALARM` o un informe de parada.

## Fin del modo

- **FR-ALARM-019**: Al cerrarse una activación (desactivación FR-ANTITHEFT-007 o expiración FR-ANTITHEFT-009, también
  la registrada al arrancar el server), si su alarma actual está en `pending` con el `SOUND_ALARM` sin entregar, ese
  `SOUND_ALARM` queda anulado (no se entrega nunca) y la alarma pasa a `stopped` con `stop_reason` `mode_ended` y
  `ended_at` la hora del cierre (`ended_at` de la activación).
- **FR-ALARM-020**: Al cerrarse una activación, si su alarma actual está en `ringing`, o en `pending` con el
  `SOUND_ALARM` ya entregado, el server crea un `STOP_ALARM` con `stop_request.by` `server`, salvo que la alarma ya
  tenga uno en `pending` o en `sent` (entonces no crea otro y `stop_request` no cambia). La alarma sigue en su estado
  hasta que el device confirma (FR-ALARM-017) o informa de la parada (FR-ALARM-024).
- **FR-ALARM-021**: El cierre de la activación y lo que hace a su alarma se guardan juntos: si la base de datos falla,
  ni el cierre queda sin su efecto en la alarma ni al revés. FR-ANTITHEFT-047 no se aplica a `STOP_ALARM`: la
  expiración no crea `ANTI_THEFT_CHANGED`, pero sí el `STOP_ALARM` de esta regla.

## Anulación al terminar

- **FR-ALARM-022**: Cuando una alarma pasa a `stopped` o a `error` por cualquier vía, sus comandos `SOUND_ALARM` y
  `STOP_ALARM` aún en `pending` quedan anulados: no se entregan nunca y su ack recibe `404` (FR-COMMAND-018).
- **FR-ALARM-023**: Una alarma en `stopped` o en `error` no vuelve a cambiar de estado, ni de `ended_at` ni de
  `stop_reason`: solo puede recibir intentos de PIN fallidos (FR-ALARM-026).

## Informes del device (device API)

`POST /anti-theft-alarm/{device}/reports`, con la identidad del device como en FR-ANTITHEFT-017 y FR-ANTITHEFT-019.
Cuerpo JSON, uno de:

```json
{ "alarm_id": 3, "type": "STOPPED", "reason": "timeout" }
{ "alarm_id": 3, "type": "PIN_FAILED", "at": 1700000100000 }
```

- **FR-ALARM-024**: Un `STOPPED` con `reason` `timeout`, `pin` o `mode_ended` sobre una alarma del device en `ringing`,
  o en `pending` con su `SOUND_ALARM` ya entregado, la deja en `stopped` con ese `stop_reason` y `ended_at` la hora en
  que el server recibe el informe, y responde `200 OK` con `{"alarm_id": <id>, "status": "stopped"}`.
- **FR-ALARM-025**: Un `STOPPED` sobre una alarma ya en `stopped` responde `200 OK` con el mismo objeto y no cambia
  nada (gana el primer motivo; un reintento no falla). Un `STOPPED` sobre una alarma en `error`, o en `pending` con su
  `SOUND_ALARM` sin entregar, responde `409 Conflict` y no cambia nada.
- **FR-ALARM-026**: Un `PIN_FAILED` sobre una alarma del device cuyo `SOUND_ALARM` se entregó (en cualquier estado salvo
  `pending` sin entregar) añade a `pin_failures` un intento con ese `at`, sin cambiar el estado, y responde `200 OK` con
  `{"alarm_id": <id>, "status": <estado de la alarma>}`. Repetir un `PIN_FAILED` con el mismo `at` no añade otro. Sobre
  una alarma con el `SOUND_ALARM` sin entregar responde `409 Conflict` y no cambia nada.
- **FR-ALARM-027**: Se rechaza con `400 Bad Request`, sin cambiar nada, un cuerpo que no es JSON, sin `alarm_id` entero
  mayor o igual que 1, con un `type` distinto de `STOPPED` y `PIN_FAILED`, un `STOPPED` sin `reason` o con un `reason`
  distinto de `timeout`, `pin` y `mode_ended` (el device nunca informa `panel` ni `expired_undelivered`), o un
  `PIN_FAILED` sin `at` entero mayor o igual que 0.
- **FR-ALARM-028**: Un `alarm_id` que no existe o que es de otro device recibe `404 Not Found`; las dos respuestas son
  idénticas.
- **FR-ALARM-029**: Sin identidad correcta (sin cabecera de huella, huella desconocida, huella de otro device, `{device}`
  que no existe, device revocado) responde `401 Unauthorized`, idéntico al de `POST /telemetry/{device}`, antes de mirar
  el cuerpo, y no cambia nada. Los informes no cambian el último contacto.

## Comandos

- **FR-ALARM-030**: `SOUND_ALARM` y `STOP_ALARM` se representan con exactamente `id`, `type`, `alarm_id`, `status` y
  `created_at`, en `GET /commands/{device}`, por la conexión de comandos y en la respuesta del ack, como `LOCK` con su
  `reason` (FR-LOCK).
- **FR-ALARM-031**: Se entregan y se confirman con las reglas de cualquier comando (FR-COMMAND-010 a FR-COMMAND-019,
  FR-WS-007 a FR-WS-018), con la excepción de la caducidad (FR-ALARM-008) y las anulaciones (FR-ALARM-013,
  FR-ALARM-019, FR-ALARM-022).
- **FR-ALARM-032**: No cuentan como pendientes para ningún otro comando (forzar actualización, `UPDATE_CALL_POLICY`,
  `LOCK`/`UNLOCK`, `ANTI_THEFT_CHANGED`, `RELOAD_ANTI_THEFT`), ni esos para la alarma.
- **FR-ALARM-033**: Hacer sonar y parar la alarma no crean `RELOAD_ANTI_THEFT` ni `ANTI_THEFT_CHANGED`, no registran
  ningún evento del modo ni ningún aviso del modo antirrobo, y no mandan SMS ni hacen llamadas a los números de aviso.

## Consultas (panel)

La cabecera de huella no se tiene en cuenta. No cambian nada.

- **FR-ALARM-034**: `GET /anti-theft/{device}/alarm` responde `200 OK` con `{"alarm": <alarma actual>}`, o
  `{"alarm": null}` si el device no tiene ninguna alarma.
- **FR-ALARM-035**: `GET /anti-theft/{device}/alarms` responde `200 OK` con `{"alarms": [...]}`: todas las alarmas del
  device, de todas sus activaciones, de la más reciente a la más antigua por `requested_at` (y, a igualdad, por `id`
  descendente), cada una con su `activation_id`: quién la pidió, cuándo empezó a sonar, cuándo y por qué paró y sus
  intentos de PIN fallidos. Sin alarmas, `{"alarms": []}`.
- **FR-ALARM-036**: Lo que devuelven las consultas coincide con la última respuesta de hacer sonar o parar y con el
  efecto de los acks e informes ya aceptados.
- **FR-ALARM-037**: El objeto activación de `FR-ANTITHEFT` (también en `history`) sigue con sus seis campos: la alarma
  no se añade a él.

## Devices, errores y listeners

- **FR-ALARM-038**: Un `{device}` que no existe recibe `404 Not Found` en las rutas del panel de este cambio y no se crea
  nada. Valen para un device dado de alta, con huella o revocado.
- **FR-ALARM-039**: Las alarmas de un device no afectan a las de otro; sus comandos solo se crean para ese device.
- **FR-ALARM-040**: Si la base de datos falla, las rutas de este cambio responden `503 Service Unavailable` y no queda
  nada a medias: ni una alarma sin su `SOUND_ALARM`, ni un `STOP_ALARM` sin su `stop_request`, ni un ack que cambia el
  comando sin la alarma, ni al revés.
- **FR-ALARM-041**: `POST /anti-theft/{device}/alarm/sound`, `/alarm/stop`, `GET /anti-theft/{device}/alarm` y
  `GET /anti-theft/{device}/alarms` solo existen en el panel: en el device API reciben `404 Not Found`, con o sin
  cabecera de huella, y no crean ni cambian nada.
- **FR-ALARM-042**: `POST /anti-theft-alarm/{device}/reports` solo existe en el device API: en el panel recibe
  `404 Not Found`, con o sin cabecera de huella, y no cambia nada.
- **FR-ALARM-043**: Las alarmas son datos del device a efectos de la supresión (FR-DELETE-012): tras suprimirlo no queda
  ninguna, y un `device add` posterior con el mismo id empieza con `{"alarms": []}`. La purga de la retención no las
  borra.

## Página del modo antirrobo: bloque «Alarma»

- **FR-ALARM-044**: La página del modo antirrobo (FR-ANTIALERT-057) tiene un bloque «Alarma». Con el modo activo muestra
  los botones «Hacer sonar» y «Parar»; con el modo inactivo no muestra ninguno de los dos.
- **FR-ALARM-045**: El bloque muestra el estado de la alarma actual:
  - sin alarma: «Sin alarma»;
  - `pending`: «Pendiente: esperando a que el device la reciba»;
  - `ringing`: «Sonando, quedan N min», con N los minutos que faltan hasta `ends_at` por el reloj del navegador,
    redondeados hacia arriba (15 justo al empezar); pasado `ends_at` sin que el device informe: «Sonando: debía
    pararse a las HH:MM»;
  - `stopped`: «Parada: <motivo>», con «desde el panel», «a los 15 minutos», «con el PIN en el móvil», «por fin del
    modo» o «caducada sin entregar», y la hora de `ended_at`;
  - `error`: «Error: el device no pudo hacerla sonar».
  Con `stop_request` en `pending` o `sent` y la alarma en `pending` o `ringing`, añade «Parada pedida, esperando al
  device»; con `stop_request` en `error`, «El device no pudo pararla». El estado de la alarma actual se muestra también
  con el modo inactivo.
- **FR-ALARM-046**: Mientras espera la respuesta de «Hacer sonar» o «Parar», ninguno de los dos se puede pulsar. Tras la
  respuesta, la página muestra la alarma devuelta. Un `409` muestra su texto (el modo antirrobo no está activo / no hay
  alarma que parar); otro fallo, «No se pudo hacer sonar» o «No se pudo parar»; el estado mostrado no cambia.
- **FR-ALARM-047**: La alarma se actualiza con la consulta de la página cada 10 s con la pestaña visible
  (FR-ANTIALERT-066), y tras activar, renovar o desactivar desde la página: al desactivarse el modo los botones
  desaparecen. Si falla su carga, la página dice que no se pudo cargar la alarma y lo demás sigue funcionando
  (FR-ANTIALERT-067).

## Documentación y datos de ejemplo

- **FR-ALARM-048**: `server/README.md` documenta las rutas de este cambio con su listener, el objeto alarma, los estados
  y los motivos de parada, los comandos `SOUND_ALARM` y `STOP_ALARM` con `alarm_id`, la caducidad de 15 minutos de la
  orden no entregada, los 15 minutos de la sirena, el `STOP_ALARM` al cerrarse la activación, el cuerpo de los informes,
  que la alarma no avisa por SMS ni llamada, y cada código de respuesta con su causa, con valores de ejemplo evidentes.
- **FR-ALARM-049**: Los tests y la documentación usan ids, huellas y horas de ejemplo evidentes.

## Flujos

- **Sonar y parar**: modo activo, device conectado; «Hacer sonar» → `201`, «Pendiente»; el device recibe `SOUND_ALARM`
  y confirma `ok` → «Sonando, quedan 15 min»; «Parar» → `STOP_ALARM`, «Parada pedida»; el device confirma `ok` →
  «Parada: desde el panel».
- **Device sin red**: «Hacer sonar»; el device vuelve a los 10 min, recibe la orden y confirma → sonando. Si vuelve a los
  16 min, no la recibe: a los 15 min la alarma quedó «Parada: caducada sin entregar».
- **Parada en el móvil**: sonando; el device informa `STOPPED` `timeout` (o `pin`, `mode_ended`) → «Parada: a los 15
  minutos», igual en `GET /anti-theft/{device}/alarms`.
- **Fin del modo**: orden pendiente sin entregar y se desactiva el modo → la orden no se entrega nunca, «Parada: por
  fin del modo». Sonando y se desactiva → `STOP_ALARM` de `server`; el device confirma → «Parada: por fin del modo».
- **Modo inactivo**: `POST /anti-theft/{device}/alarm/sound` → `409`, ningún comando nuevo; la página no muestra
  botones.
- **Error**: el device responde `error` a `SOUND_ALARM` → «Error: el device no pudo hacerla sonar»; se puede volver a
  pulsar «Hacer sonar».

## Criterios de aceptación

Con el reloj del server controlado por la prueba donde interviene el paso del tiempo:

1. Con el modo vigente, hacer sonar responde `201` con una alarma `pending` y deja un `SOUND_ALARM` con su `alarm_id`;
   repetirlo con la alarma `pending` o `ringing` responde `200` con la misma y no crea ningún comando.
2. El ack `ok` del `SOUND_ALARM` deja la alarma `ringing` con `ends_at` 15 min después del ack; el ack `error`, `error`.
3. Parar una alarma `ringing` crea un `STOP_ALARM` (uno solo aunque se repita) y su ack `ok` la deja `stopped` con
   `panel`; parar una `pending` sin entregar la deja `stopped` con `panel` sin crear `STOP_ALARM` y su `SOUND_ALARM` ya
   no se entrega.
4. Una orden sin entregar a los 15 min de pedirla (también en el instante exacto y tras un reinicio) no se entrega y la
   alarma queda `stopped` con `expired_undelivered` y `ended_at` igual a `requested_at` + 15 min; entregada a los
   10 min, se confirma con normalidad.
5. Desactivar o expirar el modo con la orden sin entregar la anula y deja `mode_ended`; con la alarma sonando crea un
   `STOP_ALARM` de `server` cuyo ack `ok` deja `mode_ended`.
6. Sin activación vigente, hacer sonar y parar responden `409` y no crean ningún comando ni alarma.
7. Los informes `STOPPED` (`timeout`, `pin`, `mode_ended`) y `PIN_FAILED` cambian la alarma según FR-ALARM-024 a
   FR-ALARM-026, idempotentes al repetirse; cuerpos inválidos `400`, alarma ajena `404`, identidad incorrecta `401`
   idéntico al de telemetría.
8. Hacer sonar y parar no crean `RELOAD_ANTI_THEFT` ni `ANTI_THEFT_CHANGED` ni avisos.
9. `GET /anti-theft/{device}/alarms` muestra cada alarma con quién, inicio, fin, motivo e intentos de PIN fallidos; el
   objeto activación sigue con seis campos.
10. Cada ruta existe solo en su listener; un device inexistente recibe `404` en el panel; suprimir el device borra sus
    alarmas.
11. En el navegador, la página muestra «Hacer sonar» y «Parar» solo con el modo activo y los textos de estado de
    FR-ALARM-045.
