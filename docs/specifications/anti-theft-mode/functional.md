# Ciclo del modo antirrobo

Origen: issue #145 (padre #122); #224 fija una sola regla de vigente (FR-ANTITHEFT-032); activar desde el device:
issue #150 (el botón del locator está en `locator-anti-theft-button`). Depende de `device-enrolment` (`FR-ENROL`), `telemetry-intake` (identificación por
huella) y `device-deletion` (`FR-DELETE`). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`.
Cambio sensible (adyacente al SOS): requiere revisión humana. Issue #146 añade el comando de aviso `ANTI_THEFT_CHANGED`
(sección «Aviso al device»). Issue #228 (padre #140) añade los informes del device: desactivaciones hechas en el móvil e
intentos no superados (sección «Informes del device»); el server nunca recibe la credencial, que comprueba Android en
el móvil.

## Propósito

El server guarda las **activaciones del modo antirrobo** de cada device y aplica su ciclo. La persona del panel activa,
renueva y desactiva el modo antirrobo de un device. Cada activación y cada renovación fijan el **fin** a 1 hora desde
ese momento; las renovaciones no tienen límite. Al llegar el fin sin renovar, la activación termina sola
(**expiración**). Cada evento queda registrado con quién y cuándo. El device consulta por el device API si tiene una
activación vigente y hasta cuándo.

## Actores

- **Persona del panel**: activa, renueva, desactiva y consulta el modo antirrobo de un device tras el login
  interactivo del edge. El server no hace login propio en el panel ni distingue cuentas (#119 lo añadirá): los eventos
  que pide se registran como hechos por el panel.
- **Server**: con su reloj, cierra por expiración las activaciones cuyo fin llega sin renovar.
- **Device** (a través del locator): consulta su estado del modo antirrobo, identificado por la huella que reenvía el
  edge. Desde #150 también lo activa (el botón del locator); esa activación se registra como hecha por el device
  (`by` `device`). Desde #228 informa de las desactivaciones hechas en el móvil y de los intentos de desactivación no
  superados, con la hora del device en que ocurrieron. El device no lo renueva.

## Alcance

- En el panel: `POST /anti-theft/{device}/activate`, `POST /anti-theft/{device}/renew`,
  `POST /anti-theft/{device}/deactivate`, `GET /anti-theft/{device}` (activación vigente) y
  `GET /anti-theft/{device}/history` (todas las activaciones con sus eventos).
- En el device API: `GET /anti-theft-status/{device}` y, desde #150, `POST /anti-theft-status/{device}/activate`;
  desde #228, `POST /anti-theft-status/{device}/deactivate` y `POST /anti-theft-status/{device}/failed-deactivation`.
- Expiración automática con el reloj del server, también tras un reinicio.
- Documentación en `server/README.md`.

## Exclusiones

- Rastreo de alta frecuencia, ráfagas y cualquier captura: este cambio no pide ni recibe nada del device salvo la
  consulta de estado y, desde #150, la activación.
- Avisos por SMS o llamada a los números de aviso, y la configuración de esos números.
- Comandos al device: **corregida por #146** (decisión del propietario del 2026-12-28). Activar, renovar y desactivar
  crean el comando de aviso `ANTI_THEFT_CHANGED` (FR-ANTITHEFT-044 a FR-ANTITHEFT-051); expirar no crea ningún comando.
  > **Cambio (2026-12-28, #151):** cada evento, también la expiración, crea además un `RELOAD_ANTI_THEFT` para los avisos
  > (FR-ANTIALERT-022); el objeto activación sigue con sus seis campos.
- Renovar desde el móvil: el device solo activa (#150).
- Desactivar desde el móvil: **corregida por #228**. El server registra las desactivaciones y los intentos no
  superados que informa el device (FR-ANTITHEFT-052 a FR-ANTITHEFT-071). Pedir y comprobar la credencial en el móvil
  es del locator (siguiente use case de #140); el server nunca la recibe.
- Página del historial (#153), SMS y llamadas (#151): #228 no los cambia salvo lo que dice FR-ANTITHEFT-064.
- Página del panel: este cambio solo da las rutas.
- Permisos por cuenta e identidad de la persona del panel (#119).
- Duración configurable: el fin es siempre 1 hora después de la activación o la última renovación.
- Purga: la retención no borra activaciones ni eventos.
- Último contacto: la consulta del device no lo cambia.

## Conceptos

- **Activación del modo antirrobo**: periodo del modo antirrobo de un device, desde que se activa hasta que se cierra
  por desactivación o por expiración. Tiene un `id` propio.
- **Fin** (`ends_at`): instante en que la activación expira si no se renueva. Toda activación tiene fin desde que se
  crea; nunca hay una activación sin fin.
- **Vigente**: una activación no cerrada cuyo fin es posterior al instante de la consulta. En el instante exacto del
  fin ya no es vigente. Un device tiene como mucho una activación vigente.
- **Cerrada**: una activación desactivada o expirada. Una activación cerrada no se vuelve a abrir.
- **Evento**: cada paso registrado de una activación: `ACTIVATED`, `RENEWED`, `DEACTIVATED`, `EXPIRED` o, desde #228,
  `DEACTIVATION_FAILED`, con quién (`by`) y cuándo (`at`).
- **Cierre** (#228): el evento `DEACTIVATED` o `EXPIRED` que fija `ended_at`, `end_reason` y `ended_by`. Es el que
  ocurrió antes (menor `at`). Un cierre que llega más tarde con una hora anterior sustituye al cierre anterior, que
  sigue en `events` sin contar como cierre.
- **Intento de desactivación no superado** (#228): intento en el móvil de desactivar el modo que no superó la
  comprobación de la credencial. Se registra como evento `DEACTIVATION_FAILED` de `device` y no cambia la activación.
- **Hora del informe** (#228): el `at` que envía el device, la hora del device en que ocurrió la desactivación o el
  intento, aunque el informe llegue más tarde. **Hora ajustada**: la hora del informe llevada a `started_at` si es
  anterior, y a la hora en que el server recibe el informe si es posterior a ella; si no, la misma.

Todas las horas son enteros en milisegundos desde la época Unix. Son del reloj del server, salvo el `at` de los eventos
que informa el device (#228), que es su hora ajustada.

## Objetos

**Activación** (en las respuestas del panel):

```json
{
  "id": 7,
  "started_at": 1700000000000,
  "ends_at": 1700003900000,
  "ended_at": null,
  "end_reason": null,
  "ended_by": null,
  "events": [
    { "type": "ACTIVATED", "by": "panel", "at": 1700000000000 },
    { "type": "RENEWED", "by": "panel", "at": 1700000300000 }
  ]
}
```

- `id`: identificador de la activación, único en el server.
- `started_at`: hora de la activación.
- `ends_at`: fin, la hora de la activación o de la última renovación más 3 600 000 ms (1 hora). Nunca es `null`.
- `ended_at`: `null` mientras es vigente; si está cerrada, la hora de la desactivación o, si expiró, su `ends_at`.
- `end_reason`: `null` mientras es vigente; `DEACTIVATED` (desactivación desde el panel o, desde #228, desde el móvil)
  o `EXPIRED` (llegó el fin sin renovar) si está cerrada. Es el `type` del cierre.
- `ended_by` (#228): `null` mientras es vigente; si está cerrada, el `by` del cierre: `panel` o `device` con
  `DEACTIVATED`, `server` con `EXPIRED`.
- `events`: los eventos de la activación en orden de `at` (y, a igualdad, en el orden en que se registraron). Cada
  evento tiene exactamente `type`, `by` y `at`. `by` es `panel` en `ACTIVATED`, `RENEWED` y `DEACTIVATED` pedidos
  desde el panel, `device` en `ACTIVATED` pedido por el device (#150) y en `DEACTIVATED` y `DEACTIVATION_FAILED`
  informados por el device (#228), y `server` en `EXPIRED`. `RENEWED` nunca es de `device`; `DEACTIVATION_FAILED`
  siempre lo es.

Cada activación tiene exactamente estos siete campos (seis hasta #228, que añade `ended_by`).

**Estado para el device**:

```json
{ "active": true, "ends_at": 1700003900000 }
```

Sin activación vigente: `{"active": false, "ends_at": null}`.

## Activar (panel)

`POST /anti-theft/{device}/activate`. El cuerpo, si lo hay, se ignora. La cabecera de huella no se tiene en cuenta:
con o sin ella, la respuesta es la misma. Vale para un device dado de alta, con huella o revocado.

- **FR-ANTITHEFT-001**: Sin activación vigente, crea una activación con `started_at` la hora de la petición, `ends_at`
  esa hora más 1 hora, `ended_at` y `end_reason` `null` y un único evento `ACTIVATED` de `panel` con esa hora, y
  responde `201 Created` con ella.
- **FR-ANTITHEFT-002**: Con una activación vigente, no crea otra ni la cambia: responde `200 OK` con la vigente, mismo
  `id`, mismo `ends_at` y mismos eventos. No registra ningún evento.
- **FR-ANTITHEFT-003**: Tras cerrarse una activación (por desactivación o expiración), activar crea una nueva, con
  otro `id` (`201`); la cerrada no cambia.

## Renovar (panel)

`POST /anti-theft/{device}/renew`. Cuerpo y cabecera de huella como en activar.

- **FR-ANTITHEFT-004**: Con una activación vigente, mueve su `ends_at` a la hora de la petición más 1 hora, añade un
  evento `RENEWED` de `panel` con esa hora y responde `200 OK` con la activación. El nuevo fin se cuenta desde la
  renovación, no desde el fin anterior.
- **FR-ANTITHEFT-005**: Se puede renovar sin límite de veces: cada renovación aceptada añade su evento `RENEWED`.
- **FR-ANTITHEFT-006**: Sin activación vigente (nunca activado, desactivado o con el fin ya pasado), responde
  `409 Conflict` con un texto que dice que no hay activación vigente, y no crea ni cambia nada. Renovar no reabre una
  activación expirada.

## Desactivar (panel)

`POST /anti-theft/{device}/deactivate`. Cuerpo y cabecera de huella como en activar.

- **FR-ANTITHEFT-007**: Con una activación vigente, la cierra: `ended_at` la hora de la petición, `end_reason`
  `DEACTIVATED`, `ended_by` `panel` (#228), un evento `DEACTIVATED` de `panel` con esa hora; `ends_at` no cambia.
  Responde `200 OK` con la activación cerrada.
- **FR-ANTITHEFT-008**: Sin activación vigente, responde `409 Conflict` con un texto que dice que no hay activación
  vigente, y no crea ni cambia nada.

## Expiración

- **FR-ANTITHEFT-009**: Una activación cuyo `ends_at` llega sin desactivarse queda cerrada con `ended_at` igual a su
  `ends_at`, `end_reason` `EXPIRED`, `ended_by` `server` (#228) y un evento `EXPIRED` de `server` con `at` igual a su
  `ends_at`. Desde ese instante
  ninguna respuesta la muestra como vigente.
- **FR-ANTITHEFT-010**: El server registra la expiración por sí solo como mucho 1 minuto después de `ends_at`, sin
  ninguna petición al server.
- **FR-ANTITHEFT-011**: Si el server estaba parado cuando llegó el fin, al arrancar la activación aparece expirada con
  `ended_at` y el `at` de su `EXPIRED` igual a su `ends_at`, no a la hora del arranque.
- **FR-ANTITHEFT-012**: Una renovación aceptada antes del fin evita la expiración en el fin anterior: la activación
  sigue vigente hasta el nuevo `ends_at`.
- **FR-ANTITHEFT-013**: Una activación tiene como mucho un cierre, y se cierra como mucho una vez desde que el server
  lo sabe: tras registrarse su cierre, solo un informe del device con una hora anterior le añade eventos
  (FR-ANTITHEFT-058, FR-ANTITHEFT-062). **Cambio (#228):** los eventos registrados por el server antes de conocer una
  desactivación del móvil anterior a ellos (`RENEWED`, `DEACTIVATED` de `panel`, `EXPIRED`, `DEACTIVATION_FAILED`)
  siguen en `events`, después del cierre por `at`; solo el cierre cuenta para `ended_at`, `end_reason` y `ended_by`.
- **FR-ANTITHEFT-031**: Si falla el registro de una expiración, el server escribe en su salida de errores que falló y
  por qué, sigue atendiendo peticiones, lo vuelve a intentar como mucho 1 minuto después hasta registrarla, y mientras
  tanto la activación no se muestra como vigente.

## Consultas (panel)

La cabecera de huella no se tiene en cuenta. No cambian nada.

- **FR-ANTITHEFT-014**: `GET /anti-theft/{device}` responde `200 OK` con `{"activation": <activación vigente>}`, o
  `{"activation": null}` si no hay ninguna vigente.
- **FR-ANTITHEFT-015**: `GET /anti-theft/{device}/history` responde `200 OK` con `{"activations": [...]}`: todas las
  activaciones del device, vigente y cerradas, de la más reciente a la más antigua por `started_at`, cada una con todos
  sus eventos. Un device sin activaciones responde `{"activations": []}`.
- **FR-ANTITHEFT-016**: Lo que devuelven las consultas coincide con la respuesta de la última acción aceptada: tras
  activar, renovar o desactivar, la activación en `history` (y en `GET /anti-theft/{device}` si es vigente) es igual a
  la devuelta por esa acción.

## Estado en el device API

`GET /anti-theft-status/{device}`.

- **FR-ANTITHEFT-017**: Con la identidad correcta (la cabecera de huella es exactamente la huella registrada para el
  `{device}` de la ruta), responde `200 OK` con `{"active": true, "ends_at": <fin>}` si el device tiene una activación
  vigente, con el mismo `ends_at` que el panel en ese momento, o `{"active": false, "ends_at": null}` si no.
- **FR-ANTITHEFT-018**: Tras una renovación, el device ve el nuevo `ends_at`; tras una desactivación o desde el fin sin
  renovar, ve `active` `false`.
- **FR-ANTITHEFT-019**: Se rechaza con `401 Unauthorized` la petición sin cabecera de huella, con una huella que no es
  la de ningún device, con la huella de otro device, a un `{device}` que no existe o a un device revocado. La respuesta
  es idéntica en los cinco casos e idéntica a la de `POST /telemetry/{device}` en los mismos casos.
- **FR-ANTITHEFT-020**: El objeto tiene exactamente `active` y `ends_at`: el device no recibe eventos, `by` ni
  activaciones cerradas. Un device con su propia huella nunca recibe el estado de otro.
- **FR-ANTITHEFT-032**: El estado para el device y las respuestas del panel aplican la misma definición de vigente en
  cualquier instante, también en el instante exacto del fin: si `GET /anti-theft/{device}` devuelve una activación,
  `GET /anti-theft-status/{device}` en ese mismo instante devuelve `active` `true` con su `ends_at`; si devuelve
  `null`, el device ve `active` `false` y `ends_at` `null`. Renovar y desactivar responden `409` exactamente en los
  instantes en que el device ve `active` `false`.

## Activar desde el device (#150)

`POST /anti-theft-status/{device}/activate`, en el device API. El cuerpo, si lo hay, se ignora. Responde con el mismo
objeto que el estado para el device (`active`, `ends_at`).

- **FR-ANTITHEFT-043**: Con la identidad correcta y sin activación vigente, `activate` crea una activación como
  FR-ANTITHEFT-001 (fin a la hora de la petición más 1 hora) pero con su único evento `ACTIVATED` de `device`, y
  responde `201 Created` con `{"active": true, "ends_at": <fin>}`.
- **FR-ANTITHEFT-033**: Con la identidad correcta y una activación vigente (la haya activado el panel o el device),
  `activate` no crea otra ni la cambia ni registra ningún evento: responde `200 OK` con `{"active": true, "ends_at":
  <fin de la vigente>}`.
- **FR-ANTITHEFT-034**: Retirado por #228 (el device API no tenía ruta de desactivar; la sustituye FR-ANTITHEFT-052).
- **FR-ANTITHEFT-035**: Retirado por #150 (desactivar sin vigente desde el device; ya no hay desactivación del device).
- **FR-ANTITHEFT-036**: Tras una activación aceptada del device, el panel la ve: `GET /anti-theft/{device}` y `history`
  muestran la activación con su `ACTIVATED` de `device`, y `GET /anti-theft-status/{device}` devuelve lo mismo que
  respondió la acción. Lo que el device activa, el panel lo puede renovar y desactivar.
- **FR-ANTITHEFT-037**: La ruta rechaza con `401 Unauthorized`, sin crear ni cambiar nada, los cinco casos de
  FR-ANTITHEFT-019 (sin cabecera de huella, huella desconocida, huella de otro device, `{device}` que no existe,
  device revocado), con una respuesta idéntica a la de `POST /telemetry/{device}`. Un device con su propia huella nunca
  activa el modo de otro.
- **FR-ANTITHEFT-038**: La ruta no cambia el último contacto del device, como la consulta de estado.
- **FR-ANTITHEFT-039**: La activación del device sigue las reglas comunes: como mucho una activación vigente por device
  (también con peticiones simultáneas del panel y del device, FR-ANTITHEFT-023), `503 Service Unavailable` sin dejar
  nada a medias si la base de datos falla (FR-ANTITHEFT-024), ninguna activación sin fin (FR-ANTITHEFT-025), y la
  activación creada por el device expira y se suprime igual que las del panel.
- **FR-ANTITHEFT-040**: El device no tiene forma de renovar: no existe ninguna ruta del device API que añada un
  `RENEWED`, y ningún evento `RENEWED` tiene `by` `device`.

## Informes del device (#228)

El device informa al server de lo que pasó en el móvil: una desactivación (la persona superó la credencial de Android)
o un intento de desactivación no superado. El server no recibe ni comprueba ninguna credencial. Cuenta la hora del
device en que ocurrió, aunque el informe llegue más tarde (p. ej. tras estar sin datos).

`POST /anti-theft-status/{device}/deactivate` y `POST /anti-theft-status/{device}/failed-deactivation`, en el device
API, con el cuerpo:

```json
{ "activation_id": 7, "at": 1700000600000 }
```

- **FR-ANTITHEFT-052**: `deactivate` informa de una desactivación hecha en el móvil y `failed-deactivation` de un
  intento no superado. `activation_id` es el `id` de la activación a la que se refiere el informe (el device lo ve como
  `activation_id` en `GET /anti-theft-alerts/{device}`, FR-ANTIALERT-029) y `at` es la hora del informe. Los demás
  campos del cuerpo se ignoran.
- **FR-ANTITHEFT-053**: Un informe aceptado responde `200 OK` con el estado para el device tras aplicarlo (`active`,
  `ends_at`, lo mismo que `GET /anti-theft-status/{device}` en ese instante), haya cambiado algo o no.
- **FR-ANTITHEFT-054**: Las dos rutas rechazan con `401 Unauthorized`, sin crear ni cambiar nada, los cinco casos de
  FR-ANTITHEFT-019, con una respuesta idéntica a la de `POST /telemetry/{device}`.
- **FR-ANTITHEFT-055**: Con la identidad correcta, un cuerpo que no es un objeto JSON, o sin `activation_id` o sin
  `at`, o con un `activation_id` que no es un entero positivo, o un `at` que no es un entero mayor o igual que `0`,
  recibe `400 Bad Request` con un texto en español que nombra el campo, y no cambia nada.
- **FR-ANTITHEFT-056**: Con la identidad correcta, un `activation_id` que no existe o que es de otro device recibe
  `404 Not Found`, con la misma respuesta en los dos casos, y no cambia nada. Un device con su propia huella nunca
  desactiva ni añade eventos a la activación de otro.

### Hora ajustada

- **FR-ANTITHEFT-057**: El server registra cada informe con su hora ajustada: la hora del informe si está entre
  `started_at` y la hora en que el server lo recibe; `started_at` si es anterior; la hora de recepción si es posterior.
  Ningún informe deja un `ended_at` anterior a `started_at`, posterior a `ends_at` ni posterior a la hora de recepción.

### Desactivación desde el móvil

El **límite** de una activación es su `ended_at` si está cerrada y su `ends_at` si no.

- **FR-ANTITHEFT-058**: Una desactivación con la hora ajustada anterior al límite de la activación se aplica: añade un
  evento `DEACTIVATED` de `device` con esa hora y pasa a ser el cierre: `ended_at` esa hora, `end_reason`
  `DEACTIVATED`, `ended_by` `device`. `ends_at` no cambia y ningún evento anterior se quita. Desde esa hora la
  activación no es vigente, y el server ya no la expira.
  - Activa desde las 9:30, informada a las 10:00 con hora de las 10:00 → cerrada a las 10:00, `ended_by` `device`.
  - Desactivada en el móvil a las 10:00, renovada en el panel a las 10:20, informada a las 10:30 → cerrada a las
    10:00; el `RENEWED` de las 10:20 sigue en `events`, después del `DEACTIVATED`; `ends_at` queda el de la renovación.
  - Expirada a las 10:30, a las 11:00 llega una desactivación de las 10:00 → `ended_at` 10:00, `end_reason`
    `DEACTIVATED`, `ended_by` `device`; el `EXPIRED` de las 10:30 sigue en `events` sin ser el cierre.
  - Desactivada en el panel a las 10:20, llega una desactivación de las 10:00 → cerrada a las 10:00 por `device`; el
    `DEACTIVATED` de `panel` sigue en `events` sin ser el cierre.
- **FR-ANTITHEFT-059**: Una desactivación con la hora ajustada igual o posterior al límite no cambia nada: no añade
  evento ni crea comando.
  - Desactivada en el panel a las 9:50, llega una del móvil de las 10:00 → sigue cerrada a las 9:50 por `panel`.
  - Fin a las 10:30 sin renovar, llega una del móvil de las 10:35 → sigue expirada a las 10:30.
- **FR-ANTITHEFT-060**: Un informe se aplica solo a la activación de su `activation_id`, nunca a otra del mismo device.
  Desactivada en el móvil a las 10:00 y activada otra vez en el panel a las 10:10, el informe llega a las 10:30 → la
  primera queda cerrada a las 10:00 y la nueva sigue vigente, con su `ends_at` y sus eventos sin cambios; la
  respuesta dice `active` `true` con el fin de la nueva.
- **FR-ANTITHEFT-061**: Repetir un informe de desactivación no duplica nada: el segundo tiene la hora del cierre y no
  cambia nada (FR-ANTITHEFT-059). Si llega otra desactivación de la misma activación con una hora anterior, se aplica
  y pasa a ser el cierre (vale la que ocurrió antes).

### Intento no superado

- **FR-ANTITHEFT-062**: Un intento con la hora ajustada anterior al límite de la activación se registra: añade un
  evento `DEACTIVATION_FAILED` de `device` con esa hora. No cambia `started_at`, `ends_at`, `ended_at`, `end_reason`
  ni `ended_by`: una activación vigente sigue vigente y el device sigue viendo `active` `true` con el mismo fin.
- **FR-ANTITHEFT-063**: No se registra, y no cambia nada, un intento con la hora ajustada igual o posterior al límite
  ni uno cuya activación ya tiene un `DEACTIVATION_FAILED` con la misma hora: repetir un informe de intento no lo
  duplica. Dos intentos con horas distintas son dos eventos.

### Comandos y avisos

- **FR-ANTITHEFT-064**: Una desactivación aplicada (FR-ANTITHEFT-058) es un evento `DEACTIVATED` como el del panel
  para los avisos: el server le fija sus destinatarios y crea un `RELOAD_ANTI_THEFT` (FR-ANTIALERT-021,
  FR-ANTIALERT-022), y aparece en `GET /anti-theft/{device}/alerts` y en `pending` del device. Si la activación era
  vigente al recibir el informe, crea además un `ANTI_THEFT_CHANGED` con la regla de FR-ANTITHEFT-044; si ya estaba
  cerrada, no. Un intento (registrado o no) y una desactivación que no se aplica no crean ningún comando, no tienen
  destinatarios ni aviso, y un `DEACTIVATION_FAILED` no aparece en `GET /anti-theft/{device}/alerts` ni en `pending`.

### Panel y reglas comunes

- **FR-ANTITHEFT-065**: El panel ve lo informado: tras un informe que cambia algo, `history` y, si sigue vigente,
  `GET /anti-theft/{device}` muestran la activación con el evento nuevo y, si se aplicó una desactivación, con su
  nuevo cierre; desde entonces renovar y desactivar desde el panel responden `409` si el device no tiene otra vigente.
- **FR-ANTITHEFT-066**: Las dos rutas no cambian el último contacto del device.
- **FR-ANTITHEFT-067**: Informes y acciones del panel simultáneos para el mismo device dejan el estado que resulta de
  aplicarlos uno tras otro: nunca dos eventos de `device` del mismo tipo y la misma hora en una activación, ni un
  cierre que no sea el de menor hora.
- **FR-ANTITHEFT-068**: Si la base de datos falla, las dos rutas responden `503 Service Unavailable` y no queda nada a
  medias: ni un `DEACTIVATED` sin su cierre, ni un cierre sin su evento, ni un evento sin sus comandos o al revés.
- **FR-ANTITHEFT-069**: Las dos rutas solo existen en el device API: en el panel reciben `404 Not Found`, con o sin
  cabecera de huella, y no cambian nada.
- **FR-ANTITHEFT-070**: Los eventos informados por el device son datos del device para la supresión (FR-ANTITHEFT-028)
  y la purga de la retención no los borra (FR-ANTITHEFT-029).
- **FR-ANTITHEFT-071**: `server/README.md` documenta las dos rutas: listener, identidad, cuerpo, que el server nunca
  recibe la credencial, que cuenta la hora del móvil y cómo se ajusta una hora imposible, cómo se resuelven los choques
  (la desactivación que ocurrió antes es el cierre, los eventos anteriores siguen en el historial, solo la activación
  de su `activation_id`), que repetir no duplica, que el intento no cambia el modo ni avisa, el campo `ended_by`, el
  evento `DEACTIVATION_FAILED`, y los códigos `200`, `400`, `401`, `404` y `503` con su causa.

## Aviso al device (#146)

El server avisa al device de que su estado del modo antirrobo cambió con el comando `ANTI_THEFT_CHANGED`, como
`UPDATE_CALL_POLICY` en la política de llamadas (`FR-CALLPOLICY`). El comando no lleva el estado: el device lo consulta
en `GET /anti-theft-status/{device}`. Lo que hace el locator al recibirlo está en `FR-ATTRACK`.

- **FR-ANTITHEFT-044**: Una activación que crea una activación nueva (`201`, FR-ANTITHEFT-001, FR-ANTITHEFT-003, y
  también la hecha desde el device, FR-ANTITHEFT-043) crea para el device un comando `ANTI_THEFT_CHANGED` en estado `pending`, salvo que ya tenga uno `ANTI_THEFT_CHANGED` en
  `pending`; en ese caso no se crea otro. Una activación que responde `200` con la vigente (FR-ANTITHEFT-002, FR-ANTITHEFT-033) no crea
  ningún comando.
- **FR-ANTITHEFT-045**: Una renovación aceptada (`200`, FR-ANTITHEFT-004) crea un `ANTI_THEFT_CHANGED` con la misma
  regla de FR-ANTITHEFT-044.
- **FR-ANTITHEFT-046**: Una desactivación aceptada (`200`, FR-ANTITHEFT-007) crea un `ANTI_THEFT_CHANGED` con la misma
  regla de FR-ANTITHEFT-044.
- **FR-ANTITHEFT-047**: No crean ningún comando: una petición rechazada (`404`, `409`, `503`), las consultas del panel,
  la consulta del device ni la expiración (FR-ANTITHEFT-009 a FR-ANTITHEFT-011, FR-ANTITHEFT-031), también la
  registrada al arrancar el server. Los informes del device crean comandos solo según FR-ANTITHEFT-064.
- **FR-ANTITHEFT-048**: El comando `ANTI_THEFT_CHANGED` sigue las reglas de cualquier comando: con la conexión de
  comandos abierta se envía por ella en menos de 1 segundo y pasa a `sent` (FR-WS-008); sin ella queda en `pending` y
  se entrega al abrir la conexión (FR-WS-007) o en `GET /commands/{device}` (FR-COMMAND-010); se confirma con un ack
  por la conexión o por HTTP (FR-COMMAND-015 a FR-COMMAND-019). Tiene los mismos cuatro campos que cualquier otro
  comando (`id`, `type`, `status`, `created_at`) y ninguno más.
- **FR-ANTITHEFT-049**: La acción y su comando se guardan juntos: si la base de datos falla, la respuesta es `503`
  (FR-ANTITHEFT-024) y no queda ni el evento sin su comando ni un comando sin su evento. Acciones simultáneas para el
  mismo device dejan como mucho un `ANTI_THEFT_CHANGED` en `pending`.
- **FR-ANTITHEFT-050**: Un `ANTI_THEFT_CHANGED` no cuenta como pendiente para forzar actualización (FR-COMMAND-004,
  FR-COMMAND-005) ni para FR-CALLPOLICY-010, ni un `REQUEST_LOCATION` o `UPDATE_CALL_POLICY` cuenta para
  FR-ANTITHEFT-044. Los comandos de un device solo se crean para ese device (FR-ANTITHEFT-022), y la supresión los
  borra como los demás comandos (FR-DELETE).
- **FR-ANTITHEFT-051**: `server/README.md` documenta el comando `ANTI_THEFT_CHANGED`: qué acciones lo crean, que la
  expiración no lo crea, que no se duplica mientras hay uno `pending` y que el device consulta después su estado.

## Devices y errores

- **FR-ANTITHEFT-021**: Un `{device}` que no existe recibe `404 Not Found` en todas las rutas del panel de este cambio,
  y no se crea nada.
- **FR-ANTITHEFT-022**: Las activaciones de un device no afectan a las de otro: activar, renovar, desactivar o expirar
  en un device no cambia lo que devuelven las rutas para otro.
- **FR-ANTITHEFT-023**: Peticiones simultáneas para el mismo device dejan como mucho una activación vigente: dos
  activaciones simultáneas dan un `201` y un `200` con el mismo `id`. Una renovación y una desactivación simultáneas
  dejan la activación en un estado que resulta de aplicar una y luego la otra, nunca un evento después del cierre.
- **FR-ANTITHEFT-024**: Si la base de datos falla, las rutas de este cambio responden `503 Service Unavailable`. Nunca
  queda una activación creada sin su `ACTIVATED`, un `ends_at` movido sin su `RENEWED`, ni un cierre sin su evento, ni
  al revés.
- **FR-ANTITHEFT-025**: Nunca hay una activación sin `ends_at`: ninguna ruta ni ninguna secuencia de acciones deja una
  activación con `ends_at` `null` ni vigente más de 1 hora después de su última activación o renovación.

## Listeners

- **FR-ANTITHEFT-026**: `POST /anti-theft/{device}/activate`, `/renew`, `/deactivate`, `GET /anti-theft/{device}` y
  `GET /anti-theft/{device}/history` solo existen en el panel: en el device API reciben `404 Not Found`, con o sin
  cabecera de huella, y no crean ni cambian nada.
- **FR-ANTITHEFT-027**: `GET /anti-theft-status/{device}` solo existe en el device API: en el panel recibe
  `404 Not Found`, con o sin cabecera de huella.
- **FR-ANTITHEFT-041**: `POST /anti-theft-status/{device}/activate` solo existe en el device API: en el panel recibe
  `404 Not Found`, con o sin cabecera de huella, y no crea ni cambia nada.

## Supresión y retención

- **FR-ANTITHEFT-028**: Las activaciones y sus eventos son datos del device a efectos de la supresión (FR-DELETE-012):
  tras suprimir un device no queda ninguno, también si tenía una activación vigente, y un `device add` posterior con el
  mismo id empieza con `{"activations": []}`.
- **FR-ANTITHEFT-029**: La purga de la retención no borra activaciones ni eventos, por antiguos que sean.

## Documentación

- **FR-ANTITHEFT-030**: `server/README.md` documenta las rutas de este cambio con su listener, el objeto activación y
  el estado para el device, la duración de 1 hora desde la activación o la renovación, la expiración automática (y tras
  un reinicio), los eventos con `by`, y cada código de respuesta con su causa, con valores de ejemplo evidentes.
- **FR-ANTITHEFT-042**: `server/README.md` documenta también la ruta de activar del device de #150: listener,
  identidad, respuestas `201`/`200` con su objeto, el `by` `device` de su `ACTIVATED`, que el device no renueva
  (desactivar desde el móvil: FR-ANTITHEFT-071), y los códigos `401` y `503` con su causa.

## Flujos

- **Activar y renovar**: la persona del panel activa (`201`, fin a +1 h, un `ACTIVATED`); activa otra vez (`200`, la
  misma); renueva a los 10 min (`200`, fin a +1 h desde la renovación, un `RENEWED`); el device ve `active` `true` con
  ese fin.
- **Desactivar**: la persona del panel desactiva (`200`, `DEACTIVATED`); el device ve `active` `false`; renovar o
  desactivar otra vez responde `409`; activar crea una activación nueva.
- **Desde el device** (#150): el device activa (`201`, `active` `true`, un `ACTIVATED` de `device`); activa otra vez
  (`200`, mismo fin, sin evento); el panel ve la activación y puede renovarla y desactivarla; tras la desactivación del
  panel el device ve `active` `false`.
- **Desde el móvil** (#228): el panel activa; el device informa de un intento no superado (`200`, `active` `true`, un
  `DEACTIVATION_FAILED` de `device` en el historial); informa de una desactivación (`200`, `active` `false`, la
  activación cerrada con `DEACTIVATED` de `device` y `ended_by` `device`); repite el informe (`200`, nada cambia);
  renovar desde el panel responde `409`.
- **Expirar**: sin renovar, al llegar el fin la activación queda `EXPIRED` por `server` con la hora del fin; el device
  ve `active` `false`; renovar responde `409`.

## Estados vacíos

- Sin activaciones: `GET /anti-theft/{device}` devuelve `{"activation": null}`, `history` `{"activations": []}` y el
  device `{"active": false, "ends_at": null}`.

## Criterios de aceptación

Con el reloj del server controlado por la prueba donde interviene el paso del tiempo:

1. Activar un device sin activación vigente responde `201` con una activación de fin a +1 h y un `ACTIVATED` de
   `panel`.
2. Activar con una vigente responde `200` con la misma, sin crear otra ni cambiar su fin.
3. Renovar una vigente mueve el fin a +1 h desde la renovación y añade un `RENEWED`; varias renovaciones seguidas se
   aceptan todas.
4. Desactivar cierra la activación con `DEACTIVATED`; renovar o desactivar sin vigente responde `409` sin cambiar nada.
5. Al pasar el fin sin renovar, la activación queda cerrada con `EXPIRED` de `server` y la hora del fin, registrada sin
   ninguna petición en como mucho 1 minuto, y también tras un reinicio del server que cruza el fin.
6. `GET /anti-theft-status/{device}` con la huella del device devuelve `active` y el mismo fin que el panel; sin
   cabecera, con huella desconocida o de otro device, a un device inexistente o revocado, `401` idéntico al de
   telemetría.
7. Las rutas del panel de este cambio reciben `404` en el device API y la del device API recibe `404` en el panel; un
   device inexistente recibe `404` en el panel.
8. Ninguna activación queda sin fin ni vigente más de 1 hora después de su última activación o renovación.
9. Suprimir un device borra sus activaciones y eventos.
10. Con el reloj del server controlado, un instante antes del fin, en el fin exacto y después, el panel y el device
    coinciden en si hay activación vigente y en su `ends_at` (FR-ANTITHEFT-032).
11. Los tests usan ids, huellas y horas de ejemplo evidentes; el repo no contiene huellas ni ubicaciones reales.
12. (#150) Con la huella del device, `POST /anti-theft-status/{device}/activate` sin vigente responde `201` con
    `active` `true` y fin a +1 h, y el historial del panel muestra un `ACTIVATED` de `device`; con vigente responde
    `200` con su fin, sin evento.
13. (#150, corregido por #228) Ningún `RENEWED` es de `device`; los `DEACTIVATED` de `device` solo los crean los
    informes de FR-ANTITHEFT-058.
14. (#150) La ruta de activar responde `401` idéntico al de telemetría en los cinco casos de identidad, `404` en el
    panel, y no cambia el último contacto.
15. (#146) Activar (`201`, desde el panel o desde el device), renovar y desactivar dejan un `ANTI_THEFT_CHANGED` en `pending` para el device, uno solo
    aunque se encadenen sin que el device lo reciba; con el device conectado le llega en menos de 1 segundo; activar
    con una vigente (`200`), las peticiones rechazadas y la expiración no crean ninguno (FR-ANTITHEFT-044 a
    FR-ANTITHEFT-050).
16. (#228) Con el reloj del server controlado y un device simulado, los cinco ejemplos de FR-ANTITHEFT-058 a
    FR-ANTITHEFT-060 dan el cierre indicado (`ended_at`, `end_reason`, `ended_by`) y dejan en `events` los eventos
    anteriores.
17. (#228) Un intento no superado aparece como `DEACTIVATION_FAILED` de `device` con su hora, el device sigue viendo
    `active` `true` con el mismo fin y no se crea ningún comando ni aviso.
18. (#228) Repetir un informe de desactivación o de intento no añade eventos ni comandos.
19. (#228) Una hora anterior a `started_at` o posterior a la recepción se registra ajustada; ningún `ended_at` queda
    fuera de `started_at`…`ends_at`.
20. (#228) Sin identidad, `401` idéntico al de telemetría; activación inexistente o de otro device, `404`; cuerpo
    inválido, `400`; en ningún caso cambia nada. Las dos rutas reciben `404` en el panel.
