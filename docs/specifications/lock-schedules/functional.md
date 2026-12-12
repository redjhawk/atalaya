# Franjas de bloqueo y estado de bloqueo

Origen: issue #127 (padre #118). Depende de `command-queue` (`FR-COMMAND`), `command-websocket` (`FR-WS`) y
`telemetry-intake` (identificación por huella). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`.

Estado: **parcial**. Las preguntas abiertas de `docs/changes/2026-12-12-1521-issue-127-118-gestionar-franjas-de-bloqueo-y-esta/questions.md`
deciden quién crea los comandos `LOCK`/`UNLOCK`, cómo se pide un bloqueo manual, cómo se consulta el estado de bloqueo
y qué hace la anulación manual. Esta especificación solo contiene lo que no depende de ellas.

## Propósito

La persona del panel define, para cada device, las **franjas de bloqueo**: periodos semanales en los que el device
debe estar bloqueado. El server las guarda y el device las obtiene por el device API. Los comandos `LOCK` y `UNLOCK`
viajan por la cola de comandos y la conexión de comandos como cualquier comando, y el ack `ok` del device actualiza el
**estado de bloqueo** del device: lo que el device ha confirmado, no lo que el server querría.

## Actores

- **Persona del panel**: consulta y sustituye las franjas de un device, tras el login interactivo del edge. El server
  no hace login propio en el panel.
- **Device** (a través del locator): obtiene sus franjas, recibe `LOCK`/`UNLOCK` y los confirma con un ack,
  identificado por la huella que reenvía el edge.

## Alcance

- `GET` y `PUT /policies/{device}/lock-schedules` en el panel.
- `GET /lock-schedules/{device}` en el device API.
- Formato de los comandos `LOCK` y `UNLOCK` y efecto de su ack en el estado de bloqueo.
- Documentación en `server/README.md`.

## Exclusiones

- Pantalla del panel para editar las franjas o ver el estado de bloqueo: este cambio solo da las rutas.
- Lo que hace el device al bloquearse o desbloquearse (locator y agente).
- Último contacto: consultar las franjas o confirmar un `LOCK`/`UNLOCK` no lo cambia.
- Pendiente de las preguntas abiertas: creación de comandos `LOCK`/`UNLOCK` (por franja o manuales), zona horaria de
  las franjas, consulta del estado de bloqueo y anulación manual de la franja en curso.

## Franja de bloqueo

Objeto JSON:

```json
{ "days": ["mon", "tue"], "start": "22:00", "end": "07:00", "enabled": true }
```

- `days`: lista no vacía de días de la semana, sin repetidos, de entre `mon`, `tue`, `wed`, `thu`, `fri`, `sat`,
  `sun`. Son los días en que **empieza** la franja.
- `start`, `end`: hora local `HH:MM`, dos cifras cada parte, de `00:00` a `23:59`. `start` distinto de `end`.
- `enabled`: booleano. Una franja con `enabled: false` se guarda y se devuelve, pero nunca bloquea.
- Si `start` es anterior a `end`, la franja va de `start` a `end` del mismo día. Si `start` es posterior a `end`, la
  franja **cruza la medianoche**: va de `start` del día indicado a `end` del día siguiente (la franja de ejemplo
  bloquea de lunes 22:00 a martes 07:00 y de martes 22:00 a miércoles 07:00). `end` no está incluido.
- Las franjas pueden solaparse: un instante está bloqueado por franja si lo cubre al menos una franja habilitada.
- Los demás campos de una franja se ignoran y no se guardan.

El **conjunto de franjas** de un device se representa como `{"schedules": [...]}`, con las franjas en el orden en que
se guardaron. Un device sin franjas tiene `{"schedules": []}`.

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
  sigue entero.
- **FR-LOCK-007**: Un `{device}` que no existe recibe `404 Not Found` en `GET` y en `PUT`, y no se guarda nada. En
  `PUT` el `404` tiene prioridad sobre un cuerpo inválido.
- **FR-LOCK-008**: Las franjas de un device no cambian las de otro: un `PUT` sobre un device no altera lo que `GET`
  devuelve para otro.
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

## Comandos LOCK y UNLOCK

Amplían la cola de comandos (#16) y la conexión de comandos (#17). Un comando `LOCK` o `UNLOCK` se representa con los
cuatro campos de un comando más `reason`, `schedule` (lo pide una franja) o `manual` (lo pide la persona del panel):

```json
{ "id": 9, "type": "LOCK", "reason": "manual", "status": "sent", "created_at": 1700000000000 }
```

- **FR-LOCK-013**: Un comando `LOCK` o `UNLOCK` aparece siempre con exactamente los cinco campos `id`, `type`,
  `reason`, `status` y `created_at`, en `GET /commands/{device}`, por la conexión de comandos y en la respuesta de
  `POST /commands/{device}/ack`. Un comando `REQUEST_LOCATION` sigue con sus cuatro campos, sin `reason`.
- **FR-LOCK-014**: Los comandos `LOCK` y `UNLOCK` se entregan, se envían por la conexión de comandos y se confirman
  con las mismas reglas que cualquier comando (FR-COMMAND-010 a FR-COMMAND-019, FR-WS-007 a FR-WS-018): con la
  conexión abierta se envían por ella, y si no, quedan `pending` hasta la siguiente conexión o consulta HTTP.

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
- **FR-LOCK-018**: El estado de bloqueo solo cambia con un ack `ok`. Crear, entregar o enviar un `LOCK`/`UNLOCK`, un
  ack `error`, un ack repetido (FR-COMMAND-016, FR-WS-016) y un ack rechazado (`400`, `401`, `404`, `409` o los casos
  de FR-WS-015) no lo cambian.
- **FR-LOCK-019**: Un ack `ok` de un `LOCK`/`UNLOCK` anterior (por `created_at` y, a igualdad, por `id`) al último
  `LOCK`/`UNLOCK` cuyo ack `ok` ya cambió el estado de bloqueo deja el comando en `ok` pero no cambia el estado de
  bloqueo. Así un ack que llega tarde no deshace una orden más reciente.
- **FR-LOCK-020**: El ack de un comando de un device solo cambia el estado de bloqueo de ese device.

## Listeners

- **FR-LOCK-021**: `GET` y `PUT /policies/{device}/lock-schedules` solo existen en el panel: en el device API reciben
  `404 Not Found`, con o sin cabecera de huella, y no guardan nada.
- **FR-LOCK-022**: `GET /lock-schedules/{device}` solo existe en el device API: en el panel recibe `404 Not Found`,
  con o sin cabecera de huella.

## Supresión

- **FR-LOCK-023**: Las franjas y el estado de bloqueo son datos del device a efectos de la supresión (FR-DELETE-012):
  tras suprimir un device no queda ninguno, y un `device add` posterior con el mismo id empieza sin franjas y en el
  estado de FR-LOCK-015.

## Errores del server

- **FR-LOCK-024**: Si la base de datos falla, las tres rutas de franjas responden `503 Service Unavailable` y un `PUT`
  no deja el conjunto de franjas a medias. Un ack que falla por la base de datos no deja el comando en `ok` sin
  cambiar el estado de bloqueo, ni al revés.

## Documentación

- **FR-LOCK-025**: `server/README.md` documenta las tres rutas de franjas con su listener, el objeto franja con sus
  reglas y el cruce de la medianoche, los comandos `LOCK`/`UNLOCK` con `reason`, el efecto del ack en el estado de
  bloqueo y cada código de respuesta con su causa, con valores de ejemplo evidentes.

## Flujos

- **Éxito**: la persona del panel guarda dos franjas (una de lunes a viernes de 22:00 a 07:00 y otra deshabilitada el
  sábado de 14:00 a 16:00); el `PUT` responde `200` con las dos; el `GET` del panel y el del device API con su huella
  devuelven las mismas dos.
- **Sustitución**: un segundo `PUT` con una sola franja deja solo esa; un `PUT` con la lista vacía deja el device sin
  franjas.
- **Entrada inválida**: un `PUT` con una franja de `22:00` a `22:00` o con el día `monday` responde `400` y las franjas
  anteriores siguen.
- **Ack**: un `LOCK` con `reason` `manual` entregado al device y confirmado con `ok` deja el device `LOCKED`, `origin`
  `MANUAL`, `since` la hora del ack; confirmado con `error`, el estado sigue `NORMAL`.

## Criterios de aceptación

1. `PUT` de un conjunto válido responde `200` con él; `GET` en el panel y `GET /lock-schedules/{device}` con la huella
   del device devuelven el mismo conjunto, en el mismo orden; un `PUT` siguiente lo sustituye entero.
2. Una franja con `start` posterior a `end` se acepta (cruza la medianoche); una con `start` igual a `end`, un día
   desconocido o repetido, una hora fuera de formato, `enabled` no booleano o más de 50 franjas responden `400` y no
   cambian nada.
3. Un device inexistente recibe `404` en el panel; en el device API, sin cabecera, con huella desconocida, de otro
   device, a un device inexistente o revocado, `401` idéntico al de telemetría.
4. Las rutas de franjas del panel reciben `404` en el device API y la del device API recibe `404` en el panel.
5. Un `LOCK`/`UNLOCK` en la cola se entrega con `reason` y estado `sent`, por HTTP o por la conexión de comandos.
6. El ack `ok` de un `LOCK` deja el estado de bloqueo en `LOCKED` con el origen de su `reason` y `since` la hora del
   ack; el ack `error`, repetido o rechazado no lo cambia; el ack tardío de un comando anterior no deshace uno más
   reciente.
7. Los tests usan ids, huellas y franjas de ejemplo evidentes; el repo no contiene huellas ni ubicaciones reales.
