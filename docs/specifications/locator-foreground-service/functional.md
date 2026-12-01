# Locator: servicio en primer plano con notificación, arranque y orden por línea de comandos

Origen: issue #30 (padre #1, sobre #26). Descripción hecha suya por el owner. Contexto: `README-telemetria-ubicacion.md`
§2.1 («Ejecución», «Permisos») y §2.2 («Disparo de ubicación»). Se apoya en el fix one-shot de
`docs/specifications/locator-one-shot/functional.md`.

Estado: parcial. Las preguntas abiertas están en
`docs/changes/2026-12-01-2018-issue-30-1-locator-servicio-en-primer-plano-con/questions.md`. Aquí solo hay los
requisitos que no dependen de ellas. Hasta que se respondan, FR-ONESHOT-019 sigue vigente para la parte que esas
preguntas tratan (texto de la notificación y si el servicio se detiene al terminar el one-shot).

## Propósito

El servicio de ubicación del locator pasa a funcionar de forma continuada como servicio en primer plano de tipo
ubicación, siempre con una notificación visible: el locator nunca funciona de forma oculta (SCOPE.md, «Principio»).
Se inicia solo al arrancar el device y lo puede iniciar el agente. Desde la línea de comandos del device (shell root) se
arranca el servicio y se pide un fix one-shot sin el server. El manifiesto declara solo los permisos necesarios.

## Actores

- **Locator**: corre el servicio de ubicación y muestra su notificación.
- **Agente** (o el operador con un shell root): arranca el servicio, pide un fix one-shot y lee la caché del último fix.
- **Persona del device**: ve la notificación mientras el servicio funciona.
- **Android**: entrega el aviso de arranque completado al locator.

## Alcance

- El servicio de ubicación sigue funcionando tras el one-shot, con su notificación visible.
- Inicio del servicio al arrancar el device.
- Arranque del servicio y petición de un fix one-shot desde un shell root.
- Permisos declarados en el manifiesto.
- Lista de comprobación manual en `apps/locator/README.md`.

## Exclusiones

- Rastreo continuo, envío de reportes al server, cola offline y conexión de comandos: otras issues. Mientras el servicio
  funciona sin one-shot en curso, no pide ubicación.
- El contrato con el agente más allá de arrancar el servicio y leer la caché del último fix: #3. El módulo Magisk y sus
  scripts no cambian.
- Pedir permisos a la persona del device: la pantalla de estado sigue sin pedir ninguno (FR-LOCSTATUS).
- Cambios en el fix one-shot (tiempo límite, alternativa, reporte, caché): siguen como en FR-ONESHOT-001 a
  FR-ONESHOT-012, FR-ONESHOT-020 y FR-ONESHOT-021.

## Servicio y notificación

- **FR-FGSERVICE-001**: Mientras el servicio de ubicación funciona, Android muestra una notificación del locator, en
  español, en la barra de notificaciones. No hay ningún momento en que el servicio funcione sin su notificación.
- **FR-FGSERVICE-002**: El servicio de ubicación es un servicio en primer plano de tipo ubicación: en el device,
  `dumpsys activity services com.jorge.locator` lo muestra como servicio en primer plano con tipo `location` mientras
  funciona.
- **FR-FGSERVICE-003**: Arrancar el servicio cuando ya funciona no crea otra notificación ni un segundo servicio: sigue
  habiendo una sola notificación del locator.

## Arranque del device

- **FR-FGSERVICE-004**: Tras reiniciar el device, el servicio de ubicación vuelve a funcionar, con su notificación,
  sin abrir el locator ni ejecutar ninguna orden, en cuanto Android termina de arrancar y entrega el aviso de arranque
  completado.

## Línea de comandos

- **FR-FGSERVICE-005**: Desde un shell root del device, `am start-foreground-service -n
  com.jorge.locator/.LocationService` arranca el servicio de ubicación sin que el locator esté abierto ni se haya
  abierto antes, y sin el server.
- **FR-FGSERVICE-006**: Desde un shell root del device se puede pedir un fix one-shot sin el server; su resultado queda
  en la caché del último fix (FR-ONESHOT-008 y FR-ONESHOT-009), que se lee con
  `cat /data/data/com.jorge.locator/files/last.json`.

## Permisos

- **FR-FGSERVICE-007**: El manifiesto final de la app (el de la APK construida, con las dependencias fusionadas)
  declara exactamente estos permisos y ningún otro: `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`,
  `ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `INTERNET`,
  `ACCESS_NETWORK_STATE`, `RECEIVE_BOOT_COMPLETED` y `POST_NOTIFICATIONS`. Se exceptúan solo los permisos propios que
  Android genera para la app (los que empiezan por `com.jorge.locator.`), que no dan acceso a nada del device.
- **FR-FGSERVICE-008**: En particular, el manifiesto final no declara `CAMERA`, `RECORD_AUDIO`, `SEND_SMS`,
  `RECEIVE_SMS`, `READ_SMS`, `CALL_PHONE`, `READ_PHONE_STATE`, `READ_CALL_LOG` ni ningún otro permiso de cámara,
  micrófono, SMS o llamadas, y ningún servicio declara los tipos de primer plano `camera`, `microphone` ni `phoneCall`.
- **FR-FGSERVICE-009**: Un test que corre con `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug
  testDebugUnitTest`, sin device ni emulador, falla si el manifiesto de la app declara un permiso fuera de la lista de
  FR-FGSERVICE-007 o alguno de los de FR-FGSERVICE-008.

## Documentación

- **FR-FGSERVICE-010**: `apps/locator/README.md` describe que el servicio de ubicación funciona de forma continuada
  con una notificación visible, que se inicia al arrancar el device, cómo arrancarlo y pedir un fix desde un shell root,
  y la lista de permisos declarados.
- **FR-FGSERVICE-011**: La lista de comprobación manual de `apps/locator/README.md` añade, en un device real:
  - arrancar el servicio desde un shell root y ver la notificación mientras funciona;
  - reiniciar el device y ver la notificación de nuevo sin abrir el locator;
  - pedir un fix desde un shell root y leer `last.json` con root;
  - en Ajustes de Android, ver que los permisos de la app no incluyen cámara, micrófono, SMS ni llamadas.

## Flujos

- **Arranque del device**: el device arranca; sin intervención, aparece la notificación del locator y el servicio
  funciona.
- **Orden por línea de comandos**: el agente arranca el servicio desde un shell root; la notificación está visible; pide
  un fix one-shot; lee `last.json` con el resultado.

No hay pantalla ni estados de carga nuevos: lo único visible para la persona del device es la notificación del
servicio.

## Criterios de aceptación

1. Mientras el servicio funciona hay una notificación del locator visible (FR-FGSERVICE-001).
2. Tras reiniciar el device, el servicio funciona de nuevo con su notificación sin abrir el locator (FR-FGSERVICE-004).
3. Desde un shell root se arranca el servicio y se pide un fix, y `last.json` tiene el resultado (FR-FGSERVICE-005,
   FR-FGSERVICE-006).
4. El manifiesto declara exactamente los permisos de FR-FGSERVICE-007 y ninguno de cámara, micrófono, SMS ni llamadas,
   comprobado por un test de JVM (FR-FGSERVICE-008, FR-FGSERVICE-009).
5. La lista de comprobación manual del README cubre notificación, arranque y permisos en un device real
   (FR-FGSERVICE-011).
