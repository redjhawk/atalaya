# Franjas de bloqueo y estado de bloqueo en el panel

Origen: issue #130 (padre #118). Usa las rutas del panel de `lock-schedules` (`FR-LOCK`, #127):
`GET`/`PUT /policies/{device}/lock-schedules`, `POST /policies/{device}/lock|unlock` y
`GET /policies/{device}/lock-state`.

**Especificación parcial.** Quedan abiertas las preguntas de
`docs/changes/2026-12-23-0812-issue-130-118-mostrar-el-calendario-de-franjas-y/questions.md`: dónde está la sección
de bloqueo (página propia o dentro del mapa), qué se muestra como último ack, cuándo la política está aplicada o
pendiente y si el estado de bloqueo se actualiza solo. Los requisitos de abajo no dependen de esas respuestas.

## Propósito

La persona del panel ve y edita las franjas de bloqueo de un device, pide un bloqueo manual («Bloquear ahora» /
«Desbloquear ahora») y ve el estado de bloqueo confirmado por el device junto al estado deseado.

## Actores

- **Persona del panel**: usa el panel en un navegador tras el login interactivo del edge.

## Alcance

- **Sección de bloqueo** de un device en el panel: lista y editor de franjas, botones de bloqueo manual, estado de
  bloqueo y estado deseado.

## Exclusiones

- Cambiar las reglas de las franjas, del bloqueo manual o del estado de bloqueo (`FR-LOCK`).
- Conversión de horas: `start` y `end` se muestran y se editan tal cual, en la zona de las franjas, sin pasarlos a la
  hora del navegador.
- Avisar de cambios sin guardar al salir o recargar: se pierden.
- Listar, cancelar o borrar comandos.
- Confirmación previa de «Bloquear ahora» / «Desbloquear ahora»: actúan al pulsarlos.

## Franjas

- **FR-LOCKPANEL-001**: Al abrir la sección de bloqueo de un device que existe, la página carga sus franjas y las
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
  «Franjas guardadas» y vuelve a cargar el estado de bloqueo y el estado deseado.
- **FR-LOCKPANEL-008**: Si el server rechaza el conjunto por entrada inválida (p. ej. una franja sin días o con inicio
  igual al fin), la página muestra «No se guardaron las franjas:» seguido del texto del rechazo, conserva la lista
  editada para corregirla y no da por guardado nada.
- **FR-LOCKPANEL-009**: Si guardar falla por otra causa (device inexistente, error del server o de red), la página
  indica que no se pudieron guardar las franjas y conserva la lista editada.
- **FR-LOCKPANEL-010**: Tras la respuesta, «Guardar franjas» se puede pulsar de nuevo; un guardado nuevo sustituye el
  indicador anterior.

## Bloqueo manual

- **FR-LOCKPANEL-011**: La sección de bloqueo de un device que existe muestra los botones «Bloquear ahora» y
  «Desbloquear ahora», sean cuales sean el estado de bloqueo y el deseado.
- **FR-LOCKPANEL-012**: «Bloquear ahora» pide un bloqueo manual `LOCK`; «Desbloquear ahora», un `UNLOCK`. Hasta recibir
  la respuesta, ninguno de los dos se puede pulsar y la página indica que está enviando la orden.
- **FR-LOCKPANEL-013**: Si la respuesta trae el comando en `sent`, la página indica que la orden se envió al device y
  espera su confirmación. Si lo trae en `pending`, indica que el device no está conectado y que la orden se le
  enviará cuando se conecte. Una respuesta que devuelve un comando pendiente ya existente se muestra igual que una que
  lo crea.
- **FR-LOCKPANEL-014**: Tras una respuesta con comando, la página vuelve a cargar el estado de bloqueo y el estado
  deseado.
- **FR-LOCKPANEL-015**: Si la petición falla (device inexistente, error del server o de red), la página indica que no
  se pudo enviar la orden; el estado mostrado no cambia.
- **FR-LOCKPANEL-016**: Tras la respuesta, los dos botones se pueden pulsar de nuevo; una pulsación nueva sustituye el
  indicador anterior.

## Estado de bloqueo y estado deseado

- **FR-LOCKPANEL-017**: Al abrir la sección de bloqueo, la página carga y muestra el estado de bloqueo: «Bloqueado»
  para `LOCKED` y «Normal» para `NORMAL`; el origen, «por franja» para `SCHEDULE` y «manual» para `MANUAL`; y desde
  cuándo, como fecha y hora local del navegador.
- **FR-LOCKPANEL-018**: Con `origin` y `since` en `null` (el device nunca confirmó un `LOCK`/`UNLOCK`), la página
  muestra «Normal» y dice que el device aún no ha confirmado ningún bloqueo, sin origen ni hora.
- **FR-LOCKPANEL-019**: La página muestra el estado deseado aparte del estado de bloqueo: «Estado deseado: Bloqueado»
  o «Estado deseado: Normal». Los dos se muestran aunque difieran.

## Estados de carga y error

- **FR-LOCKPANEL-020**: Mientras cargan las franjas o el estado de bloqueo, la página indica que los está cargando.
- **FR-LOCKPANEL-021**: Si falla la carga de las franjas, la página dice que no se pudieron cargar y no muestra el
  editor ni «Guardar franjas». Si falla la carga del estado de bloqueo, dice que no se pudo cargar el estado y no
  muestra estado ni estado deseado. Un fallo no impide lo demás de la sección.
- **FR-LOCKPANEL-022**: Para un device que no existe, la página dice que el device no existe y no muestra franjas,
  botones de bloqueo manual ni estado de bloqueo.

## Flujos

- **Editar**: la persona del panel abre la sección de bloqueo de un device sin franjas y ve «Sin franjas de bloqueo»;
  añade una franja de lunes a viernes de 22:00 a 07:00 y pulsa «Guardar franjas»; ve «Franjas guardadas» y la franja
  con «(día siguiente)».
- **Inválida**: quita todos los días de una franja y guarda; ve «No se guardaron las franjas:» con el motivo, y la
  lista editada sigue.
- **Bloqueo manual**: con el device desconectado pulsa «Bloquear ahora»; la página dice que la orden queda pendiente
  hasta que el device se conecte; el estado deseado pasa a «Bloqueado» y el estado de bloqueo sigue en «Normal».

## Criterios de aceptación

Tests de integración y de navegador del panel, con datos de ejemplo evidentes:

1. La sección muestra las franjas guardadas con días, horas, habilitada y «(día siguiente)» cuando cruzan la
   medianoche, y «Sin franjas de bloqueo» sin franjas.
2. Añadir, editar y quitar franjas y pulsar «Guardar franjas» deja en el server exactamente la lista mostrada; un
   rechazo muestra su motivo y conserva la lista editada.
3. «Bloquear ahora» y «Desbloquear ahora» crean el `LOCK`/`UNLOCK` manual e indican si se envió o queda pendiente;
   después el estado deseado mostrado cambia y el estado de bloqueo no, hasta el ack `ok`.
4. El estado de bloqueo muestra estado, origen y desde cuándo, o que el device no ha confirmado ningún bloqueo.
5. Carga, error y device inexistente se muestran según FR-LOCKPANEL-020 a 022.
