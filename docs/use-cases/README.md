# Casos de uso

Un fichero por caso de uso, agrupados por subject. Cada caso cita los requisitos `FR-` que cubre.

## device-enrolment

- [UC-ENROL-001 Dar de alta un device](device-enrolment/UC-ENROL-001-dar-de-alta-un-device.md)
- [UC-ENROL-002 Sustituir la huella de un device](device-enrolment/UC-ENROL-002-sustituir-la-huella.md)
- [UC-ENROL-003 Revocar la huella de un device](device-enrolment/UC-ENROL-003-revocar-la-huella.md)
- [UC-ENROL-004 Arrancar el server](device-enrolment/UC-ENROL-004-arrancar-el-server.md)

## telemetry-intake

- [UC-TELEMETRY-001 Enviar un fix](telemetry-intake/UC-TELEMETRY-001-enviar-un-fix.md)
- [UC-TELEMETRY-002 Enviar un fix al panel](telemetry-intake/UC-TELEMETRY-002-enviar-un-fix-al-panel.md)

## burst-intake

Recepción de ráfagas de captura (`docs/specifications/burst-intake/functional.md`, `FR-BURST`, #155, parte de #141).

- [UC-BURST-001](burst-intake/UC-BURST-001-registrar-una-rafaga.md): el device registra una ráfaga con su fecha y hora y su fix.
- [UC-BURST-002](burst-intake/UC-BURST-002-subir-un-archivo-de-la-rafaga.md): el device sube un archivo de la ráfaga; repeticiones, `404`, `415`, `400`, `413` y `503`.
- [UC-BURST-003](burst-intake/UC-BURST-003-rechazar-una-identidad-no-valida.md): rechazar con `401` una identidad no válida.
- [UC-BURST-004](burst-intake/UC-BURST-004-rechazar-las-rutas-de-rafaga-en-el-panel.md): las rutas de ráfaga dan `404` en el panel.
- [UC-BURST-005](burst-intake/UC-BURST-005-suprimir-un-device-con-rafagas.md): la supresión de un device borra sus ráfagas y archivos.

FR-BURST-021 (documentación en `server/README.md`) no tiene comportamiento visible y no pertenece a ningún caso de uso.

## burst-panel

Capturas del modo antirrobo en el panel (`docs/specifications/burst-panel/functional.md`, `FR-BURSTPANEL`, #156, parte de #141).

- [UC-BURSTPANEL-001](burst-panel/UC-BURSTPANEL-001-consultar-las-rafagas-de-un-device.md): consultar las ráfagas de un device, de la más reciente a la más antigua.
- [UC-BURSTPANEL-002](burst-panel/UC-BURSTPANEL-002-ver-una-foto-o-reproducir-el-audio.md): ver una foto o reproducir el audio de una ráfaga; `404` y `503`.
- [UC-BURSTPANEL-003](burst-panel/UC-BURSTPANEL-003-rutas-de-capturas-solo-en-el-panel.md): las rutas y la página dan `404` en el device API.
- [UC-BURSTPANEL-004](burst-panel/UC-BURSTPANEL-004-ver-las-capturas-en-la-pagina.md): ver las capturas en la página, con sus estados.
- [UC-BURSTPANEL-005](burst-panel/UC-BURSTPANEL-005-suprimir-un-device-con-rafagas.md): tras suprimir un device no queda ninguna captura suya.

FR-BURSTPANEL-017 y FR-BURSTPANEL-018 (documentación y datos de ejemplo) no tienen comportamiento visible y no pertenecen a ningún caso de uso.

## burst-retention

Retención de 30 días de las ráfagas (`docs/specifications/burst-retention/functional.md`, `FR-BURSTRET`, #157, parte de #141).

- [UC-BURSTRET-001](burst-retention/UC-BURSTRET-001-purgar-las-rafagas-con-mas-de-30-dias.md): la purga borra las ráfagas con más de 30 días y sus archivos y conserva lo demás.
- [UC-BURSTRET-002](burst-retention/UC-BURSTRET-002-purgar-las-rafagas-al-arrancar.md): la purga del arranque, antes de la primera petición.
- [UC-BURSTRET-003](burst-retention/UC-BURSTRET-003-registrar-una-rafaga-antigua-o-purgada.md): registrar una ráfaga ya antigua o un ID purgado.
- [UC-BURSTRET-004](burst-retention/UC-BURSTRET-004-fallo-al-purgar-las-rafagas.md): si la purga falla, el server sigue y no deja ráfagas parciales.

FR-BURSTRET-008 y FR-BURSTRET-009 (documentación y pruebas) no tienen comportamiento visible y no pertenecen a ningún caso de uso.

## telemetry-batch

Especificación: [telemetry-batch](../specifications/telemetry-batch/functional.md).

- [UC-TELEMETRY-BATCH-001](telemetry-batch/UC-TELEMETRY-BATCH-001-enviar-lote.md): el device envía un lote de fixes y muestras; éxito, rechazo y `503`.
- [UC-TELEMETRY-BATCH-002](telemetry-batch/UC-TELEMETRY-BATCH-002-reenviar-lote-tras-ack-perdido.md): el device reenvía un lote tras perder el ack, completo o en parte, sin duplicar.
- [UC-TELEMETRY-BATCH-003](telemetry-batch/UC-TELEMETRY-BATCH-003-consultar-contrato-del-lote.md): el desarrollador del locator consulta el contrato del lote en `server/README.md`.

## Mapa del panel (`location-map`)

Especificación: `docs/specifications/location-map/functional.md`.

- [UC-MAP-001: Ver la última posición y la traza del día](location-map/UC-MAP-001-ver-ultima-posicion-y-traza.md)
- [UC-MAP-002: Cambiar de día en el mapa](location-map/UC-MAP-002-cambiar-de-dia.md)
- [UC-MAP-003: Consultar los fixes de un device en un rango](location-map/UC-MAP-003-consultar-fixes-por-rango.md)

FR-MAP-026 (documentación en `server/README.md`) no tiene comportamiento visible en el panel y no
pertenece a ningún caso de uso.

## map-stops

Paradas y detalle de cada punto en el mapa (`docs/specifications/map-stops/functional.md`, `FR-STOPS`).

- [UC-STOPS-001](map-stops/UC-STOPS-001-consultar-paradas-por-rango.md): consultar las paradas de un device en un rango por `GET /locations/{device}/stops`.
- [UC-STOPS-002](map-stops/UC-STOPS-002-ver-paradas-y-detalle-de-un-punto.md): ver las paradas del día y el detalle de un punto en el mapa.
- [UC-STOPS-003](map-stops/UC-STOPS-003-paradas-al-cambiar-de-dia-o-actualizar.md): paradas y puntos al cambiar de día o tras «Actualizar ahora».

FR-STOPS-019 (documentación de la ruta en `server/README.md`) no tiene comportamiento visible en el panel y no
pertenece a ningún caso de uso.

## command

Cola de comandos (`docs/specifications/command-queue/functional.md`, `FR-COMMAND`).

- [UC-COMMAND-001](command/UC-COMMAND-001-forzar-actualizacion.md): forzar actualización desde el panel.
- [UC-COMMAND-002](command/UC-COMMAND-002-consultar-comandos.md): el device consulta sus comandos.
- [UC-COMMAND-003](command/UC-COMMAND-003-confirmar-comando.md): el device confirma un comando con un ack.

FR-COMMAND-023 (formato de comando y de ack en `server/README.md`) es el contrato que el locator sigue
en UC-COMMAND-002 y UC-COMMAND-003.

## device-status (`FR-STATUS`)

Especificación: [device-status](../specifications/device-status/functional.md).

- [UC-STATUS-001](device-status/UC-STATUS-001-ver-estado-junto-al-mapa.md): ver el estado del device junto al mapa.
- [UC-STATUS-002](device-status/UC-STATUS-002-consultar-estado-por-ruta.md): consultar el estado de un device por
  `GET /status/{device}`.
- [UC-STATUS-003](device-status/UC-STATUS-003-registrar-ultimo-contacto.md): registrar el último contacto del
  device al aceptar su telemetría.

FR-STATUS-023 (documentación de la ruta en `server/README.md`) no tiene comportamiento visible para el usuario y no
pertenece a ningún caso de uso.

## command-websocket

Conexión de comandos por WebSocket (`docs/specifications/command-websocket/functional.md`, `FR-WS`).

- [UC-WS-001](command-websocket/UC-WS-001-abrir-la-conexion-de-comandos.md): el device abre la conexión de comandos y recibe sus comandos pendientes.
- [UC-WS-002](command-websocket/UC-WS-002-recibir-un-comando-conectado.md): forzar actualización con el device conectado.
- [UC-WS-003](command-websocket/UC-WS-003-confirmar-un-comando-por-la-conexion.md): el device confirma un comando por la conexión.
- [UC-WS-004](command-websocket/UC-WS-004-mantener-y-cerrar-la-conexion.md): mantener viva y cerrar la conexión de comandos.

FR-WS-026 (documentación de la conexión en `server/README.md`) es el contrato que el locator sigue en
UC-WS-001 a UC-WS-004.

## device-list

Listado de devices en el panel (`docs/specifications/device-list/functional.md`, `FR-DEVLIST`).

- [UC-DEVLIST-001](device-list/UC-DEVLIST-001-elegir-device-del-listado.md): elegir un device del listado y abrir su mapa.
- [UC-DEVLIST-002](device-list/UC-DEVLIST-002-volver-al-listado-desde-el-mapa.md): volver al listado desde el mapa.

## device-deletion

Supresión de un device desde el panel (`docs/specifications/device-deletion/functional.md`, `FR-DELETE`, #117).

- [UC-DELETE-001](device-deletion/UC-DELETE-001-suprimir-un-device-desde-el-listado.md): suprimir un device sin contacto desde hace más de 7 días, con confirmación.
- [UC-DELETE-002](device-deletion/UC-DELETE-002-rechazar-la-supresion-de-un-device-reciente.md): rechazar la supresión de un device reciente, inexistente o desde el device API.
- [UC-DELETE-003](device-deletion/UC-DELETE-003-suprimir-un-device-que-nunca-contacto.md): suprimir un device que nunca contactó, medido desde el alta.
- [UC-DELETE-004](device-deletion/UC-DELETE-004-rechazar-al-device-suprimido.md): rechazar al device suprimido y cerrar su conexión de comandos.
- [UC-DELETE-005](device-deletion/UC-DELETE-005-volver-a-dar-de-alta-un-device-suprimido.md): volver a dar de alta un device suprimido como uno nuevo.

FR-DELETE-026 y FR-DELETE-027 (documentación en `server/README.md` y `docs/OPERATIONS.md`) no tienen comportamiento
visible en el panel y no pertenecen a ningún caso de uso.

## contact-sync

Foto de la agenda (`docs/specifications/contact-sync/functional.md`, `FR-CONTACTS`, #131).

- [UC-CONTACTS-001](contact-sync/UC-CONTACTS-001-enviar-la-foto-de-la-agenda.md): el device envía la foto de la agenda, que reemplaza la anterior; rechazos y `503`.

FR-CONTACTS-011 se cubre en UC-CALLPOLICY-004. FR-CONTACTS-015 (documentación en `server/README.md`) no tiene
comportamiento visible para el usuario y no pertenece a ningún caso de uso.

## locator-contact-sync

Sincronización de la agenda del locator (`docs/specifications/locator-contact-sync/functional.md`, `FR-LOCCONTACTS`, #132).

- [UC-LOCCONTACTS-001](locator-contact-sync/UC-LOCCONTACTS-001-enviar-la-agenda-tras-un-cambio.md): enviar la agenda tras un cambio, con solo nombre y números.
- [UC-LOCCONTACTS-002](locator-contact-sync/UC-LOCCONTACTS-002-normalizar-los-numeros-con-la-region-de-la-politica.md): normalizar los números a E.164 con la región de la política.
- [UC-LOCCONTACTS-003](locator-contact-sync/UC-LOCCONTACTS-003-sincronizar-al-arrancar-y-cada-24-horas.md): sincronizar al arrancar y cada 24 horas.
- [UC-LOCCONTACTS-004](locator-contact-sync/UC-LOCCONTACTS-004-reintentar-la-sincronizacion-sin-red.md): reintentar con espera creciente y al volver la red.
- [UC-LOCCONTACTS-005](locator-contact-sync/UC-LOCCONTACTS-005-no-sincronizar-sin-el-permiso-de-agenda.md): no leer ni enviar nada sin `READ_CONTACTS`.
- [UC-LOCCONTACTS-006](locator-contact-sync/UC-LOCCONTACTS-006-conceder-el-permiso-de-agenda-al-desplegar.md): conceder `READ_CONTACTS` al desplegar y comprobarlo con la lista manual.
- [UC-LOCCONTACTS-007](locator-contact-sync/UC-LOCCONTACTS-007-verificar-la-sincronizacion-de-la-agenda.md): verificar con tests de JVM.

## call-policy

Política de llamadas (`docs/specifications/call-policy/functional.md`, `FR-CALLPOLICY`, #131).

- [UC-CALLPOLICY-001](call-policy/UC-CALLPOLICY-001-consultar-la-politica-de-llamadas.md): el device consulta su política de llamadas.
- [UC-CALLPOLICY-002](call-policy/UC-CALLPOLICY-002-cambiar-la-politica-de-llamadas-desde-el-panel.md): la persona del panel cambia la política y se crea el aviso al device.
- [UC-CALLPOLICY-003](call-policy/UC-CALLPOLICY-003-recibir-el-aviso-de-cambio-de-politica.md): el device recibe el comando `UPDATE_CALL_POLICY` por la conexión o en la cola.
- [UC-CALLPOLICY-004](call-policy/UC-CALLPOLICY-004-suprimir-un-device-con-agenda-y-politica.md): la supresión de un device borra su agenda y su política.

FR-CALLPOLICY-018 (documentación en `server/README.md`) no tiene comportamiento visible para el usuario y no
pertenece a ningún caso de uso.

## call-policy-panel

Política de llamadas en el panel (`docs/specifications/call-policy-panel/functional.md`, `FR-CALLPANEL`, #135).

- [UC-CALLPANEL-001](call-policy-panel/UC-CALLPANEL-001-consultar-la-politica-guardada-en-el-panel.md): consultar la política guardada por `GET /policies/{device}/call`.
- [UC-CALLPANEL-002](call-policy-panel/UC-CALLPANEL-002-consultar-el-estado-de-aplicacion-de-la-politica.md): consultar el estado de aplicación y el último ack.
- [UC-CALLPANEL-003](call-policy-panel/UC-CALLPANEL-003-consultar-la-foto-de-la-agenda-en-el-panel.md): consultar la foto de la agenda y su última sincronización.
- [UC-CALLPANEL-004](call-policy-panel/UC-CALLPANEL-004-abrir-la-pagina-y-ver-la-politica-la-agenda-y-el-estado.md): abrir la página y ver política, agenda y estado.
- [UC-CALLPANEL-005](call-policy-panel/UC-CALLPANEL-005-elegir-contactos-y-numeros-permitidos.md): elegir contactos y números permitidos, sin tocar la agenda.
- [UC-CALLPANEL-006](call-policy-panel/UC-CALLPANEL-006-guardar-la-politica-desde-la-pagina.md): guardar la política desde la página.
- [UC-CALLPANEL-007](call-policy-panel/UC-CALLPANEL-007-suprimir-un-device-con-horas-de-sincronizacion-y-ack.md): la supresión borra las horas de sincronización y de ack.

FR-CALLPANEL-043 (documentación en `server/README.md`) no tiene comportamiento visible y no pertenece a ningún caso
de uso.

## lock-schedules

Franjas de bloqueo y estado de bloqueo (`docs/specifications/lock-schedules/functional.md`, `FR-LOCK`, #127).

- [UC-LOCK-001](lock-schedules/UC-LOCK-001-consultar-y-sustituir-las-franjas.md): consultar y sustituir las franjas de un device en el panel.
- [UC-LOCK-002](lock-schedules/UC-LOCK-002-rechazar-un-conjunto-de-franjas-invalido.md): rechazar un conjunto de franjas inválido sin cambiar nada.
- [UC-LOCK-003](lock-schedules/UC-LOCK-003-obtener-las-franjas-desde-el-device.md): el device obtiene sus franjas por el device API.
- [UC-LOCK-004](lock-schedules/UC-LOCK-004-pedir-un-bloqueo-manual.md): pedir un `LOCK` o `UNLOCK` manual desde el panel.
- [UC-LOCK-005](lock-schedules/UC-LOCK-005-crear-los-comandos-en-cada-cambio-de-franja.md): el server crea los comandos en cada cambio de franja.
- [UC-LOCK-006](lock-schedules/UC-LOCK-006-aplicar-franjas-nuevas-y-avisar-al-device.md): aplicar al momento las franjas nuevas y avisar al device.
- [UC-LOCK-007](lock-schedules/UC-LOCK-007-confirmar-un-bloqueo-con-el-ack.md): el ack `ok` del device cambia el estado de bloqueo.
- [UC-LOCK-008](lock-schedules/UC-LOCK-008-consultar-el-estado-de-bloqueo.md): consultar el estado de bloqueo y el estado deseado.
- [UC-LOCK-009](lock-schedules/UC-LOCK-009-fijar-la-zona-de-las-franjas.md): el operador fija la zona de las franjas con `ATALAYA_TIMEZONE`.
- [UC-LOCK-010](lock-schedules/UC-LOCK-010-reiniciar-el-server-con-franjas.md): reiniciar el server con franjas y órdenes manuales.
- [UC-LOCK-011](lock-schedules/UC-LOCK-011-suprimir-un-device-con-franjas.md): suprimir un device con sus datos de bloqueo.

FR-LOCK-025 (documentación en `server/README.md`) no tiene comportamiento visible y no pertenece a ningún caso de uso.

## locator-call-screening

Aplicación de la política de llamadas en el locator (`docs/specifications/locator-call-screening/functional.md`, `FR-CALLSCREEN`, #133). Toca emergencias: requiere revisión humana.

- [UC-CALLSCREEN-001](locator-call-screening/UC-CALLSCREEN-001-decidir-una-llamada-saliente.md): decidir una llamada saliente, también sin red.
- [UC-CALLSCREEN-002](locator-call-screening/UC-CALLSCREEN-002-decidir-una-llamada-entrante.md): decidir una llamada entrante, incluida la de número oculto.
- [UC-CALLSCREEN-003](locator-call-screening/UC-CALLSCREEN-003-permitir-la-agenda-del-device.md): permitir los números de la agenda del device en `ALL_CONTACTS`.
- [UC-CALLSCREEN-004](locator-call-screening/UC-CALLSCREEN-004-llamar-a-emergencias-con-cualquier-politica.md): llamar a emergencias con cualquier política y recibir la devolución.
- [UC-CALLSCREEN-005](locator-call-screening/UC-CALLSCREEN-005-arrancar-con-la-politica-guardada.md): arrancar con la política guardada y pedir la del server.
- [UC-CALLSCREEN-006](locator-call-screening/UC-CALLSCREEN-006-aplicar-update-call-policy-y-confirmarlo.md): aplicar `UPDATE_CALL_POLICY` y confirmarlo con el ack.
- [UC-CALLSCREEN-007](locator-call-screening/UC-CALLSCREEN-007-funcionar-sin-el-rol-o-sin-el-permiso.md): funcionar sin el rol de filtrado o sin el permiso de agenda.
- [UC-CALLSCREEN-008](locator-call-screening/UC-CALLSCREEN-008-no-dejar-registro-de-llamadas.md): no dejar registro de llamadas ni enviarlo.
- [UC-CALLSCREEN-009](locator-call-screening/UC-CALLSCREEN-009-conceder-el-rol-y-el-permiso-al-desplegar.md): conceder el rol y `READ_CONTACTS` al desplegar.
- [UC-CALLSCREEN-010](locator-call-screening/UC-CALLSCREEN-010-verificar-la-aplicacion-de-la-politica.md): verificar con tests de JVM y la lista manual.
- [UC-CALLSCREEN-011](locator-call-screening/UC-CALLSCREEN-011-normalizar-numeros-de-cualquier-region.md): normalizar los números de cualquier región, con longitudes variables (#197).
- [UC-CALLSCREEN-012](locator-call-screening/UC-CALLSCREEN-012-conservar-la-ventana-de-devolucion-tras-reiniciar.md): conservar la ventana de devolución de emergencia (2 h desde que se marca) tras reiniciar (#196).

## lock-panel

Franjas de bloqueo y estado de bloqueo en el panel (`docs/specifications/lock-panel/functional.md`, `FR-LOCKPANEL`, #130).

- [UC-LOCKPANEL-001](lock-panel/UC-LOCKPANEL-001-abrir-la-pagina-de-bloqueo-y-ver-las-franjas.md): abrir la página de bloqueo y ver las franjas.
- [UC-LOCKPANEL-002](lock-panel/UC-LOCKPANEL-002-ir-entre-el-listado-el-mapa-y-el-bloqueo.md): ir entre el listado, el mapa y la página de bloqueo.
- [UC-LOCKPANEL-003](lock-panel/UC-LOCKPANEL-003-editar-y-guardar-las-franjas.md): editar y guardar las franjas.
- [UC-LOCKPANEL-004](lock-panel/UC-LOCKPANEL-004-bloquear-o-desbloquear-ahora.md): bloquear o desbloquear ahora.
- [UC-LOCKPANEL-005](lock-panel/UC-LOCKPANEL-005-ver-el-estado-real-y-el-de-la-politica.md): ver el estado de bloqueo real, el deseado y el de la política.
- [UC-LOCKPANEL-006](lock-panel/UC-LOCKPANEL-006-seguir-el-estado-con-la-consulta-periodica.md): seguir el estado con la consulta periódica cada 10 s.
- [UC-LOCKPANEL-007](lock-panel/UC-LOCKPANEL-007-consultar-el-ultimo-comando-de-bloqueo.md): consultar el último comando de bloqueo en `lock-state`.

## locator-clock-kiosk

Kiosko de reloj del locator (`docs/specifications/locator-clock-kiosk/functional.md`, `FR-KIOSK`, #128).

- [UC-KIOSK-001](locator-clock-kiosk/UC-KIOSK-001-ver-el-kiosko-de-reloj.md): ver el kiosko de reloj a pantalla completa.
- [UC-KIOSK-002](locator-clock-kiosk/UC-KIOSK-002-entrar-y-salir-por-franja-sin-red.md): entrar y salir del kiosko por franja, también sin red.
- [UC-KIOSK-003](locator-clock-kiosk/UC-KIOSK-003-reevaluar-ante-cambio-de-hora-o-zona.md): reevaluar ante un cambio de hora o de zona horaria.
- [UC-KIOSK-004](locator-clock-kiosk/UC-KIOSK-004-aplicar-un-lock-o-unlock-y-confirmarlo.md): aplicar un `LOCK` o `UNLOCK` y confirmarlo con el ack.
- [UC-KIOSK-005](locator-clock-kiosk/UC-KIOSK-005-conservar-la-orden-en-vigor-tras-reiniciar.md): conservar la orden en vigor tras reiniciar.
- [UC-KIOSK-006](locator-clock-kiosk/UC-KIOSK-006-arrancar-y-aplicar-las-franjas-guardadas.md): arrancar y aplicar las franjas guardadas.
- [UC-KIOSK-007](locator-clock-kiosk/UC-KIOSK-007-recargar-las-franjas-con-reload-lock-schedules.md): recargar las franjas con `RELOAD_LOCK_SCHEDULES`.
- [UC-KIOSK-008](locator-clock-kiosk/UC-KIOSK-008-conceder-los-permisos-del-kiosko.md): conceder los permisos del kiosko al desplegar.
- [UC-KIOSK-009](locator-clock-kiosk/UC-KIOSK-009-usar-el-device-con-el-kiosko-visible.md): usar el device con el kiosko visible.
- [UC-KIOSK-010](locator-clock-kiosk/UC-KIOSK-010-verificar-el-kiosko.md): verificar con tests de JVM y la lista manual.

## refresh-button

Botón «Actualizar ahora» del mapa (`docs/specifications/refresh-button/functional.md`, `FR-REFRESH`).

- [UC-REFRESH-001](refresh-button/UC-REFRESH-001-pedir-actualizacion-desde-el-mapa.md): pedir una actualización desde el mapa.
- [UC-REFRESH-002](refresh-button/UC-REFRESH-002-ver-el-fix-nuevo.md): ver el fix nuevo en el mapa.

## live-map

Mapa de hoy en vivo (`docs/specifications/live-map/functional.md`, `FR-LIVEMAP`).

- [UC-LIVEMAP-001](live-map/UC-LIVEMAP-001-ver-avanzar-el-recorrido-de-hoy.md): ver avanzar el recorrido de hoy sin recargar; sin fixes nuevos, hoy sin fixes y consulta fallida.
- [UC-LIVEMAP-002](live-map/UC-LIVEMAP-002-ocultar-y-volver-a-la-pestana.md): sin consultas con la pestaña oculta y consulta al momento al volver.
- [UC-LIVEMAP-003](live-map/UC-LIVEMAP-003-ver-otro-dia-sin-consulta-periodica.md): sin consultas periódicas con otro día seleccionado o un device que no existe.

## locator-status-screen

Pantalla de estado del locator (`docs/specifications/locator-status-screen/functional.md`, `FR-LOCSTATUS`).

- [UC-LOCSTATUS-001](locator-status-screen/UC-LOCSTATUS-001-ver-la-pantalla-de-estado.md): ver la pantalla de estado del locator.
- [UC-LOCSTATUS-002](locator-status-screen/UC-LOCSTATUS-002-verificar-el-locator.md): verificar el locator con Gradle y la lista de comprobación manual.

## locator-one-shot

Fix one-shot del locator (`docs/specifications/locator-one-shot/functional.md`, `FR-ONESHOT`).

- [UC-ONESHOT-001](locator-one-shot/UC-ONESHOT-001-obtener-un-fix-a-tiempo.md): obtener un fix one-shot a tiempo arrancando el servicio de ubicación.
- [UC-ONESHOT-002](locator-one-shot/UC-ONESHOT-002-usar-la-alternativa.md): usar la última posición conocida o la ubicación por red.
- [UC-ONESHOT-003](locator-one-shot/UC-ONESHOT-003-reporte-sin-ubicacion.md): producir un reporte sin ubicación.
- [UC-ONESHOT-004](locator-one-shot/UC-ONESHOT-004-leer-la-cache-del-ultimo-fix.md): leer la caché del último fix con root.
- [UC-ONESHOT-005](locator-one-shot/UC-ONESHOT-005-verificar-el-one-shot.md): verificar el one-shot con tests de JVM y la lista manual.

## locator-offline-queue

Cola offline del locator (`docs/specifications/locator-offline-queue/functional.md`, `FR-OFFQUEUE`).

- [UC-OFFQUEUE-001](locator-offline-queue/UC-OFFQUEUE-001-encolar-y-enviar-un-reporte-con-red.md): encolar un reporte y enviarlo con red; id del device; lote rechazado con `400`.
- [UC-OFFQUEUE-002](locator-offline-queue/UC-OFFQUEUE-002-enviar-la-cola-al-volver-la-red.md): acumular reportes sin red y enviarlos en lotes al volver la red.
- [UC-OFFQUEUE-003](locator-offline-queue/UC-OFFQUEUE-003-reintentar-y-reenviar-tras-un-fallo.md): reintentar con espera creciente y reenviar tras una confirmación perdida sin duplicar.
- [UC-OFFQUEUE-004](locator-offline-queue/UC-OFFQUEUE-004-descartar-lo-caducado-y-lo-que-excede.md): descartar lo de más de 7 días y lo que excede 5000 elementos.
- [UC-OFFQUEUE-005](locator-offline-queue/UC-OFFQUEUE-005-ver-el-envio-y-la-cola-en-la-pantalla.md): ver el último envío y los elementos en cola en la pantalla de estado.
- [UC-OFFQUEUE-006](locator-offline-queue/UC-OFFQUEUE-006-verificar-la-cola-offline.md): verificar la cola offline con tests de JVM y la lista manual.

## locator-foreground-service

Servicio en primer plano del locator (`docs/specifications/locator-foreground-service/functional.md`, `FR-FGSERVICE`).

- [UC-FGSERVICE-001](locator-foreground-service/UC-FGSERVICE-001-arrancar-y-pedir-un-fix-desde-un-shell-root.md): arrancar el servicio y pedir un fix desde un shell root.
- [UC-FGSERVICE-002](locator-foreground-service/UC-FGSERVICE-002-iniciar-el-servicio-al-arrancar-el-device.md): iniciar el servicio al arrancar el device.
- [UC-FGSERVICE-003](locator-foreground-service/UC-FGSERVICE-003-ver-y-descartar-la-notificacion.md): ver y descartar la notificación del servicio.
- [UC-FGSERVICE-004](locator-foreground-service/UC-FGSERVICE-004-reanudar-el-servicio-tras-matar-el-proceso.md): reanudar el servicio tras matar Android el proceso.
- [UC-FGSERVICE-005](locator-foreground-service/UC-FGSERVICE-005-pedir-un-fix-sin-permisos.md): pedir un fix sin permiso de ubicación o de notificaciones.
- [UC-FGSERVICE-006](locator-foreground-service/UC-FGSERVICE-006-conceder-y-fijar-los-permisos.md): conceder y fijar los permisos del locator en el despliegue.
- [UC-FGSERVICE-007](locator-foreground-service/UC-FGSERVICE-007-verificar-el-servicio.md): verificar el servicio con tests de JVM y la lista de comprobación.

## locator-tracking

Rastreo continuo del locator (`docs/specifications/locator-tracking/functional.md`, `FR-TRACKING`).

- [UC-TRACKING-001](locator-tracking/UC-TRACKING-001-registrar-el-recorrido-en-movimiento.md): registrar el recorrido en movimiento con red.
- [UC-TRACKING-002](locator-tracking/UC-TRACKING-002-detenerse-y-reanudar-la-marcha.md): dejar un punto al detenerse, no pedir ubicación quieto y reanudar la marcha.
- [UC-TRACKING-003](locator-tracking/UC-TRACKING-003-guardar-lecturas-pasivas.md): guardar las lecturas pasivas de otras apps.
- [UC-TRACKING-004](locator-tracking/UC-TRACKING-004-rastrear-sin-red.md): rastrear sin red y enviar al volver la red.
- [UC-TRACKING-005](locator-tracking/UC-TRACKING-005-rastreo-siempre-activo.md): rastreo siempre activo, también tras reiniciar el device.
- [UC-TRACKING-006](locator-tracking/UC-TRACKING-006-actualizar-ahora-durante-el-rastreo.md): pedir un fix one-shot durante el rastreo.
- [UC-TRACKING-007](locator-tracking/UC-TRACKING-007-verificar-el-rastreo.md): verificar el rastreo con tests de JVM y la lista manual.
- [UC-TRACKING-008](locator-tracking/UC-TRACKING-008-pasar-a-quieto-por-falta-de-movimiento.md): pasar a quieto por falta de movimiento cuando el device ya estaba quieto al arrancar.
- [UC-TRACKING-009](locator-tracking/UC-TRACKING-008-usar-el-permiso-concedido-con-el-rastreo-activo.md): usar el reconocimiento de actividad concedido con el rastreo ya activo, sin reiniciar nada.

## locator-high-accuracy

Alta precisión en movimiento (`docs/specifications/locator-high-accuracy/functional.md`, `FR-HIACC`, #112).

- [UC-HIACC-001](locator-high-accuracy/UC-HIACC-001-pedir-alta-precision-en-movimiento.md): pedir alta precisión en movimiento, sin cambios según el `acc`.
- [UC-HIACC-002](locator-high-accuracy/UC-HIACC-002-detenerse-con-punto-de-parada-de-alta-precision.md): detenerse con un punto de parada de alta precisión y ninguna petición después.
- [UC-HIACC-003](locator-high-accuracy/UC-HIACC-003-no-usar-alta-precision-en-rastreo-reducido.md): no usar alta precisión en rastreo reducido.
- [UC-HIACC-004](locator-high-accuracy/UC-HIACC-004-verificar-la-alta-precision-en-movimiento.md): verificar con tests de JVM y la lista manual.

## locator-hybrid-accuracy

Retirada por #112: la sustituye `locator-high-accuracy`. Se conserva como historia.

Precisión híbrida del rastreo (`docs/specifications/locator-hybrid-accuracy/functional.md`, `FR-HYBRID`).

- [UC-HYBRID-001](locator-hybrid-accuracy/UC-HYBRID-001-pasar-a-alta-precision-con-mala-precision.md): pasar a alta precisión en movimiento tras una lectura con `acc` > 100 m.
- [UC-HYBRID-002](locator-hybrid-accuracy/UC-HYBRID-002-volver-a-precision-equilibrada.md): volver a precisión equilibrada tras 3 lecturas seguidas con `acc` ≤ 50 m.
- [UC-HYBRID-003](locator-hybrid-accuracy/UC-HYBRID-003-detenerse-en-alta-precision.md): detenerse en alta precisión sin dejar ninguna petición activa.
- [UC-HYBRID-004](locator-hybrid-accuracy/UC-HYBRID-004-verificar-la-precision-hibrida.md): verificar la precisión híbrida con tests de JVM y la lista manual.

## locator-low-battery

Rastreo reducido con batería baja (`docs/specifications/locator-low-battery/functional.md`, `FR-LOWBATT`).

- [UC-LOWBATT-001](locator-low-battery/UC-LOWBATT-001-pasar-a-rastreo-reducido-en-movimiento.md): pasar a rastreo reducido en movimiento con menos de 15 % y sin cargar.
- [UC-LOWBATT-002](locator-low-battery/UC-LOWBATT-002-volver-al-rastreo-normal.md): volver al rastreo normal al cargar o con 20 % o más.
- [UC-LOWBATT-003](locator-low-battery/UC-LOWBATT-003-rastreo-reducido-estando-quieto.md): rastreo reducido estando quieto, al moverse y al detenerse.
- [UC-LOWBATT-004](locator-low-battery/UC-LOWBATT-004-arrancar-con-bateria-baja.md): arrancar el servicio con batería baja.
- [UC-LOWBATT-005](locator-low-battery/UC-LOWBATT-005-actualizar-ahora-en-rastreo-reducido.md): «Actualizar ahora» en rastreo reducido.
- [UC-LOWBATT-006](locator-low-battery/UC-LOWBATT-006-verificar-el-rastreo-reducido.md): verificar el rastreo reducido con tests de JVM y la lista manual.

## tracking-status

Estado del rastreo en el panel (`docs/specifications/tracking-status/functional.md`, `FR-TRKSTATUS`).

- [UC-TRKSTATUS-001](tracking-status/UC-TRKSTATUS-001-enviar-el-estado-del-rastreo-en-una-muestra.md): el device envía el estado del rastreo en una muestra del lote; locator antiguo, reenvío y `400`.
- [UC-TRKSTATUS-002](tracking-status/UC-TRKSTATUS-002-consultar-el-estado-del-rastreo-por-ruta.md): consultar el estado del rastreo en `sample` de `GET /status/{device}`.
- [UC-TRKSTATUS-003](tracking-status/UC-TRKSTATUS-003-ver-el-estado-del-rastreo-en-el-mapa.md): ver la línea «Rastreo: …» en el bloque de estado del mapa.
- [UC-TRKSTATUS-004](tracking-status/UC-TRKSTATUS-004-informar-el-estado-al-arrancar-y-al-cambiar.md): el locator informa el estado al arrancar el servicio y al cambiar de estado.
- [UC-TRKSTATUS-005](tracking-status/UC-TRKSTATUS-005-informar-sin-permiso-de-ubicacion.md): el one-shot sin permiso de ubicación informa `no_permission`.
- [UC-TRKSTATUS-006](tracking-status/UC-TRKSTATUS-006-verificar-el-estado-del-rastreo.md): verificar con tests del server y de JVM, READMEs y la lista manual.
- [UC-TRKSTATUS-007](tracking-status/UC-TRKSTATUS-007-ver-el-rastreo-antirrobo-en-el-panel.md): enviar y ver el estado `anti_theft`, «Rastreo: antirrobo» en el mapa (#146).

FR-TRKSTATUS-026 (tests y `server/README.md`) no tiene comportamiento visible y no pertenece a ningún caso de uso.

## anti-theft-mode

Ciclo del modo antirrobo (`docs/specifications/anti-theft-mode/functional.md`, `FR-ANTITHEFT`, #145, parte de #122). Cambio sensible (adyacente al SOS): requiere revisión humana.

- [UC-ANTITHEFT-001](anti-theft-mode/UC-ANTITHEFT-001-activar-el-modo-antirrobo.md): activar el modo antirrobo de un device, con fin a +1 h.
- [UC-ANTITHEFT-002](anti-theft-mode/UC-ANTITHEFT-002-renovar-el-modo-antirrobo.md): renovar la activación vigente, sin límite.
- [UC-ANTITHEFT-003](anti-theft-mode/UC-ANTITHEFT-003-desactivar-el-modo-antirrobo.md): desactivar la activación vigente.
- [UC-ANTITHEFT-004](anti-theft-mode/UC-ANTITHEFT-004-expirar-la-activacion-al-llegar-el-fin.md): el server expira la activación al llegar el fin, también tras un reinicio.
- [UC-ANTITHEFT-005](anti-theft-mode/UC-ANTITHEFT-005-consultar-la-activacion-y-el-historial-en-el-panel.md): consultar la activación vigente y el historial en el panel.
- [UC-ANTITHEFT-006](anti-theft-mode/UC-ANTITHEFT-006-consultar-el-estado-del-modo-antirrobo-desde-el-device.md): el device consulta su estado por el device API.
- [UC-ANTITHEFT-007](anti-theft-mode/UC-ANTITHEFT-007-suprimir-un-device-con-activaciones.md): la supresión de un device borra sus activaciones y eventos.

Desde #150 (activar desde el device):

- [UC-ANTITHEFT-008](anti-theft-mode/UC-ANTITHEFT-008-activar-el-modo-antirrobo-desde-el-device.md): el device activa el modo por el device API, registrado con `by` `device`.
- [UC-ANTITHEFT-009](anti-theft-mode/UC-ANTITHEFT-009-el-device-no-desactiva-ni-renueva.md): el device no desactiva ni renueva (`404`); desactivar desde el móvil llega con #140.

Desde #146 (aviso al device):

- [UC-ANTITHEFT-010](anti-theft-mode/UC-ANTITHEFT-010-avisar-al-device-al-activar-renovar-o-desactivar.md): el server crea `ANTI_THEFT_CHANGED` al activar, renovar y desactivar (#146).
- [UC-ANTITHEFT-011](anti-theft-mode/UC-ANTITHEFT-011-recibir-el-aviso-y-no-recibirlo-al-expirar.md): el device recibe el aviso por la conexión o la cola; la expiración no lo crea (#146).

FR-ANTITHEFT-030, FR-ANTITHEFT-042 y FR-ANTITHEFT-051 (documentación en `server/README.md`) no tienen comportamiento visible y no
pertenecen a ningún caso de uso.

## anti-theft-alarm

Alarma del modo antirrobo desde el panel (`docs/specifications/anti-theft-alarm/functional.md`, `FR-ALARM`, #199, parte de #142). Cambio sensible (adyacente al SOS y al modo antirrobo): requiere revisión humana.

- [UC-ALARM-001](anti-theft-alarm/UC-ALARM-001-hacer-sonar-la-alarma.md): hacer sonar la alarma; pendiente, sonando o error según el ack.
- [UC-ALARM-002](anti-theft-alarm/UC-ALARM-002-parar-la-alarma-desde-el-panel.md): parar la alarma desde el panel.
- [UC-ALARM-003](anti-theft-alarm/UC-ALARM-003-caducar-la-orden-no-entregada.md): caducar a los 15 min la orden no entregada.
- [UC-ALARM-004](anti-theft-alarm/UC-ALARM-004-parar-la-alarma-al-cerrarse-el-modo.md): anular o parar la alarma al cerrarse el modo.
- [UC-ALARM-005](anti-theft-alarm/UC-ALARM-005-informar-la-parada-y-los-intentos-de-pin.md): el device informa de la parada y de los intentos de PIN fallidos.
- [UC-ALARM-006](anti-theft-alarm/UC-ALARM-006-consultar-la-alarma-y-su-historial.md): consultar la alarma actual y el registro de alarmas.
- [UC-ALARM-007](anti-theft-alarm/UC-ALARM-007-usar-el-bloque-alarma-de-la-pagina.md): usar el bloque «Alarma» de la página del modo antirrobo.
- [UC-ALARM-008](anti-theft-alarm/UC-ALARM-008-rutas-de-la-alarma-solo-en-su-listener.md): las rutas existen solo en su listener.
- [UC-ALARM-009](anti-theft-alarm/UC-ALARM-009-suprimir-un-device-con-alarmas.md): la supresión borra las alarmas; la purga no.

FR-ALARM-048 y FR-ALARM-049 (documentación y datos de ejemplo) no tienen comportamiento visible y no pertenecen a ningún
caso de uso.

## device-info

Información del device en el modo antirrobo (`docs/specifications/device-info/functional.md`, `FR-DEVINFO`, #204, parte de #143). Cambio sensible (adyacente al modo antirrobo): requiere revisión humana.

- [UC-DEVINFO-001](device-info/UC-DEVINFO-001-pedir-la-informacion-al-activar-el-modo.md): pedir la información al activar el modo.
- [UC-DEVINFO-002](device-info/UC-DEVINFO-002-pedir-la-informacion-desde-el-panel.md): «Pedir información» desde el panel, sin duplicar la pendiente.
- [UC-DEVINFO-003](device-info/UC-DEVINFO-003-entregar-el-comando-y-conservar-la-peticion-pendiente.md): entregar el comando; la petición pendiente no caduca.
- [UC-DEVINFO-004](device-info/UC-DEVINFO-004-responder-con-la-informacion-del-device.md): el device responde; historial del modo o general.
- [UC-DEVINFO-005](device-info/UC-DEVINFO-005-confirmar-con-error-la-peticion-de-informacion.md): ack `error` del comando.
- [UC-DEVINFO-006](device-info/UC-DEVINFO-006-consultar-la-informacion-y-sus-respuestas.md): consultar la información actual y todas las respuestas.
- [UC-DEVINFO-007](device-info/UC-DEVINFO-007-ver-y-pedir-la-informacion-en-la-pagina.md): ver y pedir la información en la página del modo antirrobo.
- [UC-DEVINFO-008](device-info/UC-DEVINFO-008-rutas-de-la-informacion-solo-en-su-listener.md): las rutas existen solo en su listener.
- [UC-DEVINFO-009](device-info/UC-DEVINFO-009-suprimir-un-device-con-informacion.md): la supresión borra la información; la purga no.

FR-DEVINFO-039 y FR-DEVINFO-040 (documentación y datos de ejemplo) no tienen comportamiento visible y no pertenecen a
ningún caso de uso.

## locator-anti-theft-button

Botón del modo antirrobo en la pantalla del locator (`docs/specifications/locator-anti-theft-button/functional.md`, `FR-LOCANTITHEFT`, #150, parte de #122). Cambio sensible (adyacente al SOS): requiere revisión humana.

- [UC-LOCANTITHEFT-001](locator-anti-theft-button/UC-LOCANTITHEFT-001-ver-el-estado-del-modo-antirrobo.md): ver el estado del modo antirrobo; activo sin botón, inactivo, consulta fallida.
- [UC-LOCANTITHEFT-002](locator-anti-theft-button/UC-LOCANTITHEFT-002-activar-el-modo-antirrobo-con-un-toque.md): activar con un toque, sin confirmación; fallo sin nada pendiente.
- [UC-LOCANTITHEFT-003](locator-anti-theft-button/UC-LOCANTITHEFT-003-verificar-el-boton-del-modo-antirrobo.md): verificar con tests de JVM y la lista manual.

## locator-anti-theft-tracking

Rastreo de alta frecuencia en modo antirrobo (`docs/specifications/locator-anti-theft-tracking/functional.md`, `FR-ATTRACK`, #146, parte de #122). Cambio sensible (modo antirrobo, adyacente al SOS): requiere revisión humana.

- [UC-ATTRACK-001](locator-anti-theft-tracking/UC-ATTRACK-001-entrar-en-alta-frecuencia-al-activar.md): entrar en alta frecuencia al activar: aviso, consulta, ack, primer punto en 60 s.
- [UC-ATTRACK-002](locator-anti-theft-tracking/UC-ATTRACK-002-rastrear-cada-30-s-quieto-o-en-movimiento.md): un punto cada 30 s, quieto o en movimiento, que llega al mapa.
- [UC-ATTRACK-003](locator-anti-theft-tracking/UC-ATTRACK-003-renovar-sin-cortar-la-peticion.md): renovar sin cortar la petición.
- [UC-ATTRACK-004](locator-anti-theft-tracking/UC-ATTRACK-004-volver-al-rastreo-normal-al-desactivar-o-expirar.md): volver al rastreo normal al desactivar o al llegar el fin, también sin red.
- [UC-ATTRACK-005](locator-anti-theft-tracking/UC-ATTRACK-005-consulta-fallida-o-aviso-repetido.md): consulta fallida, ack `error`, aviso repetido y sin consulta periódica.
- [UC-ATTRACK-006](locator-anti-theft-tracking/UC-ATTRACK-006-retomar-la-alta-frecuencia-tras-un-reinicio.md): retomar la alta frecuencia tras un reinicio, sin red.
- [UC-ATTRACK-007](locator-anti-theft-tracking/UC-ATTRACK-007-bateria-baja-durante-la-activacion.md): batería por debajo del 5 % sin cargar durante la activación.
- [UC-ATTRACK-008](locator-anti-theft-tracking/UC-ATTRACK-008-rastrear-con-el-proveedor-gps-sin-google-play-services.md): proveedor `gps` sin Google Play services.
- [UC-ATTRACK-009](locator-anti-theft-tracking/UC-ATTRACK-009-sin-interruptor-y-sin-delatar.md): sin interruptor y con la notificación sin cambios.
- [UC-ATTRACK-010](locator-anti-theft-tracking/UC-ATTRACK-010-verificar-el-rastreo-de-alta-frecuencia.md): verificar con tests de JVM y la lista manual.

## anti-theft-alerts

Avisos del modo antirrobo por SMS y llamada (`docs/specifications/anti-theft-alerts/functional.md`, `FR-ANTIALERT`, #151, parte de #122). Decisión del canal: ADR 0008. Cambio sensible (SMS, llamadas, permisos): requiere revisión humana.

- [UC-ANTIALERT-001](anti-theft-alerts/UC-ANTIALERT-001-configurar-los-numeros-de-aviso.md): configurar los números de aviso de un device en el panel.
- [UC-ANTIALERT-002](anti-theft-alerts/UC-ANTIALERT-002-rechazar-una-lista-de-numeros-invalida.md): rechazar una lista inválida sin cambiar nada.
- [UC-ANTIALERT-003](anti-theft-alerts/UC-ANTIALERT-003-registrar-el-aviso-de-un-evento.md): registrar el aviso de cada evento, con o sin destinatarios.
- [UC-ANTIALERT-004](anti-theft-alerts/UC-ANTIALERT-004-consultar-los-avisos-desde-el-device.md): el device consulta sus avisos.
- [UC-ANTIALERT-005](anti-theft-alerts/UC-ANTIALERT-005-enviar-los-resultados-de-un-aviso.md): el device envía los resultados de un aviso.
- [UC-ANTIALERT-006](anti-theft-alerts/UC-ANTIALERT-006-rutas-solo-en-su-listener.md): las rutas existen solo en su listener.
- [UC-ANTIALERT-007](anti-theft-alerts/UC-ANTIALERT-007-suprimir-un-device-con-numeros-y-avisos.md): la supresión borra números y resultados; la purga no.
- [UC-ANTIALERT-008](anti-theft-alerts/UC-ANTIALERT-008-abrir-la-pagina-del-modo-antirrobo.md): abrir la página del modo antirrobo desde el listado o el mapa.
- [UC-ANTIALERT-009](anti-theft-alerts/UC-ANTIALERT-009-activar-renovar-y-desactivar-desde-la-pagina.md): activar, renovar y desactivar desde la página.
- [UC-ANTIALERT-010](anti-theft-alerts/UC-ANTIALERT-010-editar-y-guardar-los-numeros-en-la-pagina.md): editar y guardar los números en la página.
- [UC-ANTIALERT-011](anti-theft-alerts/UC-ANTIALERT-011-ver-el-resultado-de-los-avisos-en-el-panel.md): ver el resultado de los avisos por evento y por número.
- [UC-ANTIALERT-012](anti-theft-alerts/UC-ANTIALERT-012-consultar-y-guardar-los-avisos-en-el-locator.md): el locator consulta y guarda sus avisos.
- [UC-ANTIALERT-013](anti-theft-alerts/UC-ANTIALERT-013-avisar-un-evento-con-sms-y-llamadas.md): el locator avisa un evento con SMS y llamadas.
- [UC-ANTIALERT-014](anti-theft-alerts/UC-ANTIALERT-014-avisar-solo-el-ultimo-evento-tras-estar-sin-datos.md): avisar solo el último evento tras estar sin datos.
- [UC-ANTIALERT-015](anti-theft-alerts/UC-ANTIALERT-015-avisar-el-fin-sin-datos.md): avisar el fin de la activación sin datos.
- [UC-ANTIALERT-016](anti-theft-alerts/UC-ANTIALERT-016-avisar-sin-permisos-y-sin-dejar-rastro.md): fallos por permisos y logs sin datos personales.
- [UC-ANTIALERT-017](anti-theft-alerts/UC-ANTIALERT-017-conceder-los-permisos-de-aviso-al-desplegar.md): el agente concede `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS`.

FR-ANTIALERT-010 (datos de ejemplo) y FR-ANTIALERT-069 (documentación en los README) no tienen comportamiento visible y no
pertenecen a ningún caso de uso.

## retention

- [UC-RETENTION-001 Purga periódica](retention/UC-RETENTION-001-purga-periodica.md)
- [UC-RETENTION-002 Purga al arrancar](retention/UC-RETENTION-002-purga-al-arrancar.md)
- [UC-RETENTION-003 Configurar la retención](retention/UC-RETENTION-003-configurar-la-retencion.md)
- [UC-RETENTION-004 Reenvío de datos antiguos](retention/UC-RETENTION-004-reenvio-de-datos-antiguos.md)

## agent-permissions

- [UC-AGENTPERM-001 Permisos del locator sin tocar el móvil](agent-permissions/UC-AGENTPERM-001-permisos-del-locator-sin-tocar-el-movil.md)

## agent-call-screening-role

Rol de filtrado de llamadas asignado por el agente (`docs/specifications/agent-call-screening-role/functional.md`, `FR-AGENTROLE`, #134). Cambio privilegiado del módulo Magisk: requiere revisión humana.

- [UC-AGENTROLE-001](agent-call-screening-role/UC-AGENTROLE-001-recuperar-el-rol-perdido.md): recuperar el rol perdido en el ciclo siguiente.
- [UC-AGENTROLE-002](agent-call-screening-role/UC-AGENTROLE-002-asignar-el-rol-tras-reiniciar-o-actualizar.md): asignar el rol tras reiniciar o actualizar el módulo o el locator.
- [UC-AGENTROLE-003](agent-call-screening-role/UC-AGENTROLE-003-fallo-al-asignar-el-rol.md): fallo al asignar el rol, una línea de log por versión.
- [UC-AGENTROLE-004](agent-call-screening-role/UC-AGENTROLE-004-verificar-el-rol-en-el-device-de-referencia.md): verificar con la lista manual del device de referencia.

## agent-kiosk-hardening

Especificación: [agent-kiosk-hardening](../specifications/agent-kiosk-hardening/functional.md) (#129).

- [UC-AGENTKIOSK-001 Aplicar el refuerzo al pasar a `LOCKED`](agent-kiosk-hardening/UC-AGENTKIOSK-001-aplicar-el-refuerzo-al-pasar-a-locked.md)
- [UC-AGENTKIOSK-002 Quitar el refuerzo al pasar a `NORMAL`](agent-kiosk-hardening/UC-AGENTKIOSK-002-quitar-el-refuerzo-al-pasar-a-normal.md)
- [UC-AGENTKIOSK-003 Devolver el kiosko al frente](agent-kiosk-hardening/UC-AGENTKIOSK-003-devolver-el-kiosko-al-frente.md)
- [UC-AGENTKIOSK-004 Reproducción en curso y apps nuevas durante el refuerzo](agent-kiosk-hardening/UC-AGENTKIOSK-004-reproduccion-en-curso-y-apps-nuevas.md)
- [UC-AGENTKIOSK-005 Reaplicar el refuerzo al arrancar el device](agent-kiosk-hardening/UC-AGENTKIOSK-005-reaplicar-el-refuerzo-al-arrancar.md)
- [UC-AGENTKIOSK-006 Fallos al aplicar el refuerzo](agent-kiosk-hardening/UC-AGENTKIOSK-006-fallos-al-aplicar-el-refuerzo.md)
- [UC-AGENTKIOSK-007 Verificar el refuerzo](agent-kiosk-hardening/UC-AGENTKIOSK-007-verificar-el-refuerzo.md)

## agent-test-suite

Especificación: [agent-test-suite](../specifications/agent-test-suite/functional.md) (#215, parte de #214).

- [UC-AGENTTEST-001 Ejecutar la suite con `sh` y con `busybox sh`](agent-test-suite/UC-AGENTTEST-001-ejecutar-la-suite-con-sh-y-con-busybox.md)
- [UC-AGENTTEST-002 Detectar un comando de red o de captura en el módulo](agent-test-suite/UC-AGENTTEST-002-detectar-red-o-captura-en-el-modulo.md)
- [UC-AGENTTEST-003 Leer cómo correr la suite en el README](agent-test-suite/UC-AGENTTEST-003-leer-como-correr-la-suite-en-el-readme.md)

## fdn-hardening

Especificación: [fdn-hardening](../specifications/fdn-hardening/functional.md).

- [UC-FDN-001 Activar la marcación fija en la SIM](fdn-hardening/UC-FDN-001-activar-la-marcacion-fija-en-la-sim.md)
- [UC-FDN-002 Desactivar la marcación fija](fdn-hardening/UC-FDN-002-desactivar-la-marcacion-fija.md)
