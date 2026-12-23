# Franjas de bloqueo y estado de bloqueo en el panel

Origen: issue #130 (padre #118), con las respuestas del owner del 2026-12-23. Usa las rutas del panel de
`lock-schedules` (`FR-LOCK`, #127): `GET`/`PUT /policies/{device}/lock-schedules`, `POST /policies/{device}/lock|unlock`
y `GET /policies/{device}/lock-state`, y amplía esta última con el último comando de bloqueo. Enlaza con
`device-list` (`FR-DEVLIST`) y `location-map` (`FR-MAP`).

## Propósito

La persona del panel ve y edita las franjas de bloqueo de un device, pide un bloqueo manual («Bloquear ahora» /
«Desbloquear ahora») y ve el estado de bloqueo confirmado por el device junto al estado deseado, si la política está
aplicada y el último `LOCK`/`UNLOCK` con su ack.

## Actores

- **Persona del panel**: usa el panel en un navegador tras el login interactivo del edge.
- **Device**: confirma los `LOCK`/`UNLOCK` con un ack (`FR-COMMAND`, `FR-WS`); el server guarda la hora del ack.

## Alcance

- **Página de bloqueo** de un device en el panel, `GET /lock/{device}`: lista y editor de franjas, botones de bloqueo
  manual, estado de bloqueo, estado deseado, estado de la política y último comando de bloqueo, con consulta periódica.
- Enlaces a la página de bloqueo desde el listado de devices y desde el mapa, y de la página de bloqueo al mapa.
- Hora del ack de los `LOCK`/`UNLOCK` y campo `last_command` en `GET /policies/{device}/lock-state`.
- Documentación de la página y del campo nuevo en `server/README.md`.

## Exclusiones

- Cambiar las reglas de las franjas, del bloqueo manual o del estado de bloqueo (`FR-LOCK`), salvo el campo nuevo.
- Conversión de horas de las franjas: `start` y `end` se muestran y se editan tal cual, en la zona de las franjas, sin
  pasarlos a la hora del navegador.
- Avisar de cambios sin guardar al salir o recargar: se pierden.
- Listar, cancelar, reenviar o borrar comandos; historial de comandos (solo se muestra el último `LOCK`/`UNLOCK`).
- Confirmación previa de «Bloquear ahora» / «Desbloquear ahora»: actúan al pulsarlos.
- Consulta periódica de las franjas: solo se cargan al abrir la página y tras guardarlas.

## Página y enlaces

- **FR-LOCKPANEL-023**: `GET /lock/{device}` en el panel sirve la página de bloqueo del device, con el título
  «Bloqueo» y el id del device, y los mismos límites de origen que la página del mapa (Content-Security-Policy,
  scripts y estilos del propio panel). La página y sus ficheros no existen en el device API (`404`).
- **FR-LOCKPANEL-024**: Cada entrada del listado de devices tiene un enlace «Bloqueo» a `/lock/{id}`, además del
  enlace a su mapa (FR-DEVLIST-008).
- **FR-LOCKPANEL-025**: La página del mapa tiene un enlace visible «Bloqueo» a `/lock/{device}` del mismo device.
- **FR-LOCKPANEL-026**: La página de bloqueo tiene un enlace visible «← Mapa» a `/map/{device}` del mismo device.

## Franjas

- **FR-LOCKPANEL-001**: Al abrir la página de bloqueo de un device que existe, la página carga sus franjas y las
  muestra en el orden guardado. Cada franja muestra sus días en orden de la semana con las abreviaturas «lun», «mar»,
  «mié», «jue», «vie», «sáb», «dom», su inicio y su fin en `HH:MM`, y si está habilitada o deshabilitada.
- **FR-LOCKPANEL-002**: Una franja con inicio posterior al fin indica que acaba al día siguiente (p. ej. «22:00 –
  07:00 (día siguiente)»).
- **FR-LOCKPANEL-003**: Un device sin franjas muestra «Sin franjas de bloqueo».
- **FR-LOCKPANEL-004**: Cada franja se puede editar: marcar o desmarcar cada día de la semana, cambiar inicio y fin
  (horas y minutos) y marcarla habilitada o deshabilitada. «Añadir franja» añade al final una franja nueva, habilitada,
  sin días marcados; «Quitar» en una franja la quita de la lista. Nada de esto se guarda hasta pulsar «Guardar
  franjas».
- **FR-LOCKPANEL-005**: «Guardar franjas» sustituye en el server todo el conjunto de franjas del device por la lista
  que muestra la página, en ese orden, con los días de cada franja en orden de la semana. Una lista vacía deja el
  device sin franjas.
- **FR-LOCKPANEL-006**: Mientras se guarda, «Guardar franjas» no se puede pulsar y la página indica que está guardando.
- **FR-LOCKPANEL-007**: Si el server acepta el conjunto, la página muestra las franjas que devuelve el server, indica
  «Franjas guardadas» y vuelve a cargar el estado de bloqueo.
- **FR-LOCKPANEL-008**: Si el server rechaza el conjunto por entrada inválida (p. ej. una franja sin días o con inicio
  igual al fin), la página muestra «No se guardaron las franjas:» seguido del texto del rechazo, conserva la lista
  editada para corregirla y no da por guardado nada.
- **FR-LOCKPANEL-009**: Si guardar falla por otra causa (device inexistente, error del server o de red), la página
  indica que no se pudieron guardar las franjas y conserva la lista editada.
- **FR-LOCKPANEL-010**: Tras la respuesta, «Guardar franjas» se puede pulsar de nuevo; un guardado nuevo sustituye el
  indicador anterior.

## Bloqueo manual

- **FR-LOCKPANEL-011**: La página de bloqueo de un device que existe muestra los botones «Bloquear ahora» y
  «Desbloquear ahora», sean cuales sean el estado de bloqueo y el deseado.
- **FR-LOCKPANEL-012**: «Bloquear ahora» pide un bloqueo manual `LOCK`; «Desbloquear ahora», un `UNLOCK`. Hasta recibir
  la respuesta, ninguno de los dos se puede pulsar y la página indica que está enviando la orden.
- **FR-LOCKPANEL-013**: Si la respuesta trae el comando en `sent`, la página indica que la orden se envió al device y
  espera su confirmación. Si lo trae en `pending`, indica que el device no está conectado y que la orden se le
  enviará cuando se conecte. Una respuesta que devuelve un comando pendiente ya existente se muestra igual que una que
  lo crea.
- **FR-LOCKPANEL-014**: Tras una respuesta con comando, la página vuelve a cargar el estado de bloqueo.
- **FR-LOCKPANEL-015**: Si la petición falla (device inexistente, error del server o de red), la página indica que no
  se pudo enviar la orden; el estado mostrado no cambia.
- **FR-LOCKPANEL-016**: Tras la respuesta, los dos botones se pueden pulsar de nuevo; una pulsación nueva sustituye el
  indicador anterior.

## Último comando de bloqueo (server)

El **último comando de bloqueo** de un device es su `LOCK` o `UNLOCK` más reciente por `created_at` y, a igualdad, por
`id`, sea cual sea su `reason` y su estado. Un comando anulado (FR-LOCK-035) ya no existe y no cuenta.

- **FR-LOCKPANEL-027**: Cuando un ack (por HTTP o por la conexión de comandos) pasa un `LOCK`/`UNLOCK` de `sent` a
  `ok` o a `error`, el server guarda la hora del server al aplicarlo como hora del ack de ese comando. Un ack repetido o
  rechazado (FR-COMMAND-016 a FR-COMMAND-019, FR-WS-015, FR-WS-016) no la cambia.
- **FR-LOCKPANEL-028**: `GET /policies/{device}/lock-state` responde, además de `state`, `origin`, `since` y `desired`
  (FR-LOCK-055), el campo `last_command`: `null` si el device no tiene ningún `LOCK`/`UNLOCK`, y si no, un objeto con
  exactamente `id`, `type` (`LOCK` o `UNLOCK`), `reason` (`schedule` o `manual`), `status` (`pending`, `sent`, `ok` o
  `error`), `created_at` y `acked_at` del último comando de bloqueo. `created_at` y `acked_at` son enteros en
  milisegundos desde la época Unix, reloj del server.

  ```json
  { "state": "NORMAL", "origin": null, "since": null, "desired": "LOCKED",
    "last_command": { "id": 9, "type": "LOCK", "reason": "manual", "status": "sent",
                      "created_at": 1700000000000, "acked_at": null } }
  ```

- **FR-LOCKPANEL-029**: `acked_at` es la hora del ack (FR-LOCKPANEL-027) con `status` `ok` o `error`, y `null` con
  `status` `pending` o `sent`. Un comando confirmado antes de que el server guardara la hora del ack tiene `acked_at`
  `null` aunque su `status` sea `ok` o `error`.
- **FR-LOCKPANEL-030**: Un device recién dado de alta responde `last_command` `null`. Los comandos
  `REQUEST_LOCATION` y `RELOAD_LOCK_SCHEDULES` nunca son el último comando de bloqueo. Tras suprimir un device y darlo
  de alta otra vez con el mismo id, `last_command` es `null`.

## Estado de bloqueo, estado deseado y estado de la política

- **FR-LOCKPANEL-017**: Al abrir la página de bloqueo, la página carga y muestra el estado de bloqueo: «Bloqueado»
  para `LOCKED` y «Normal» para `NORMAL`; el origen, «por franja» para `SCHEDULE` y «manual» para `MANUAL`; y desde
  cuándo, como `dd/mm/aaaa hh:mm` en la zona del navegador.
- **FR-LOCKPANEL-018**: Con `origin` y `since` en `null` (el device nunca confirmó un `LOCK`/`UNLOCK`), la página
  muestra «Normal» y dice que el device aún no ha confirmado ningún bloqueo, sin origen ni hora.
- **FR-LOCKPANEL-019**: La página muestra el estado deseado aparte del estado de bloqueo: «Estado deseado: Bloqueado»
  o «Estado deseado: Normal». Los dos se muestran aunque difieran.
- **FR-LOCKPANEL-031**: La página muestra el **estado de la política**, calculado con la última respuesta del estado
  de bloqueo:
  - «Política: aplicada» si `state` es igual a `desired`;
  - si no, «Política: no aplicada (el device respondió con error)» si el último comando de bloqueo tiene `status`
    `error`;
  - si no, «Política: pendiente» (el último comando de bloqueo está en `pending` o `sent`, o no hay ninguno).
- **FR-LOCKPANEL-032**: La página muestra el último comando de bloqueo: su tipo («Bloquear» para `LOCK`, «Desbloquear»
  para `UNLOCK`), su `reason` («por franja» o «manual»), su estado («pendiente», «enviado», «ok», «error») y su hora de
  creación. Con `acked_at` no `null`, muestra además la hora del ack y su resultado («ok» o «error»); con `acked_at`
  `null` y `status` `pending` o `sent`, indica que no hay ack todavía. Las horas, como `dd/mm/aaaa hh:mm` en la zona
  del navegador. Con `last_command` `null`, la página dice «Sin comandos de bloqueo».

## Consulta periódica

- **Pestaña visible**: el navegador muestra la página (como en `live-map`); está oculta si la pestaña está en segundo
  plano, la ventana minimizada o la pantalla bloqueada.

- **FR-LOCKPANEL-033**: Con un device que existe y la pestaña visible, la página vuelve a pedir el estado de bloqueo
  cada 10 s y actualiza el estado de bloqueo, el estado deseado, el estado de la política y el último comando de
  bloqueo, sin recargar la página ni tocar la lista de franjas que se está editando ni los indicadores de guardado o
  de bloqueo manual.
- **FR-LOCKPANEL-034**: Con la pestaña oculta, la página no hace consultas periódicas. Cuando vuelve a ser visible,
  pide el estado de bloqueo al momento y sigue cada 10 s.
- **FR-LOCKPANEL-035**: Una consulta periódica que falla deja a la vista el último estado cargado e indica que no se
  pudo actualizar el estado; la siguiente consulta que funciona quita el aviso. Para un device que no existe no hay
  consultas periódicas.

## Estados de carga y error

- **FR-LOCKPANEL-020**: Mientras cargan las franjas o el estado de bloqueo por primera vez, la página indica que los
  está cargando.
- **FR-LOCKPANEL-021**: Si falla la carga de las franjas, la página dice que no se pudieron cargar y no muestra el
  editor ni «Guardar franjas». Si falla la primera carga del estado de bloqueo, dice que no se pudo cargar el estado y
  no muestra estado, estado deseado, estado de la política ni último comando. Un fallo no impide lo demás de la página.
- **FR-LOCKPANEL-022**: Para un device que no existe, la página dice que el device no existe y no muestra franjas,
  botones de bloqueo manual, estado de bloqueo ni último comando.

## Flujos

- **Editar**: la persona del panel abre el listado de devices, pulsa «Bloqueo» en un device sin franjas y ve «Sin
  franjas de bloqueo»; añade una franja de lunes a viernes de 22:00 a 07:00 y pulsa «Guardar franjas»; ve «Franjas
  guardadas» y la franja con «(día siguiente)».
- **Inválida**: quita todos los días de una franja y guarda; ve «No se guardaron las franjas:» con el motivo, y la
  lista editada sigue.
- **Bloqueo manual**: con el device desconectado pulsa «Bloquear ahora»; la página dice que la orden queda pendiente
  hasta que el device se conecte; el estado deseado pasa a «Bloqueado», el estado de bloqueo sigue en «Normal», la
  política está «pendiente» y el último comando es «Bloquear (manual), pendiente». El device se conecta y confirma con
  `ok`; en como mucho 10 s, sin recargar, la página muestra «Bloqueado», «manual», «Política: aplicada» y la hora del
  ack.
- **Error del device**: el device confirma un `LOCK` con `error`; la página muestra «Política: no aplicada (el device
  respondió con error)» y el último comando con ack «error».

## Criterios de aceptación

Tests de integración y de navegador del panel, con datos de ejemplo evidentes:

1. La página muestra las franjas guardadas con días, horas, habilitada y «(día siguiente)» cuando cruzan la
   medianoche, y «Sin franjas de bloqueo» sin franjas.
2. Añadir, editar y quitar franjas y pulsar «Guardar franjas» deja en el server exactamente la lista mostrada; un
   rechazo muestra su motivo y conserva la lista editada.
3. «Bloquear ahora» y «Desbloquear ahora» crean el `LOCK`/`UNLOCK` manual e indican si se envió o queda pendiente;
   después el estado deseado mostrado cambia y el estado de bloqueo no, hasta el ack `ok`.
4. El estado de bloqueo muestra estado, origen y desde cuándo, o que el device no ha confirmado ningún bloqueo.
5. Estado real frente a pendiente: «aplicada», «pendiente» y «no aplicada (el device respondió con error)» según
   FR-LOCKPANEL-031; el último comando con su ack según FR-LOCKPANEL-032.
6. `lock-state` devuelve `last_command` según FR-LOCKPANEL-028 a 030: `null` sin comandos, `acked_at` `null` hasta el
   ack y la hora del server del ack `ok` o `error` después, sin cambiar con un ack repetido.
7. Con la pestaña visible, un ack que llega con la página abierta se ve en como mucho 10 s sin recargar; con la
   pestaña oculta no hay consultas.
8. Los enlaces «Bloqueo» del listado y del mapa abren `/lock/{id}`, y «← Mapa» vuelve al mapa; la página no existe en
   el device API.
9. Carga, error y device inexistente se muestran según FR-LOCKPANEL-020 a 022 y 035.
