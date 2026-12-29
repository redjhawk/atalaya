# Avisos del modo antirrobo por SMS y llamada

Origen: issue #151 (padre #122), con las respuestas del owner del 2026-12-28. Se apoya en `anti-theft-mode`
(`FR-ANTITHEFT`, #145), `command-queue` (`FR-COMMAND`), `command-websocket` (`FR-WS`), `device-deletion` (`FR-DELETE`),
`device-list` (`FR-DEVLIST`) y `location-map` (`FR-MAP`). Decisión del canal: `docs/adr/0008-anti-theft-alerts-sent-by-the-locator.md`.
Cambio sensible (adyacente al SOS, permisos de SMS y llamadas): requiere revisión humana.

## Propósito

Cada device tiene sus **números de aviso**, que la persona del panel configura en la **página del modo antirrobo**.
Cada evento del modo antirrobo (activación, renovación, desactivación y expiración) produce un **aviso del modo
antirrobo**: el locator manda un SMS con la última ubicación a todos los números y después los llama uno tras otro. El
aviso no se puede suprimir. El panel muestra el resultado de cada aviso por evento y por número.

## Actores

- **Persona del panel**: activa, renueva y desactiva el modo antirrobo, edita los números de aviso y ve el resultado
  de los avisos, en la página del modo antirrobo.
- **Server**: guarda los números de aviso, registra para cada evento sus destinatarios, avisa al device con el comando
  `RELOAD_ANTI_THEFT` y guarda los resultados que el device le envía.
- **Device** (a través del locator): guarda los números de aviso, manda los SMS y hace las llamadas, y envía los
  resultados al server.
- **Agente**: concede al locator los permisos nuevos (`FR-AGENTPERM`).

## Alcance

- Página del modo antirrobo en el panel y sus enlaces desde el listado de devices y el mapa.
- Rutas del panel de los números de aviso y del resultado de los avisos; rutas del device API para consultar los
  avisos y enviar sus resultados; comando `RELOAD_ANTI_THEFT`.
- Envío de SMS y llamadas por el locator, también sin datos para lo que el device sabe por sí mismo (el fin).
- Permisos `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS` en el locator y en el agente.
- Documentación en `server/README.md`, `apps/locator/README.md` y `agent/README.md`.

## Exclusiones

- Historial completo del modo en el panel (#153): la página muestra solo la activación más reciente.
- El botón de activar desde el móvil (#150), el rastreo de alta frecuencia (#146) y las ráfagas. Una activación hecha
  desde el móvil sí produce su aviso (FR-ANTIALERT-007).
- Permisos por cuenta (#119).
- Avisos del SOS.
- Envío desde el server o por un proveedor externo de SMS o voz (ADR 0008).
- Leer SMS, el registro de llamadas o el estado del teléfono; saber si contestaron la llamada.
- Confirmación de entrega del SMS al destinatario: «enviado» es que la red lo aceptó.
- Números de otros países que España y Francia.

## Conceptos

- **Destinatarios** de un evento: los números de aviso guardados en el server en el momento en que el server registra
  el evento, en su orden. Un evento registrado con la lista vacía no tiene destinatarios.
- **Resultado del aviso**: por cada destinatario de un evento, el estado de su SMS y el de su llamada.
- **Ronda de llamadas**: las llamadas de un aviso, una por número, en el orden de la lista.
- **Sin datos**: el locator no puede hablar con el server (sin red o con las peticiones fallando).

Las horas de las rutas son enteros en milisegundos desde la época Unix: reloj del server para los eventos, reloj del
device para las horas de los SMS y las llamadas.

## Números de aviso

- **FR-ANTIALERT-001**: Cada device tiene su propia lista de números de aviso. Cambiar la lista de un device no cambia
  la de ningún otro.
- **FR-ANTIALERT-002**: Cada número de aviso guardado es un número E.164 español (`+34` y 9 dígitos, el primero de `6`
  a `9`) o francés (`+33` y 9 dígitos, el primero de `1` a `9`). El server guarda y devuelve siempre la forma E.164.
- **FR-ANTIALERT-011**: El server acepta un número escrito con espacios, puntos o guiones entre las cifras (se
  ignoran) y lo convierte así:
  - sin prefijo y con 9 cifras, es español: `600 000 000` → `+34600000000`;
  - sin prefijo, con 10 cifras y empezando por `0`, es francés y se quita ese `0`: `06 00 00 00 00` → `+33600000000`,
    `07 00 00 00 00` → `+33700000000`;
  - con prefijo `+34` o `0034`, es español; con `+33` o `0033`, francés; tras el prefijo vienen las 9 cifras de
    FR-ANTIALERT-002 (`+34 600 000 000` → `+34600000000`, `0033 6 00 00 00 00` → `+33600000000`).
  Cualquier otra forma (otro prefijo de país, otra cantidad de cifras, letras u otros signos, un `0` tras el prefijo)
  no es válida.
- **FR-ANTIALERT-012**: Cada número de aviso lleva un nombre obligatorio: de 1 a 50 caracteres tras quitar los
  espacios del principio y del final, que se guarda así recortado. Dos números pueden tener el mismo nombre.
- **FR-ANTIALERT-013**: Un device tiene como mucho 5 números de aviso.
- **FR-ANTIALERT-014**: No hay dos números de aviso iguales en la lista de un device, comparados en E.164:
  `600 000 000` y `+34 600 000 000` son el mismo número.
- **FR-ANTIALERT-015**: La lista tiene orden; la persona del panel lo elige y es el orden de las llamadas.
- **FR-ANTIALERT-003**: Solo la persona del panel cambia los números de aviso, y solo en el panel. El device API los
  deja leer (FR-ANTIALERT-030) pero no tiene ninguna forma de crear, cambiar ni quitar números de aviso.
- **FR-ANTIALERT-004**: Un device sin números guardados tiene la lista vacía.
- **FR-ANTIALERT-005**: Suprimir un device borra sus números de aviso y los resultados de sus avisos. Un `device add`
  posterior con el mismo id empieza con la lista vacía y sin resultados.
- **FR-ANTIALERT-006**: La purga de la retención no borra números de aviso ni resultados de avisos.

### Rutas del panel de los números

El objeto **número de aviso** tiene exactamente `name` y `number` (E.164):

```json
{ "numbers": [ { "name": "Ejemplo A", "number": "+34600000000" },
               { "name": "Ejemplo B", "number": "+33600000000" } ] }
```

- **FR-ANTIALERT-016**: `GET /anti-theft/{device}/alert-numbers` responde `200 OK` con `{"numbers": [...]}` en el
  orden guardado; `{"numbers": []}` sin números.
- **FR-ANTIALERT-017**: `PUT /anti-theft/{device}/alert-numbers` con un cuerpo `{"numbers": [...]}` sustituye la lista
  entera por la del cuerpo, en ese orden, y responde `200 OK` con la lista guardada (números en E.164, nombres
  recortados). Una lista vacía deja el device sin números.
- **FR-ANTIALERT-018**: Si el cuerpo no es JSON con esa forma, o algún número no es válido (FR-ANTIALERT-011), o algún
  nombre no lo es (FR-ANTIALERT-012), o hay más de 5 (FR-ANTIALERT-013) o dos iguales (FR-ANTIALERT-014), el server
  responde `400 Bad Request` con un texto en español que dice cuál es el problema y, si es un número o un nombre, cuál
  (su posición en la lista y lo escrito), y la lista guardada no cambia.
- **FR-ANTIALERT-019**: Un `{device}` que no existe recibe `404 Not Found` en las rutas del panel de este cambio y no se
  crea nada. Si la base de datos falla, responden `503 Service Unavailable` y la lista no queda a medias.
- **FR-ANTIALERT-020**: Cada `PUT` aceptado crea un comando `RELOAD_ANTI_THEFT` para el device (FR-ANTIALERT-028).

## Aviso por evento (server)

- **FR-ANTIALERT-007**: Los eventos `ACTIVATED`, `RENEWED`, `DEACTIVATED` y `EXPIRED` producen un aviso cada uno, los pida
  el panel o el device (`ACTIVATED` de `device`, FR-ANTITHEFT-043). La
  expiración cuenta igual que la desactivación desde el panel. Activar con una activación ya vigente (`200`,
  FR-ANTITHEFT-002) no registra evento y no produce aviso.
  > **Cambio (#228):** el `DEACTIVATED` de `device` (desactivación desde el móvil, FR-ANTITHEFT-058) produce su aviso
  > como cualquier otro, también cuando corrige un cierre ya avisado. `DEACTIVATION_FAILED` (intento no superado) no es
  > un evento con aviso: no tiene destinatarios, no crea `RELOAD_ANTI_THEFT` y no aparece en
  > `GET /anti-theft/{device}/alerts` (FR-ANTIALERT-023) ni en `pending` (FR-ANTIALERT-030). El objeto activación
  > tiene desde #228 siete campos (`ended_by`).
- **FR-ANTIALERT-008**: Ni en el panel ni en el device hay forma de desactivar o saltarse los avisos de un device que
  tiene números de aviso.
- **FR-ANTIALERT-009**: La lista vacía de números de aviso no cambia el ciclo del modo antirrobo. Activar, renovar,
  desactivar y expirar se registran como en `FR-ANTITHEFT`, con los mismos códigos de respuesta y el mismo objeto
  activación de seis campos.
- **FR-ANTIALERT-021**: Al registrar un evento, el server le fija sus destinatarios: los números de aviso guardados en
  ese momento, con su nombre y en su orden. Cambiar la lista después no cambia los destinatarios de los eventos ya
  registrados. Cada destinatario empieza con el SMS y la llamada en `pending`.
- **FR-ANTIALERT-022**: Cada evento registrado crea un comando `RELOAD_ANTI_THEFT` para el device, también el `EXPIRED`
  que el server registra solo y el que registra al arrancar (FR-ANTITHEFT-011). Es independiente de
  `ANTI_THEFT_CHANGED` (FR-ANTITHEFT-044 a FR-ANTITHEFT-051), que mueve el rastreo de alta frecuencia: un evento puede
  crear los dos, y ninguno cuenta como pendiente para el otro.

## Resultado de los avisos (panel)

`GET /anti-theft/{device}/alerts` responde `200 OK` con los avisos de la activación más reciente del device (por
`started_at`), vigente o cerrada:

```json
{ "activation_id": 7,
  "events": [
    { "type": "ACTIVATED", "at": 1700000000000,
      "recipients": [
        { "name": "Ejemplo A", "number": "+34600000000",
          "sms":  { "status": "sent", "at": 1700000004000, "reason": null },
          "call": { "status": "done", "at": 1700000006000, "reason": null } } ] },
    { "type": "RENEWED", "at": 1700000300000, "recipients": [] } ] }
```

- **FR-ANTIALERT-023**: `events` son todos los eventos de esa activación en el orden de FR-ANTITHEFT (por `at`), cada
  uno con exactamente `type`, `at` y `recipients`. `recipients` son sus destinatarios en su orden, más, al final, los
  que añada un resultado del device (FR-ANTIALERT-034); `[]` si no tiene. Un device sin activaciones responde
  `{"activation_id": null, "events": []}`.
- **FR-ANTIALERT-024**: Cada destinatario tiene exactamente `name`, `number`, `sms` y `call`, y cada uno de estos dos
  exactamente `status`, `at` y `reason`:
  - `sms.status`: `pending` (aún sin resultado), `sent` (la red aceptó el SMS), `failed` (no se pudo enviar) o
    `not_sent_offline` (no enviado: móvil sin datos, FR-ANTIALERT-041);
  - `call.status`: `pending`, `done` (el device hizo la llamada), `failed` (no se pudo hacer) o `not_sent_offline`;
  - `at`: la hora del device en que se envió el SMS o empezó a marcar la llamada, con `sent`, `done` o `failed`;
    `null` con `pending` y `not_sent_offline`;
  - `reason`: con `failed`, `no_service` (sin cobertura o sin SIM), `radio_off` (modo avión), `no_permission` (falta
    el permiso) o `error` (cualquier otra causa); `null` con los demás estados.

## Device API

### Consulta de los avisos

`GET /anti-theft-alerts/{device}`, con la identidad del device como en FR-ANTITHEFT-017 y FR-ANTITHEFT-019:

```json
{ "device_name": "Móvil de ejemplo", "activation_id": 7, "active": true, "ends_at": 1700003900000,
  "numbers": [ { "name": "Ejemplo A", "number": "+34600000000" } ],
  "pending": [ { "activation_id": 7, "type": "ACTIVATED", "at": 1700000000000 } ] }
```

- **FR-ANTIALERT-029**: Responde `200 OK` con exactamente estos campos: `device_name` (el nombre del alta),
  `activation_id`, `active` y `ends_at` de la activación vigente (`null`, `false` y `null` sin ella, los mismos
  `active` y `ends_at` que `GET /anti-theft-status/{device}`), `numbers` (la lista de FR-ANTIALERT-016) y `pending`.
- **FR-ANTIALERT-030**: `pending` son, por `at`, los eventos del device con al menos un destinatario para los que el
  device todavía no ha enviado ningún resultado aceptado, cada uno con exactamente `activation_id`, `type` y `at`.
  Un evento sin destinatarios nunca está en `pending`.
- **FR-ANTIALERT-031**: Sin identidad correcta responde `401 Unauthorized`, idéntico al de `POST /telemetry/{device}`
  en los mismos casos. La consulta no cambia nada, tampoco el último contacto.

### Resultados

`POST /anti-theft-alerts/{device}/results`, con la misma identidad:

```json
{ "activation_id": 7, "type": "ACTIVATED", "at": 1700000000000,
  "results": [ { "name": "Ejemplo A", "number": "+34600000000",
                 "sms": { "status": "sent", "at": 1700000004000, "reason": null } } ] }
```

- **FR-ANTIALERT-032**: El evento se identifica por `activation_id`, `type` y `at`. Cada elemento de `results` lleva
  `name`, `number` (E.164 de FR-ANTIALERT-002) y al menos uno de `sms` y `call`, con los estados y motivos de
  FR-ANTIALERT-024 salvo `pending`, y `at` según esa misma regla.
- **FR-ANTIALERT-033**: Un resultado aceptado fija, para ese número en ese evento, el estado de lo que trae (`sms`,
  `call` o los dos) y deja igual lo que no trae. Responde `200 OK` con el evento como en FR-ANTIALERT-023. Repetir el
  mismo resultado deja lo mismo. Desde el primer resultado aceptado el evento deja de estar en `pending`.
- **FR-ANTIALERT-034**: Un resultado de un número que no es destinatario del evento lo añade al final de sus
  `recipients` con el nombre recibido y `pending` en lo que no trae: el panel muestra a quién avisó de verdad el device.
- **FR-ANTIALERT-035**: Un cuerpo inválido recibe `400 Bad Request` y no cambia nada; un evento que no existe en ese
  device, `404 Not Found`; sin identidad correcta, el `401` de FR-ANTIALERT-031. Si la base de datos falla, `503` y
  nada queda a medias.

### Listeners y comando

- **FR-ANTIALERT-025**: `GET`/`PUT /anti-theft/{device}/alert-numbers`, `GET /anti-theft/{device}/alerts` y la página
  del modo antirrobo solo existen en el panel: en el device API reciben `404 Not Found`, con o sin cabecera de huella,
  y no cambian nada.
- **FR-ANTIALERT-026**: `GET /anti-theft-alerts/{device}` y `POST /anti-theft-alerts/{device}/results` solo existen en
  el device API: en el panel reciben `404 Not Found`.
- **FR-ANTIALERT-027**: `RELOAD_ANTI_THEFT` avisa al device de que sus números de aviso o sus avisos
  pendientes cambiaron, para que consulte `GET /anti-theft-alerts/{device}`. Se representa como
  `RELOAD_LOCK_SCHEDULES`, con exactamente `id`, `type`, `status` y `created_at`.
- **FR-ANTIALERT-028**: `RELOAD_ANTI_THEFT` se entrega, se envía y se confirma con las reglas de cualquier comando
  (FR-COMMAND-010 a FR-COMMAND-019, FR-WS-007 a FR-WS-018). Si el device ya tiene un `RELOAD_ANTI_THEFT` en `pending`,
  no se crea otro.

## Aviso en el locator

### Consulta y lista guardada

- **FR-ANTIALERT-036**: El locator consulta `GET /anti-theft-alerts/{device}` al arrancar el servicio de ubicación, al
  recibir `RELOAD_ANTI_THEFT` (y confirma el comando con un ack `ok` tras una consulta con `200`, `error` si no) y al
  volver a tener datos tras un fallo de consulta.
- **FR-ANTIALERT-037**: El locator guarda de forma persistente, de la última consulta con `200`: el nombre del device,
  la activación vigente con su `ends_at` y la lista de números de aviso. Lo guardado sigue tras reiniciar el locator o
  el device, y con ello avisa sin datos.

### Qué avisa

- **FR-ANTIALERT-038**: El locator nunca avisa dos veces el mismo evento (`activation_id`, `type`, `at`), tampoco tras
  reiniciarse.
- **FR-ANTIALERT-039**: Con datos, cada evento nuevo de `pending` (uno que el locator no ha avisado ni tiene por
  avisar) se avisa en orden de `at`, cuando acabe el aviso en curso si lo hay.
- **FR-ANTIALERT-040**: Si una consulta trae más de un evento nuevo en `pending` (el device estuvo sin datos y se
  perdió eventos), el locator avisa solo el más reciente: un SMS a cada número y una ronda de llamadas, por el estado
  actual.
- **FR-ANTIALERT-041**: Los eventos nuevos que el locator no avisa por FR-ANTIALERT-040 se envían al server con el SMS
  y la llamada de cada destinatario en `not_sent_offline`. Si el más reciente cierra (`DEACTIVATED` o `EXPIRED`) una
  activación cuyo `ACTIVATED` también es nuevo en esa consulta (se activó y se cerró mientras el device estaba sin
  datos), el locator no manda nada y todos esos eventos van en `not_sent_offline`.
- **FR-ANTIALERT-042**: Al llegar, por el reloj del device, el `ends_at` de la activación vigente guardada, el locator
  avisa en ese momento el fin (`EXPIRED`, con `at` igual a ese `ends_at`) a los números guardados, tenga o no datos, y
  la da por cerrada. Cuando después el `EXPIRED` aparece en `pending`, no lo vuelve a avisar: solo envía sus resultados.
- **FR-ANTIALERT-043**: Si tras el aviso local del fin una consulta trae eventos nuevos de esa activación (p. ej. un
  `RENEWED` que el device no conocía y la vuelve vigente), se avisan según FR-ANTIALERT-039 a FR-ANTIALERT-041, y el
  locator vuelve a guardar la activación vigente que dice la consulta.

### SMS

- **FR-ANTIALERT-044**: Primero se manda el SMS a todos los números del aviso, en el orden de la lista; después
  empieza la ronda de llamadas. Los números del aviso son los de la última lista guardada en el locator al empezar el
  aviso.
- **FR-ANTIALERT-045**: El texto del SMS es la primera línea según el evento, un salto de línea y la línea de la
  ubicación. `<device>` es el nombre del device guardado, y las horas van como `HH:MM` en la zona horaria del device:
  - `ACTIVATED`: `Atalaya: modo antirrobo ACTIVADO en <device>, <hora del evento>`;
  - `RENEWED`: `Atalaya: modo antirrobo RENOVADO en <device> hasta las <hora del evento + 1 hora>`;
  - `DEACTIVATED`: `Atalaya: modo antirrobo DESACTIVADO en <device>, <hora del evento>`;
  - `EXPIRED`: `Atalaya: modo antirrobo TERMINADO en <device> a las <hora del evento> (1 hora sin renovar)`.
- **FR-ANTIALERT-046**: La línea de la ubicación usa el fix más reciente que el locator ya tiene (un punto del rastreo
  o un fix one-shot), sin pedir uno nuevo: `Ubicación de las <HH:MM del ts del fix>, ±<acc redondeado a metros> m:
  https://www.openstreetmap.org/?mlat=<lat>&mlon=<lon>#map=17/<lat>/<lon>`, con `lat` y `lon` con 5 decimales y punto
  decimal. Si el fix es de otro día que el SMS, la hora va como `dd/mm HH:MM`. Sin ningún fix, la línea es
  `Sin ubicación`.
  Ejemplo: `Atalaya: modo antirrobo ACTIVADO en Móvil de ejemplo, 10:05` y
  `Ubicación de las 10:04, ±12 m: https://www.openstreetmap.org/?mlat=40.00000&mlon=-3.00000#map=17/40.00000/-3.00000`.
- **FR-ANTIALERT-047**: Un texto que no cabe en un SMS se manda como un SMS de varias partes. El SMS de un número queda
  `sent` cuando la red acepta todas sus partes y `failed` si alguna falla, con el motivo de FR-ANTIALERT-024.

### Llamadas

- **FR-ANTIALERT-048**: Tras los SMS, el locator llama a cada número del aviso, uno tras otro, en el orden de la
  lista, contesten o no. Cada llamada se cuelga a los 30 s desde que empieza a marcar, por el reloj del device; la
  siguiente empieza después de colgar la anterior.
- **FR-ANTIALERT-049**: Una llamada que no se puede hacer queda `failed` con su motivo y la ronda sigue con el
  siguiente número. Una llamada hecha queda `done` con la hora en que empezó a marcar.
- **FR-ANTIALERT-050**: La política de llamadas del locator (`FR-CALLSCREEN`) no corta las llamadas de un aviso: se
  hacen en cualquier modo, también a números que no están permitidos.

### Resultados

- **FR-ANTIALERT-051**: El locator envía al server el resultado de cada SMS y de cada llamada en cuanto lo tiene, con
  FR-ANTIALERT-032. Sin datos, los guarda y los envía al volver a tenerlos, sin perderlos tras un reinicio.
- **FR-ANTIALERT-052**: El resultado de un evento que aún no está en `pending` (el fin avisado antes de que el server
  registre el `EXPIRED`) se envía cuando aparece. Si una consulta muestra esa activación cerrada o renovada sin ese
  evento, el locator descarta ese resultado.

### Permisos

- **FR-ANTIALERT-053**: El manifiesto del locator declara además `SEND_SMS` (mandar los SMS), `CALL_PHONE` (hacer las
  llamadas) y `ANSWER_PHONE_CALLS` (colgarlas a los 30 s), y ninguno más: ni `RECEIVE_SMS`, `READ_SMS`,
  `READ_CALL_LOG`, `READ_PHONE_STATE`, ni el tipo de primer plano `phoneCall` (cambio de FR-FGSERVICE-007 y
  FR-FGSERVICE-008).
- **FR-ANTIALERT-054**: El agente concede y vuelve a conceder `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS` con las
  reglas de `FR-AGENTPERM` (cambio de FR-AGENTPERM-001, 004 y 005).
- **FR-ANTIALERT-055**: Sin `SEND_SMS`, cada SMS queda `failed` con `no_permission`; sin `CALL_PHONE`, cada llamada
  queda `failed` con `no_permission`. Sin `ANSWER_PHONE_CALLS`, la llamada se hace igual (`done`) y el locator no la
  puede colgar; el README lo explica. El resto del locator funciona igual.
- **FR-ANTIALERT-056**: Los logs del locator no contienen números de aviso, nombres, textos de SMS ni coordenadas. El
  locator solo guarda la lista de FR-ANTIALERT-037 y los resultados pendientes de enviar de FR-ANTIALERT-051.

## Página del modo antirrobo

- **FR-ANTIALERT-057**: `GET /anti-theft-mode/{device}` en el panel sirve la página del modo antirrobo del device, con
  el título «Modo antirrobo» y el id del device, y los mismos límites de origen que la página del mapa. La página y sus
  ficheros no existen en el device API (`404`).
- **FR-ANTIALERT-058**: Cada entrada del listado de devices y la página del mapa tienen un enlace «Modo antirrobo» a
  `/anti-theft-mode/{device}`; la página tiene un enlace «← Mapa» a `/map/{device}`.

### Estado y acciones

- **FR-ANTIALERT-059**: La página muestra si el modo está activo y hasta cuándo: «Activo hasta HH:MM» (fin en la zona
  del navegador, `dd/mm/aaaa hh:mm` si no es hoy) o «Inactivo».
- **FR-ANTIALERT-060**: La página tiene los botones «Activar», «Renovar» y «Desactivar», que piden activar, renovar y
  desactivar (`FR-ANTITHEFT`). Mientras espera la respuesta, ninguno se puede pulsar. Tras la respuesta, la página
  muestra el estado nuevo y vuelve a cargar los avisos. Un `409` muestra «No hay activación vigente»; otro fallo,
  que no se pudo hacer la acción; el estado mostrado no cambia.

### Números de aviso

- **FR-ANTIALERT-061**: La página muestra los números de aviso guardados en su orden, cada uno con su nombre y su número
  en E.164. Cada fila se puede editar (nombre y número), quitar («Quitar») o mover («Subir», «Bajar»); «Añadir número»
  añade una fila vacía al final, y no se puede pulsar con 5 filas. Nada se guarda hasta pulsar «Guardar números».
- **FR-ANTIALERT-062**: «Guardar números» sustituye la lista del server por la de la página, en ese orden. Si el server
  la acepta, la página muestra la lista devuelta (en E.164) e indica «Números guardados». Si la rechaza, muestra «No se
  guardaron los números:» con el texto del rechazo y conserva la lista editada; otro fallo indica que no se pudieron
  guardar y conserva la lista editada.
- **FR-ANTIALERT-063**: Mientras la lista guardada está vacía, la página muestra un aviso fijo: «Sin números de aviso:
  los avisos del modo antirrobo no tienen destinatarios». Desaparece al guardar al menos un número.

### Resultado de los avisos

- **FR-ANTIALERT-064**: La página muestra los eventos de la activación más reciente (`GET /anti-theft/{device}/alerts`),
  cada uno con su tipo («Activado», «Renovado», «Desactivado», «Terminado (1 hora sin renovar)») y su hora, y por cada
  destinatario su nombre, su número y:
  - SMS: «enviado HH:MM», «pendiente», «fallido: <motivo>» o «no enviado: móvil sin datos»;
  - llamada: «hecha HH:MM», «pendiente», «fallida: <motivo>» o «no hecha: móvil sin datos»;
  - motivos: «sin cobertura», «modo avión», «sin permiso», «error».
- **FR-ANTIALERT-065**: Un evento sin destinatarios muestra «Sin destinatarios». Sin activaciones, la página dice «Sin
  activaciones del modo antirrobo».
- **FR-ANTIALERT-066**: Con la pestaña visible, la página vuelve a pedir el estado y los avisos cada 10 s y los
  actualiza sin recargar ni tocar la lista de números que se está editando; con la pestaña oculta no hace consultas y
  al volver a verse consulta al momento.

### Carga y error

- **FR-ANTIALERT-067**: Mientras carga por primera vez, la página indica que está cargando. Si falla la carga del estado,
  de los números o de los avisos, dice qué no se pudo cargar y lo demás sigue funcionando. Una consulta periódica que
  falla deja lo último cargado e indica que no se pudo actualizar, hasta la siguiente que funciona.
- **FR-ANTIALERT-068**: Para un device que no existe, la página dice que el device no existe y no muestra botones,
  números ni avisos.

## Datos de ejemplo y documentación

- **FR-ANTIALERT-010**: Los tests, la documentación y el código usan solo números de ejemplo evidentes (por ejemplo
  `+34600000000`, `+33600000000`) y ubicaciones de ejemplo. No contienen ningún número ni ubicación real.
- **FR-ANTIALERT-069**: `server/README.md` documenta las rutas de este cambio con su listener, los objetos, la
  conversión de números, `RELOAD_ANTI_THEFT` y cada código de respuesta con su causa. `apps/locator/README.md`
  documenta los avisos (textos, orden, 30 s, sin datos), los permisos nuevos con su comando de concesión, que la
  política de llamadas no corta los avisos, que la marcación fija de la SIM (`FR-FDN`) sí puede impedirlos si los
  números no están en ella, y una lista de comprobación manual en el device de referencia (SMS recibido con el
  enlace, llamada colgada a los 30 s, aviso del fin sin datos). `agent/README.md` lista los permisos nuevos.

## Registro y alcance

El registro de los avisos es el «registrada y avisada» de `SCOPE.md`: solo guarda los SMS y las llamadas que manda el
propio aviso, a los números de aviso. Ninguna otra llamada ni SMS del device se registra.

## Flujos

- **Configurar**: la persona del panel abre «Modo antirrobo» desde el listado; ve el aviso «Sin números de aviso»;
  añade «Ejemplo A» `600 000 000` y «Ejemplo B» `06 00 00 00 00` y guarda; ve `+34600000000` y `+33600000000` y el
  aviso desaparece. Añade `+34 600 000 000` y guarda: ve el rechazo por repetido y su lista editada.
- **Avisar**: la persona del panel pulsa «Activar»; el device recibe `RELOAD_ANTI_THEFT`, consulta, manda el SMS
  «ACTIVADO» con la ubicación a los dos números y luego llama a A y a B, 30 s cada uno; la página muestra el SMS
  «pendiente» y después «enviado» y las llamadas «hecha».
- **Sin datos**: con el device sin datos se activa y se renueva; al volver los datos, el device manda solo «RENOVADO»
  y el `ACTIVATED` queda «no enviado: móvil sin datos». Si se activó y desactivó mientras tanto, no manda nada.
- **Fin sin datos**: sin datos, al llegar el fin el device manda «TERMINADO» y llama; al volver los datos, los
  resultados aparecen en el `EXPIRED`.

## Criterios de aceptación

1. Añadir, editar, reordenar y quitar números en la página deja en el server exactamente la lista mostrada, en E.164;
   las conversiones de FR-ANTIALERT-011 dan los ejemplos indicados; números no válidos, de otro país, repetidos, sin
   nombre o un sexto se rechazan con un mensaje y la lista no cambia.
2. Sin números, cada evento se registra igual, sale con «Sin destinatarios» y la página muestra el aviso fijo.
3. Cada evento crea `RELOAD_ANTI_THEFT` (sin duplicar uno pendiente) y aparece en `pending` del device con sus
   destinatarios hasta el primer resultado; los resultados se ven por evento y por número en el panel.
4. Con fakes del envío de SMS, de las llamadas, de la fuente de ubicación y del reloj, los tests de JVM comprueban: los
   cuatro textos con y sin ubicación; los SMS antes que las llamadas; las llamadas en orden y colgadas a los 30 s;
   `failed` con su motivo; el aviso solo del último evento tras estar sin datos y nada si se activó y cerró; el aviso
   del fin sin datos y sin repetirlo; que la política de llamadas no corta las llamadas del aviso.
5. El manifiesto declara `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS` y ninguno de los prohibidos; el agente los
   concede según `FR-AGENTPERM`.
6. Las rutas existen solo en su listener; el device API pide la identidad del device.
7. Suprimir un device borra sus números y resultados; la purga no los toca.
8. Ni el código ni los tests contienen números ni ubicaciones reales.
