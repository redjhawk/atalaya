# Locator: servicio en primer plano con notificación, arranque y orden por línea de comandos

Origen: issue #30 (padre #1, sobre #26). Descripción hecha suya por el owner y respuestas a las preguntas en los
comentarios de la issue (2026-12-01). Contexto: `README-telemetria-ubicacion.md` §2.1 («Ejecución», «Permisos») y §2.2
(«Disparo de ubicación»). Se apoya en el fix one-shot de `docs/specifications/locator-one-shot/functional.md` y corrige
FR-ONESHOT-012 y FR-ONESHOT-019: el servicio ya no se detiene al terminar el one-shot. Decisión: ADR 0005.

## Propósito

El servicio de ubicación del locator está siempre activo como servicio en primer plano de tipo ubicación, y siempre con
su notificación visible: nunca funciona de forma oculta (SCOPE.md, «Principio»). La notificación es mínima y
silenciosa. Se inicia solo al arrancar el device, lo puede iniciar el agente o el operador, Android lo vuelve a arrancar
si mata el proceso y no hay forma de pararlo desde el locator. Desde la línea de comandos del device (shell root) se
arranca el servicio y se pide un fix one-shot sin el server. El manifiesto declara solo los permisos necesarios.

## Actores

- **Locator**: corre el servicio de ubicación y muestra su notificación.
- **Agente** (o el operador con un shell root): arranca el servicio, pide un fix one-shot y lee la caché del último fix.
  En el despliegue, el operador concede los permisos con root y los fija por política.
- **Persona del device**: ve la notificación mientras el servicio funciona.
- **Android**: entrega el aviso de arranque completado y vuelve a arrancar el servicio si mata el proceso.

## Alcance

- Servicio de ubicación siempre activo tras arrancarse, con su notificación visible, también después de cada one-shot.
- Texto de la notificación en reposo y durante un one-shot; notificación silenciosa que vuelve si se descarta.
- Inicio del servicio al arrancar el device y nuevo arranque automático si Android mata el proceso.
- Arranque del servicio y petición de un fix one-shot desde un shell root.
- Comportamiento sin permiso de ubicación o sin permiso de notificaciones.
- Permisos declarados en el manifiesto.
- `apps/locator/README.md`: descripción, comandos de despliegue de permisos y lista de comprobación manual.

## Exclusiones

- Rastreo continuo, envío de reportes al server, cola offline y conexión de comandos: otras issues. Mientras el servicio
  está en reposo no pide ubicación. Corregido por #83: en reposo funciona el rastreo continuo
  (`docs/specifications/locator-tracking/functional.md`).
