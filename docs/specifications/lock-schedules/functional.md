# Franjas de bloqueo y estado de bloqueo

Origen: issue #127 (padre #118), con las respuestas del owner del 2026-12-21. Depende de `command-queue`
(`FR-COMMAND`), `command-websocket` (`FR-WS`), `telemetry-intake` (identificación por huella) y `device-deletion`
(`FR-DELETE`). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`.

## Propósito

La persona del panel define, para cada device, las **franjas de bloqueo**: periodos semanales en los que el device
debe estar bloqueado. El server las guarda, el device las obtiene por el device API para aplicarlas también sin red, y
el server, con su reloj, crea los comandos `LOCK` y `UNLOCK` que las aplican. La persona del panel puede además pedir
un **bloqueo manual** (`LOCK` o `UNLOCK`), que manda sobre la franja en curso hasta el siguiente cambio de franja.
Los comandos viajan por la conexión de comandos, con la cola como respaldo, y el ack `ok` del device actualiza el
**estado de bloqueo**: lo que el device ha confirmado. El panel consulta ese estado junto al **estado deseado**: lo que
el server quiere ahora.

## Actores

- **Persona del panel**: consulta y sustituye las franjas de un device, pide bloqueos manuales y consulta el estado de
  bloqueo, tras el login interactivo del edge. El server no hace login propio en el panel.
- **Device** (a través del locator): obtiene sus franjas, recibe `LOCK`, `UNLOCK` y `RELOAD_LOCK_SCHEDULES` y los
  confirma con un ack, identificado por la huella que reenvía el edge.
- **Server**: con su reloj, crea los comandos de las franjas en cada cambio de franja.
- **Operador**: fija la zona de las franjas al desplegar el server.

## Alcance

- `GET` y `PUT /policies/{device}/lock-schedules` en el panel.
- `POST /policies/{device}/lock` y `POST /policies/{device}/unlock` en el panel (bloqueo manual).
- `GET /policies/{device}/lock-state` en el panel (estado de bloqueo y estado deseado).
- `GET /lock-schedules/{device}` en el device API.
- Comandos `LOCK` y `UNLOCK` con `reason`, y comando `RELOAD_LOCK_SCHEDULES`.
- Creación de comandos por las franjas, con el reloj del server, en la zona de las franjas.
- Zona de las franjas configurable (`ATALAYA_TIMEZONE`).
- Documentación en `server/README.md`.

## Exclusiones

- Pantalla del panel para editar las franjas, pedir un bloqueo manual o ver el estado de bloqueo: este cambio solo da
  las rutas.
- Lo que hace el device al bloquearse, desbloquearse o recibir `RELOAD_LOCK_SCHEDULES`, y cómo aplica las franjas sin
  red (locator y agente).
- Zona horaria por device: la zona de las franjas es la misma para todos.
- Reenvío de un `LOCK`/`UNLOCK` cuando el estado de bloqueo no coincide con el estado deseado (p. ej. tras un ack
  `error`): el server solo crea comandos cuando cambia el estado deseado o con un bloqueo manual.
- Listar, cancelar o borrar comandos desde el panel.
- Último contacto: consultar las franjas, el estado de bloqueo o confirmar un comando no lo cambia.

## Franja de bloqueo

Objeto JSON:

```json
{ "days": ["mon", "tue"], "start": "22:00", "end": "07:00", "enabled": true }
```

- `days`: lista no vacía de días de la semana, sin repetidos, de entre `mon`, `tue`, `wed`, `thu`, `fri`, `sat`,
  `sun`. Son los días en que **empieza** la franja.
- `start`, `end`: hora local `HH:MM` en la zona de las franjas, dos cifras cada parte, de `00:00` a `23:59`. `start`
  distinto de `end`.
- `enabled`: booleano. Una franja con `enabled: false` se guarda y se devuelve, pero nunca bloquea ni produce cambios
  de franja.
- Si `start` es anterior a `end`, la franja va de `start` a `end` del mismo día. Si `start` es posterior a `end`, la
  franja **cruza la medianoche**: va de `start` del día indicado a `end` del día siguiente (la franja de ejemplo
  bloquea de lunes 22:00 a martes 07:00 y de martes 22:00 a miércoles 07:00). `end` no está incluido.
- Las franjas pueden solaparse: un instante **está cubierto** si lo cubre al menos una franja habilitada.
- Los demás campos de una franja se ignoran y no se guardan.

El **conjunto de franjas** de un device se representa como `{"schedules": [...]}`, con las franjas en el orden en que
se guardaron. Un device sin franjas tiene `{"schedules": []}`.

## Zona de las franjas

| Variable | Por defecto | Regla |
| --- | --- | --- |
| `ATALAYA_TIMEZONE` | `Europe/Madrid` | Nombre de zona horaria IANA (p. ej. `Europe/Madrid`, `UTC`, `America/New_York`). |

- **FR-LOCK-026**: `start` y `end` de todas las franjas de todos los devices se leen como hora local de la zona de las
  franjas, con sus cambios de horario de verano. Sin `ATALAYA_TIMEZONE`, la zona es `Europe/Madrid`: una franja de
  `22:00` a `07:00` empieza a las 21:00 UTC en invierno y a las 20:00 UTC en verano.
- **FR-LOCK-027**: Con `ATALAYA_TIMEZONE` a un nombre de zona IANA válido, esa es la zona de las franjas.
- **FR-LOCK-028**: Con `ATALAYA_TIMEZONE` vacía o con un nombre que no es una zona IANA (p. ej. `Madrid`,
  `Europe/Nowhere`, `+01:00`), el server no arranca: termina con error y un mensaje que nombra la variable y el valor
  recibido, sin abrir ningún listener. Los comandos de alta por línea de comandos no la leen.
- **FR-LOCK-029**: Una hora que no existe un día por el cambio al horario de verano (p. ej. `02:30` en
  `Europe/Madrid` el último domingo de marzo) vale ese día por el instante en que el reloj salta (las `03:00`
  locales). Una hora que ocurre dos veces por el cambio al horario de invierno vale por su primera vez.

## Estado deseado y cambio de franja

- **Cambio de franja**: instante en que empieza o acaba una franja habilitada de un device.
- **Estado deseado** (`desired`) de un device en un instante: si hay una orden manual en vigor, el tipo de esa orden
  (`LOCKED` para `LOCK`, `NORMAL` para `UNLOCK`); si no, `LOCKED` si el instante está cubierto y `NORMAL` si no.
- **Orden manual en vigor**: la última petición de bloqueo manual (`POST .../lock` o `.../unlock`) del device, desde el
  momento de la petición hasta el primer cambio de franja posterior o el siguiente `PUT` de franjas aceptado, lo que
  llegue antes.

- **FR-LOCK-030**: Un device sin franjas habilitadas y sin orden manual en vigor tiene estado deseado `NORMAL`.
- **FR-LOCK-031**: Una petición de bloqueo manual pone la orden manual en vigor y el estado deseado en el de su tipo,
  aunque una franja cubra el instante. Una petición nueva sustituye a la anterior en vigor.
- **FR-LOCK-032**: La orden manual en vigor termina en el primer cambio de franja posterior a la petición, sea inicio o
  fin y de cualquier franja habilitada del device; desde ese instante el estado deseado vuelve a ser el de las
  franjas. Sin franjas habilitadas, la orden manual sigue en vigor hasta el siguiente `PUT` de franjas o la siguiente
  petición de bloqueo manual.
- **FR-LOCK-033**: Un `PUT` de franjas aceptado termina la orden manual en vigor: el estado deseado pasa a ser el de
  las franjas nuevas en ese instante.
- **FR-LOCK-034**: La orden manual en vigor se conserva si el server se reinicia; termina igualmente si un cambio de
  franja ocurrió mientras estaba parado.

## Franjas en el panel

`GET /policies/{device}/lock-schedules` y `PUT /policies/{device}/lock-schedules`. La cabecera de huella no se tiene
en cuenta: con o sin ella, la respuesta es la misma.

- **FR-LOCK-001**: `GET` para un device dado de alta (con huella o revocado) responde `200 OK` con su conjunto de
  franjas. Un device al que nunca se le han guardado franjas responde `{"schedules": []}`.
- **FR-LOCK-002**: `PUT` con un cuerpo válido sustituye todo el conjunto de franjas del device por el del cuerpo y
  responde `200 OK` con el conjunto guardado, igual al que devuelve un `GET` posterior. Las franjas anteriores que no
  vienen en el cuerpo dejan de existir.
- **FR-LOCK-003**: `PUT` con `{"schedules": []}` deja al device sin franjas.
- **FR-LOCK-004**: El conjunto devuelto conserva el orden de las franjas y, en cada franja, el orden de `days`
  enviados. Cada franja devuelta tiene exactamente los campos `days`, `start`, `end` y `enabled`.
- **FR-LOCK-005**: Se rechaza con `400 Bad Request`, sin cambiar las franjas guardadas, un `PUT` cuyo cuerpo no es
  JSON, es mayor de 64 KiB, no es un objeto con la lista `schedules`, trae más de 50 franjas, o trae alguna franja que
  incumple una regla de la sección «Franja de bloqueo»: `days` ausente, vacío, con un valor desconocido (p. ej.
  `"monday"`, `"MON"`, `1`) o repetido; `start` o `end` ausente o fuera de formato (p. ej. `"7:00"`, `"24:00"`,
  `"22:60"`, `"22:00:00"`, `2200`); `start` igual a `end`; `enabled` ausente o no booleano (p. ej. `"true"`, `1`).
  La respuesta es texto que nombra el primer problema encontrado.
- **FR-LOCK-006**: Un `PUT` rechazado no guarda ninguna de sus franjas, tampoco las válidas: el conjunto anterior
  sigue entero. Tampoco crea ningún comando ni termina la orden manual en vigor.
- **FR-LOCK-007**: Un `{device}` que no existe recibe `404 Not Found` en `GET` y en `PUT`, y no se guarda nada. En
  `PUT` el `404` tiene prioridad sobre un cuerpo inválido.
- **FR-LOCK-008**: Las franjas de un device no cambian las de otro: un `PUT` sobre un device no altera lo que `GET`
  devuelve para otro, ni su estado deseado, ni sus comandos.
- **FR-LOCK-009**: Dos `PUT` simultáneos para el mismo device dejan guardado exactamente el conjunto de uno de los
  dos, nunca una mezcla.

## Franjas en el device API

`GET /lock-schedules/{device}`.

- **FR-LOCK-010**: Con la identidad correcta (la cabecera de huella es exactamente la huella registrada para el
  `{device}` de la ruta), responde `200 OK` con el mismo conjunto de franjas que `GET /policies/{device}/lock-schedules`
  en el panel en ese momento.
- **FR-LOCK-011**: Se rechaza con `401 Unauthorized` la petición sin cabecera de huella, con una huella que no es la
  de ningún device, con la huella de otro device, a un `{device}` que no existe o a un device revocado. La respuesta es
  idéntica en los cinco casos e idéntica a la de `POST /telemetry/{device}` en los mismos casos.
- **FR-LOCK-012**: Un device con su propia huella nunca recibe las franjas de otro device.

## Comandos

Amplían la cola de comandos (#16) y la conexión de comandos (#17). Un comando `LOCK` o `UNLOCK` se representa con los
cuatro campos de un comando más `reason`, `schedule` (lo crea el server por las franjas) o `manual` (lo pide la
persona del panel):

```json
{ "id": 9, "type": "LOCK", "reason": "manual", "status": "sent", "created_at": 1700000000000 }
```

`RELOAD_LOCK_SCHEDULES` avisa al device de que sus franjas cambiaron, para que las vuelva a leer con
`GET /lock-schedules/{device}`. Se representa como `REQUEST_LOCATION`, con cuatro campos:

```json
{ "id": 10, "type": "RELOAD_LOCK_SCHEDULES", "status": "pending", "created_at": 1700000000000 }
```

- **FR-LOCK-013**: Un comando `LOCK` o `UNLOCK` aparece siempre con exactamente los cinco campos `id`, `type`,
  `reason`, `status` y `created_at`, en `GET /commands/{device}`, por la conexión de comandos, en la respuesta de
  `POST /commands/{device}/ack` y en la de las rutas de bloqueo manual. Un comando `REQUEST_LOCATION` o
  `RELOAD_LOCK_SCHEDULES` aparece con sus cuatro campos, sin `reason`. El `last_command` de
  `GET /policies/{device}/lock-state` lleva además `acked_at` (FR-LOCKPANEL-028, #130).
- **FR-LOCK-014**: Los comandos `LOCK`, `UNLOCK` y `RELOAD_LOCK_SCHEDULES` se entregan, se envían por la conexión de
  comandos y se confirman con las mismas reglas que cualquier comando (FR-COMMAND-010 a FR-COMMAND-019, FR-WS-007 a
  FR-WS-018): con la conexión abierta se envían por ella al crearse, y si no, quedan `pending` hasta la siguiente
  conexión o consulta HTTP.
- **FR-LOCK-035**: Un device tiene en todo momento como mucho un comando `LOCK` o `UNLOCK` en `pending`. Al crearse un
  `LOCK` o `UNLOCK`, el `LOCK`/`UNLOCK` en `pending` del tipo contrario, si lo hay, queda **anulado**: deja de existir,
  no se entrega nunca y un ack de su `id` recibe `404` como un `id` inexistente. Los comandos en `sent`, `ok` o `error`
  no se anulan.
- **FR-LOCK-036**: Cuando el server crearía un `LOCK` o `UNLOCK` y ya hay uno en `pending` del mismo tipo, no crea
  otro: se queda el existente.

## Bloqueo manual (panel)

`POST /policies/{device}/lock` y `POST /policies/{device}/unlock`. El cuerpo, si lo hay, se ignora. La cabecera de
huella no se tiene en cuenta: con o sin ella, la respuesta es la misma.

- **FR-LOCK-037**: Para un device dado de alta (con huella o revocado) sin `LOCK`/`UNLOCK` en `pending`, la petición
  crea un comando del tipo de la ruta (`LOCK` o `UNLOCK`) con `reason` `manual` y responde `201 Created` con el
  comando.
- **FR-LOCK-038**: Si el device ya tiene en `pending` un comando del mismo tipo, la petición no crea otro: responde
  `200 OK` con ese comando, el mismo `id`. Si ese comando tenía `reason` `schedule`, pasa a `manual`.
- **FR-LOCK-039**: Si el device tiene en `pending` un comando del tipo contrario, ese comando queda anulado
  (FR-LOCK-035) y la petición crea el nuevo (`201`): manda siempre la última orden.
- **FR-LOCK-040**: Si el device tiene la conexión de comandos abierta, el comando creado (`201`) o el pendiente
  existente (`200`) se le envía por ella antes de responder y la respuesta lo devuelve con `status` `sent`. Si no la
  tiene, o el envío falla, lo devuelve con `status` `pending`.
- **FR-LOCK-041**: La petición pone la orden manual en vigor (FR-LOCK-031) en los tres casos (`201` nuevo, `201` tras
  anular, `200`), también para un device revocado.
- **FR-LOCK-042**: Un comando en `sent`, `ok` o `error` no cuenta como pendiente: tras entregarse un `LOCK`, pedir otro
  `LOCK` manual crea uno nuevo con otro `id` (`201`).
- **FR-LOCK-043**: Peticiones simultáneas de bloqueo manual para el mismo device dejan como mucho un `LOCK`/`UNLOCK` en
  `pending`, y la orden manual en vigor es la del tipo de ese comando.
- **FR-LOCK-044**: Un `{device}` que no existe recibe `404 Not Found` y no crea nada.

## Comandos de las franjas (server)

- **FR-LOCK-045**: Cada vez que el estado deseado de un device cambia por un cambio de franja o por un `PUT` de franjas
  aceptado, el server crea un comando con `reason` `schedule`: `LOCK` si pasa a `LOCKED`, `UNLOCK` si pasa a `NORMAL`,
  con las reglas de FR-LOCK-035 y FR-LOCK-036. Si el estado deseado no cambia, no crea ningún `LOCK`/`UNLOCK`.
- **FR-LOCK-046**: El comando de un cambio de franja se crea como mucho 1 minuto después del cambio de franja, sin
  ninguna petición al server, esté o no conectado el device.
- **FR-LOCK-047**: Tras un bloqueo manual, en el primer cambio de franja posterior el server crea el comando de las
  franjas solo si el estado de las franjas en ese instante difiere del de la orden manual. Ejemplos: con una franja de
  `22:00` a `07:00`, un `UNLOCK` manual a las 23:00 no va seguido de ningún `UNLOCK` a las 07:00, y a las 22:00
  siguientes se crea un `LOCK` con `reason` `schedule`; un `LOCK` manual a las 23:00 va seguido de un `UNLOCK` con
  `reason` `schedule` a las 07:00.
- **FR-LOCK-048**: Dos franjas que se solapan o se encadenan no producen comandos en el cambio de franja intermedio si
  el instante sigue cubierto (p. ej. con `22:00`–`07:00` y `06:00`–`08:00`, ningún comando a las 07:00 y un `UNLOCK` a
  las 08:00).
- **FR-LOCK-049**: Un `PUT` aceptado de franjas que cubren el instante del `PUT`, sobre un device con estado deseado
  `NORMAL` (también por un `UNLOCK` manual en vigor), crea en ese momento un `LOCK` con `reason` `schedule`; uno que deja
  el instante sin cubrir sobre un device con estado deseado `LOCKED` crea un `UNLOCK` con `reason` `schedule`.
- **FR-LOCK-050**: Si el server estuvo parado durante uno o más cambios de franja, al arrancar crea como mucho un
  comando por device: el del estado deseado en ese momento, si difiere del último estado deseado antes de pararse.
- **FR-LOCK-051**: Los comandos de las franjas se crean también para un device revocado; quedan en `pending` hasta que
  el device pueda recibirlos.

## Aviso de franjas cambiadas

- **FR-LOCK-052**: Cada `PUT` de franjas aceptado, aunque el conjunto sea igual al anterior o vacío, crea un comando
  `RELOAD_LOCK_SCHEDULES` para el device, con las reglas de entrega de FR-LOCK-014.
- **FR-LOCK-053**: Si el device ya tiene un `RELOAD_LOCK_SCHEDULES` en `pending`, el `PUT` no crea otro.
- **FR-LOCK-054**: Un `PUT` rechazado no crea `RELOAD_LOCK_SCHEDULES`. El ack de un `RELOAD_LOCK_SCHEDULES` no cambia
  el estado de bloqueo.

## Estado de bloqueo

El **estado de bloqueo** de un device tiene:

- `state`: `NORMAL` o `LOCKED`.
- `origin`: `SCHEDULE`, `MANUAL` o `null`.
- `since`: desde cuándo el device está en ese `state`, entero en milisegundos desde la época Unix, reloj del server, o
  `null`.

- **FR-LOCK-015**: Un device sin ningún ack `ok` de un `LOCK` o `UNLOCK` tiene `state` `NORMAL`, `origin` `null` y
  `since` `null`.
- **FR-LOCK-016**: Un ack `ok` (por HTTP o por la conexión de comandos) que pasa un `LOCK` de `sent` a `ok` deja
  `state` `LOCKED`; uno que pasa un `UNLOCK` de `sent` a `ok` deja `state` `NORMAL`. En los dos casos `origin` pasa a
  `SCHEDULE` si el `reason` del comando es `schedule`, y a `MANUAL` si es `manual`.
- **FR-LOCK-017**: Si el ack cambia `state`, `since` pasa a ser la hora del server al aplicar el ack. Si `state` ya
  era el del comando (p. ej. un `LOCK` confirmado con el device ya `LOCKED`), `since` no cambia y solo cambia
  `origin`.
- **FR-LOCK-018**: El estado de bloqueo solo cambia con un ack `ok`. Crear, anular, entregar o enviar un
  `LOCK`/`UNLOCK`, un ack `error`, un ack repetido (FR-COMMAND-016, FR-WS-016) y un ack rechazado (`400`, `401`, `404`,
  `409` o los casos de FR-WS-015) no lo cambian. El estado deseado tampoco lo cambia.
- **FR-LOCK-019**: Un ack `ok` de un `LOCK`/`UNLOCK` anterior (por `created_at` y, a igualdad, por `id`) al último
  `LOCK`/`UNLOCK` cuyo ack `ok` ya cambió el estado de bloqueo deja el comando en `ok` pero no cambia el estado de
  bloqueo. Así un ack que llega tarde no deshace una orden más reciente.
- **FR-LOCK-020**: El ack de un comando de un device solo cambia el estado de bloqueo de ese device.

## Consulta del estado de bloqueo (panel)

`GET /policies/{device}/lock-state`. La cabecera de huella no se tiene en cuenta.

```json
{ "state": "LOCKED", "origin": "SCHEDULE", "since": 1700000000000, "desired": "LOCKED" }
```

- **FR-LOCK-055**: Para un device dado de alta (con huella o revocado) responde `200 OK` con un objeto con exactamente
  los campos `state`, `origin`, `since` (el estado de bloqueo) y `desired` (el estado deseado en el instante de la
  petición, `NORMAL` o `LOCKED`). Desde #130 lleva también `last_command` (FR-LOCKPANEL-028 a FR-LOCKPANEL-030).
- **FR-LOCK-056**: Un device recién dado de alta, sin franjas ni bloqueos manuales, responde
  `{"state": "NORMAL", "origin": null, "since": null, "desired": "NORMAL"}` (desde #130, con `"last_command": null`).
- **FR-LOCK-057**: `state` y `desired` pueden diferir: tras crearse un `LOCK` sin ack `ok` todavía, `desired` es
  `LOCKED` y `state` sigue en su valor anterior.
- **FR-LOCK-058**: Un `{device}` que no existe recibe `404 Not Found`.

## Listeners

- **FR-LOCK-021**: `GET` y `PUT /policies/{device}/lock-schedules`, `POST /policies/{device}/lock`,
  `POST /policies/{device}/unlock` y `GET /policies/{device}/lock-state` solo existen en el panel: en el device API
  reciben `404 Not Found`, con o sin cabecera de huella, y no guardan ni crean nada.
- **FR-LOCK-022**: `GET /lock-schedules/{device}` solo existe en el device API: en el panel recibe `404 Not Found`,
  con o sin cabecera de huella.

## Supresión

- **FR-LOCK-023**: Las franjas, el estado de bloqueo, el estado deseado y la orden manual en vigor son datos del device
  a efectos de la supresión (FR-DELETE-012): tras suprimir un device no queda ninguno y el server no crea comandos para
  él, y un `device add` posterior con el mismo id empieza sin franjas, sin orden manual y en el estado de FR-LOCK-056.

## Errores del server

- **FR-LOCK-024**: Si la base de datos falla, las rutas de franjas, de bloqueo manual y de estado de bloqueo responden
  `503 Service Unavailable`. Un `PUT` no deja el conjunto de franjas a medias ni guarda las franjas sin sus comandos
  (o al revés); un bloqueo manual no anula el pendiente sin crear el nuevo, ni al revés. Un ack que falla por la base
  de datos no deja el comando en `ok` sin cambiar el estado de bloqueo, ni al revés.
- **FR-LOCK-059**: Si falla la creación de los comandos de un cambio de franja, el server escribe en su salida de
  errores que falló y por qué, sigue atendiendo peticiones y lo vuelve a intentar como mucho 1 minuto después, hasta
  crearlos.

## Documentación

- **FR-LOCK-025**: `server/README.md` documenta las rutas de franjas, de bloqueo manual y de estado de bloqueo con su
  listener, el objeto franja con sus reglas y el cruce de la medianoche, `ATALAYA_TIMEZONE` (valor por defecto y
  valores válidos), los comandos `LOCK`/`UNLOCK` con `reason` y `RELOAD_LOCK_SCHEDULES`, la anulación de pendientes,
  cuándo crea el server los comandos de las franjas y cuánto dura la orden manual, el efecto del ack en el estado de
  bloqueo, el estado deseado y cada código de respuesta con su causa, con valores de ejemplo evidentes.

## Flujos

- **Franjas**: la persona del panel guarda dos franjas (una de lunes a viernes de 22:00 a 07:00 y otra deshabilitada
  el sábado de 14:00 a 16:00); el `PUT` responde `200` con las dos; el `GET` del panel y el del device API con su
  huella devuelven las mismas dos; el device recibe `RELOAD_LOCK_SCHEDULES`.
- **Sustitución**: un segundo `PUT` con una sola franja deja solo esa; un `PUT` con la lista vacía deja el device sin
  franjas.
- **Entrada inválida**: un `PUT` con una franja de `22:00` a `22:00` o con el día `monday` responde `400`, las franjas
  anteriores siguen y no se crea ningún comando.
- **Noche**: a las 22:00 del lunes el server crea un `LOCK` con `reason` `schedule`; con el device conectado le llega
  al momento; el ack `ok` deja `LOCKED`, `SCHEDULE`. A las 07:00 del martes, `UNLOCK` y `NORMAL`, `SCHEDULE`.
- **Bloqueo manual**: a las 23:00, dentro de la franja, la persona del panel pide `unlock`; recibe `201` con un
  `UNLOCK` `manual`; `desired` pasa a `NORMAL`; el ack `ok` deja `NORMAL`, `MANUAL`. A las 07:00 no pasa nada; a las
  22:00 siguientes, `LOCK` `schedule`.
- **Última orden**: con el device sin conexión, `lock` (`201`) y luego `unlock` (`201`): el `LOCK` queda anulado y el
  device, al conectarse, solo recibe el `UNLOCK`.
- **Franjas que cubren ahora**: a las 22:30 se guarda una franja de 22:00 a 07:00 que cubre el día de hoy: el server
  crea en ese momento un `LOCK` `schedule` y un `RELOAD_LOCK_SCHEDULES`.

## Estados vacíos

- Sin franjas: `GET` de franjas devuelve `{"schedules": []}`, el estado deseado es `NORMAL` salvo un `LOCK` manual en
  vigor, y el server no crea comandos por el paso del tiempo.
- Sin ack `ok` de ningún `LOCK`/`UNLOCK`: el estado de bloqueo es `NORMAL`, `null`, `null`.

## Criterios de aceptación

Con el reloj del server controlado por la prueba donde interviene el paso del tiempo:

1. `PUT` de un conjunto válido responde `200` con él; `GET` en el panel y `GET /lock-schedules/{device}` con la huella
   del device devuelven el mismo conjunto, en el mismo orden; un `PUT` siguiente lo sustituye entero.
2. Una franja con `start` posterior a `end` se acepta (cruza la medianoche); una con `start` igual a `end`, un día
   desconocido o repetido, una hora fuera de formato, `enabled` no booleano o más de 50 franjas responden `400` y no
   cambian nada ni crean comandos.
3. Un device inexistente recibe `404` en las rutas del panel; en el device API, sin cabecera, con huella desconocida,
   de otro device, a un device inexistente o revocado, `401` idéntico al de telemetría.
4. Las rutas del panel de este cambio reciben `404` en el device API y la del device API recibe `404` en el panel.
5. Un `LOCK`/`UNLOCK` se entrega con `reason` y estado `sent`, por HTTP o por la conexión de comandos; con el device
   conectado, el de un cambio de franja o de un bloqueo manual le llega por la conexión sin consulta HTTP.
6. El ack `ok` de un `LOCK` deja el estado de bloqueo en `LOCKED` con el origen de su `reason` y `since` la hora del
   ack; el ack `error`, repetido o rechazado no lo cambia; el ack tardío de un comando anterior no deshace uno más
   reciente; `desired` cambia al crearse el comando, `state` solo con el ack.
7. Con una franja de lunes de `22:00` a `07:00` en `Europe/Madrid`, el server crea un `LOCK` `schedule` a las 22:00 del
   lunes y un `UNLOCK` `schedule` a las 07:00 del martes, hora de Madrid, en invierno y en verano; con
   `ATALAYA_TIMEZONE=UTC`, a las 22:00 y 07:00 UTC; con `ATALAYA_TIMEZONE=Europe/Nowhere`, el server no arranca.
8. `lock` y `unlock` manuales responden `201` con el comando `manual`; repetir el mismo responde `200` con el mismo
   `id`; pedir el contrario anula el pendiente, cuyo `id` ya no se entrega y su ack recibe `404`.
9. Tras un `UNLOCK` manual dentro de una franja, no se crea ningún comando al acabar la franja y se crea un `LOCK`
   `schedule` al empezar la siguiente; tras un `LOCK` manual dentro de una franja, se crea un `UNLOCK` `schedule` al
   acabarla.
10. Un `PUT` que cubre el instante actual con `desired` `NORMAL` crea un `LOCK` `schedule`; uno que lo deja sin cubrir
    con `desired` `LOCKED` crea un `UNLOCK` `schedule`; un `PUT` durante un `UNLOCK` manual en vigor que cubre el
    instante crea un `LOCK` `schedule`. Todo `PUT` aceptado crea un `RELOAD_LOCK_SCHEDULES`, sin duplicar uno pendiente.
11. `GET /policies/{device}/lock-state` devuelve `state`, `origin`, `since` y `desired` según las reglas anteriores.
12. Tras un reinicio del server que cruza un cambio de franja, se crea como mucho un comando por device, el del estado
    deseado al arrancar; una orden manual en vigor sin cambio de franja intermedio se conserva.
13. Los tests usan ids, huellas y franjas de ejemplo evidentes; el repo no contiene huellas ni ubicaciones reales.