- Conceder los permisos y fijarlos por política en el device, y volver a aplicarlos tras actualizaciones o reinicios: lo
  hacen el despliegue y el agente (#3), no el código del locator. El locator solo documenta los comandos
  (FR-FGSERVICE-021).
- Impedir que se pare el locator con herramientas de Android ajenas al locator (forzar detención en Ajustes, «Detener»
  en el administrador de apps activas, desinstalar): lo cubren el despliegue (app systemizada) y el agente, que mantiene
  vivo el locator (#3). Tras una de esas paradas Android no deja que el servicio se reanude solo; vuelve con el siguiente
  arranque del device o cuando lo arranque el agente.
- El contrato con el agente más allá de arrancar el servicio y leer la caché del último fix: #3. El módulo Magisk y sus
  scripts no cambian.
- Pedir permisos a la persona del device: la pantalla de estado sigue sin pedir ninguno (FR-LOCSTATUS-007).
- Cambios en el fix one-shot (tiempo límite, alternativa, reporte, caché): siguen como en FR-ONESHOT-001 a
  FR-ONESHOT-011, FR-ONESHOT-020 y FR-ONESHOT-021.

## Definiciones

- **En reposo**: el servicio de ubicación funciona sin ningún one-shot en curso.
- **Permiso de ubicación**: ubicación precisa o aproximada concedida a la app.
- **Permiso de notificaciones**: Android deja a la app mostrar notificaciones (`POST_NOTIFICATIONS` concedido y
  notificaciones de la app activadas).

## Servicio y notificación

- **FR-FGSERVICE-001**: Mientras el servicio de ubicación funciona, Android muestra una notificación del locator, en
  español, en la barra de notificaciones. No hay ningún momento en que el servicio funcione sin su notificación.
- **FR-FGSERVICE-002**: El servicio de ubicación es un servicio en primer plano de tipo ubicación: en el device,
  `dumpsys activity services com.jorge.locator` lo muestra como servicio en primer plano con tipo `location` mientras
  funciona con permiso de ubicación.
- **FR-FGSERVICE-003**: Arrancar el servicio cuando ya funciona no crea otra notificación ni un segundo servicio: sigue
  habiendo una sola notificación del locator.
- **FR-FGSERVICE-012**: El texto de la notificación es «Atalaya activo» en reposo y «Obteniendo la ubicación» mientras
  dura un one-shot. Al terminar el one-shot (reporte producido y caché escrita o intentada) la misma notificación vuelve a
  «Atalaya activo» y el servicio sigue funcionando. Cambiar de texto no crea otra notificación.
  > **Cambio (2026-12-02, #83):** el texto en reposo es «Rastreo activo» en lugar de «Atalaya activo»; durante un
  > one-shot sigue «Obteniendo la ubicación» (FR-TRACKING-024). Donde este documento dice «Atalaya activo»
  > (FR-FGSERVICE-004, FR-FGSERVICE-010, FR-FGSERVICE-011, flujos y criterios), léase «Rastreo activo».
- **FR-FGSERVICE-013**: La notificación es mínima y silenciosa: va en un canal de importancia baja, de modo que no suena,
  no vibra y no aparece como aviso emergente sobre la pantalla, ni al aparecer ni al cambiar de texto. No muestra
  coordenadas, horas ni ningún otro dato aparte de su texto, no se despliega con contenido adicional y no tiene botones
  ni acciones.
- **FR-FGSERVICE-014**: Si la persona del device descarta la notificación, el locator la vuelve a mostrar en cuanto
  Android avisa del descarte, con el texto que corresponda en ese momento (FR-FGSERVICE-012). Mientras el servicio
  funciona, la notificación siempre acaba visible en la barra de notificaciones.
- **FR-FGSERVICE-015**: El locator no muestra ninguna otra notificación que la del servicio de ubicación.
- **FR-FGSERVICE-016**: El servicio no se puede detener desde el locator: no hay orden, acción de intent, botón en la
  notificación ni acción en la pantalla de estado que lo pare. Arrancarlo con cualquier orden, acción o dato adicional
  nunca lo detiene, y un one-shot terminado (con fix o sin él, o con la caché sin poder escribirse) lo deja en reposo,
  no parado. Solo deja de funcionar si Android lo mata (FR-FGSERVICE-017), si el device se apaga o en los casos sin
  permiso (FR-FGSERVICE-018, FR-FGSERVICE-019).
- **FR-FGSERVICE-017**: Si Android mata el proceso del locator mientras el servicio funciona (por falta de memoria, por
  ejemplo), el servicio vuelve a arrancar solo en cuanto Android lo permite, en reposo y con su notificación, sin hacer
  un one-shot y sin cambiar `last.json`. Un one-shot que estaba en curso cuando se mató el proceso no se retoma.

## Arranque del device

- **FR-FGSERVICE-004**: Tras reiniciar el device, el servicio de ubicación vuelve a funcionar, en reposo y con su
  notificación «Atalaya activo», sin abrir el locator ni ejecutar ninguna orden, en cuanto Android termina de arrancar y
  entrega el aviso de arranque completado. Este arranque no hace un one-shot y no cambia `last.json`.

## Línea de comandos

- **FR-FGSERVICE-005**: Desde un shell root del device, `am start-foreground-service -n
  com.jorge.locator/.LocationService` arranca el servicio de ubicación sin que el locator esté abierto ni se haya
  abierto antes, y sin el server.
- **FR-FGSERVICE-006**: Esa misma orden pide además un fix one-shot (FR-ONESHOT-018), funcione ya el servicio o no; su
  resultado queda en la caché del último fix (FR-ONESHOT-008 y FR-ONESHOT-009), que se lee con
  `cat /data/data/com.jorge.locator/files/last.json`. Al terminar el one-shot el servicio sigue funcionando en reposo
  (FR-FGSERVICE-012). Repetir la orden durante un one-shot en curso no inicia otro (FR-ONESHOT-021).

## Sin permisos

- **FR-FGSERVICE-018**: Sin permiso de ubicación, la orden de FR-FGSERVICE-005 hace el one-shot pedido, que no obtiene
  ninguna posición y deja en `last.json` exactamente `{ "error": "no_fix" }` (FR-ONESHOT-009). Mientras dura, la
  notificación «Obteniendo la ubicación» está visible; al terminar, el servicio se detiene y la notificación desaparece.
  No queda servicio funcionando hasta que haya permiso de ubicación y llegue otro arranque (la orden o el arranque del
  device). Al arrancar el device, o al reanudarse tras FR-FGSERVICE-017, sin permiso de ubicación, no aparece ninguna
  notificación, no se hace one-shot y `last.json` no cambia. La pantalla de estado muestra la ubicación precisa como
  «no concedido» (FR-LOCSTATUS-005).
- **FR-FGSERVICE-019**: Sin permiso de notificaciones la notificación no se puede ver, y el servicio no funciona sin
  ella (criterio del owner: el locator nunca funciona de forma oculta). La orden de FR-FGSERVICE-005 deja en `last.json`
  exactamente `{ "error": "no_fix" }` sin pedir ninguna posición a la fuente de ubicación, y el servicio no queda
  funcionando. Al arrancar el device, o al reanudarse tras FR-FGSERVICE-017, sin permiso de notificaciones, no se pide
  ninguna posición, no se hace one-shot y `last.json` no cambia. La pantalla de estado muestra las notificaciones como
  «no concedido» (FR-LOCSTATUS-005).

## Permisos

- **FR-FGSERVICE-007**: El manifiesto final de la app (el de la APK construida, con las dependencias fusionadas)
  declara exactamente estos permisos y ningún otro: `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`,
  `ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `INTERNET`,
  `ACCESS_NETWORK_STATE`, `RECEIVE_BOOT_COMPLETED` y `POST_NOTIFICATIONS`. Se exceptúan solo los permisos propios que
  Android genera para la app (los que empiezan por `com.jorge.locator.`), que no dan acceso a nada del device.
  > **Cambio (2026-12-02, #83):** la lista incluye además `ACTIVITY_RECOGNITION`, que usa el rastreo continuo
  > (FR-TRACKING-019).
  > **Cambio (2026-12-23, #128):** la lista incluye además `SCHEDULE_EXACT_ALARM` y `SYSTEM_ALERT_WINDOW`, que usa el
  > kiosko de reloj (FR-KIOSK-026).
  > **Cambio (2026-12-28, #151):** la lista incluye además `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS`, que usan
  > los avisos del modo antirrobo (FR-ANTIALERT-053).
- **FR-FGSERVICE-008**: En particular, el manifiesto final no declara `CAMERA`, `RECORD_AUDIO`, `SEND_SMS`,
  `RECEIVE_SMS`, `READ_SMS`, `CALL_PHONE`, `READ_PHONE_STATE`, `READ_CALL_LOG` ni ningún otro permiso de cámara,
  micrófono, SMS o llamadas, y ningún servicio declara los tipos de primer plano `camera`, `microphone` ni `phoneCall`.
  > **Cambio (2026-12-28, #151):** salen de la lista prohibida `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS`
  > (FR-ANTIALERT-053). Siguen prohibidos los demás, en particular `RECEIVE_SMS`, `READ_SMS`, `READ_PHONE_STATE`,
  > `READ_CALL_LOG` y el tipo `phoneCall`.
- **FR-FGSERVICE-009**: Un test que corre con `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug
  testDebugUnitTest`, sin device ni emulador, falla si el manifiesto de la app declara un permiso fuera de la lista de
  FR-FGSERVICE-007 o alguno de los de FR-FGSERVICE-008.

## Tests de JVM

- **FR-FGSERVICE-020**: Con fakes y sin device ni emulador, los tests de JVM comprueban: el texto de la notificación en
  reposo, durante un one-shot y tras terminarlo (FR-FGSERVICE-012); que tras un one-shot con permisos el servicio sigue
  funcionando (FR-FGSERVICE-016); que un arranque sin petición de fix (arranque del device o reanudación) no hace
  one-shot ni cambia la caché (FR-FGSERVICE-004, FR-FGSERVICE-017); y los casos sin permiso de ubicación y sin permiso
  de notificaciones (FR-FGSERVICE-018, FR-FGSERVICE-019). Ningún test espera tiempo real.

## Documentación

- **FR-FGSERVICE-010**: `apps/locator/README.md` describe que el servicio de ubicación está siempre activo con una
  notificación visible y silenciosa («Atalaya activo» / «Obteniendo la ubicación») que vuelve si se descarta, que se
  inicia al arrancar el device y se reanuda si Android mata el proceso, que no hay forma de pararlo, cómo arrancarlo y
  pedir un fix desde un shell root, qué pasa sin permiso de ubicación o de notificaciones, y la lista de permisos
  declarados.
- **FR-FGSERVICE-021**: `apps/locator/README.md` documenta los comandos exactos, ejecutados con root, para conceder a la
  app cada permiso que se concede en tiempo de ejecución (ubicación precisa, aproximada y en segundo plano, y
  notificaciones), y para comprobar su estado. Indica que aplicarlos en el device es tarea del despliegue y del agente
  (#3).
  > **Cambio (2026-12-02, #3):** la versión anterior de este requisito pedía también fijarlos por política para que no
  > se pudieran revocar desde Ajustes. En el device de referencia `pm set-permission-flags` no admite `policy-fixed`
  > (solo un device owner puede fijarlo) y el device no admite device owner. En su lugar, el agente comprueba los
  > permisos en cada ciclo de su vigilancia (cada 5 min por defecto) y vuelve a conceder el que se haya revocado
  > (`agent/README.md`).
- **FR-FGSERVICE-011**: La lista de comprobación manual de `apps/locator/README.md` añade, en un device real:
  - aplicar los comandos de FR-FGSERVICE-021 y, con el agente instalado, ver que un permiso revocado en Ajustes de
    Android vuelve a estar concedido en un ciclo de su vigilancia;
  - arrancar el servicio desde un shell root, ver «Obteniendo la ubicación» durante el one-shot, que pasa a «Atalaya
    activo» al terminar y que la notificación sigue ahí, sin sonido, vibración ni aviso emergente;
  - descartar la notificación y verla aparecer de nuevo;
  - ver que ni la notificación ni la pantalla de estado tienen botón o acción para parar el servicio;
  - matar el proceso del locator con root y ver que el servicio y su notificación «Atalaya activo» vuelven solos, sin
    que cambie `last.json`;
  - reiniciar el device y ver la notificación «Atalaya activo» sin abrir el locator, con `last.json` sin cambios;
  - pedir un fix desde un shell root y leer `last.json` con root;
  - en Ajustes de Android, ver que los permisos de la app no incluyen cámara, micrófono, SMS ni llamadas.

## Flujos

- **Arranque del device**: el device arranca; sin intervención, aparece la notificación «Atalaya activo» y el servicio
  funciona en reposo.
- **Orden por línea de comandos**: el agente ejecuta `am start-foreground-service` desde un shell root; la notificación
  dice «Obteniendo la ubicación»; termina el one-shot; `last.json` tiene el resultado; la notificación vuelve a «Atalaya
  activo» y el servicio sigue funcionando.
- **Notificación descartada**: la persona del device la descarta; vuelve a aparecer con el mismo texto.
- **Proceso muerto**: Android mata el proceso; el servicio vuelve solo, en reposo, con su notificación.
- **Sin permiso de ubicación**: la orden da `{ "error": "no_fix" }` en `last.json`, la notificación se ve mientras dura
  el one-shot y desaparece al terminar; la pantalla de estado muestra el permiso como «no concedido».
- **Sin permiso de notificaciones**: la orden da `{ "error": "no_fix" }` en `last.json` sin pedir ubicación y no queda
  servicio funcionando.

No hay pantalla ni estados de carga nuevos: lo único visible para la persona del device es la notificación del
servicio.

## Criterios de aceptación

1. Mientras el servicio funciona hay una notificación del locator visible y silenciosa, que vuelve si se descarta, y no
   hay otra notificación del locator (FR-FGSERVICE-001, FR-FGSERVICE-013 a FR-FGSERVICE-015).
2. La notificación dice «Atalaya activo» en reposo y «Obteniendo la ubicación» durante un one-shot, y el servicio sigue
   funcionando al terminar el one-shot (FR-FGSERVICE-012, FR-FGSERVICE-016).
3. No hay orden, acción ni botón para parar el servicio; si Android mata el proceso, vuelve solo sin one-shot
   (FR-FGSERVICE-016, FR-FGSERVICE-017).
4. Tras reiniciar el device, el servicio funciona de nuevo con su notificación sin abrir el locator y sin one-shot
   (FR-FGSERVICE-004).
5. Desde un shell root se arranca el servicio y se pide un fix, y `last.json` tiene el resultado (FR-FGSERVICE-005,
   FR-FGSERVICE-006).
6. Sin permiso de ubicación o de notificaciones, pedir un fix deja `{ "error": "no_fix" }` y no queda servicio
   funcionando (FR-FGSERVICE-018, FR-FGSERVICE-019).
7. El manifiesto declara exactamente los permisos de FR-FGSERVICE-007 y ninguno de cámara, micrófono, SMS ni llamadas,
   comprobado por un test de JVM (FR-FGSERVICE-008, FR-FGSERVICE-009).
8. Los tests de JVM de FR-FGSERVICE-020 pasan sin device ni emulador.
9. El README documenta el servicio, los comandos de permisos, y su lista de comprobación manual cubre notificación,
   parada imposible, reanudación, arranque y permisos en un device real (FR-FGSERVICE-010, FR-FGSERVICE-011,
   FR-FGSERVICE-021).
