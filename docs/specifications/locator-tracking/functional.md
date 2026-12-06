# Locator: rastreo continuo por movimiento

Origen: issue #83 (parte de #79; decisiones Q1, Q2 y Q3 de #79). Se apoya en el servicio de ubicación
(`docs/specifications/locator-foreground-service/functional.md`), la cola offline
(`docs/specifications/locator-offline-queue/functional.md`) y el permiso que concede el agente
(`docs/specifications/agent-permissions/functional.md`, #82). Corrige FR-FGSERVICE-007 (permisos del manifiesto), el texto en reposo de FR-FGSERVICE-012 (respuesta del owner en la
issue, 2026-12-02) y la exclusión de #30 «mientras el servicio está en reposo no pide ubicación». Decisiones: ADR 0005 y ADR 0006.
Issue #100 (parte de #83) añade el paso a quieto por falta de movimiento (FR-TRACKING-025, FR-TRACKING-026) y prohíbe
que el rastreo espere una ubicación precisa (FR-TRACKING-027): el reconocimiento de actividad solo informa de
transiciones y no avisa si el device ya estaba quieto al arrancar el servicio.
La issue #98 (parte de #83) corrige FR-TRACKING-010 y añade FR-TRACKING-028 a FR-TRACKING-030: el permiso de
reconocimiento de actividad concedido con el rastreo ya activo se usa sin reiniciar el servicio.

Issue #84 (parte de #79) añade la precisión híbrida (`docs/specifications/locator-hybrid-accuracy/functional.md`,
`FR-HYBRID`): en movimiento, tras una lectura con `acc` > 100 m, la petición pasa a alta precisión. Corrige
FR-TRACKING-004, FR-TRACKING-027, el punto 14 de FR-TRACKING-020 y el criterio de aceptación 12.
Issue #85 (parte de #79) añade el rastreo reducido con batería baja (`docs/specifications/locator-low-battery/functional.md`,
`FR-LOWBATT`): mientras dura, la petición en movimiento es de 15 min y nunca de alta precisión (FR-LOWBATT-008,
FR-LOWBATT-009), la falta de movimiento cuenta 30 min (FR-LOWBATT-015) y la notificación en reposo dice «Rastreo
reducido: batería baja» (FR-LOWBATT-016). Corrige FR-TRACKING-004, FR-TRACKING-024 y FR-TRACKING-025 solo en ese modo.
Issue #112 retira la precisión híbrida y añade la alta precisión en movimiento
(`docs/specifications/locator-high-accuracy/functional.md`, `FR-HIACC`): en rastreo normal y con Google Play services,
la petición en movimiento y la del punto de parada son de alta precisión. Corrige FR-TRACKING-004, FR-TRACKING-007,
FR-TRACKING-027, los puntos 1 y 14 de FR-TRACKING-020 y el criterio de aceptación 12; donde este documento dice
«precisión equilibrada» para el rastreo normal con Google Play services, o nombra `FR-HYBRID`, prevalece `FR-HIACC`.

## Propósito

Desde el panel se ve por dónde ha ido el device a lo largo del día sin que nadie pida ubicaciones, gastando la menor
batería posible. El locator hace **rastreo continuo** siempre que el servicio de ubicación funciona: mientras el device
está **en movimiento** pide ubicación con precisión equilibrada y guarda **puntos del rastreo**; cuando está **quieto**
deja un punto y no pide ninguna ubicación hasta que vuelve a moverse. Los puntos van a la cola offline y llegan al
server en como mucho 1 min si hay red.

## Actores

- **Locator**: decide si el device está quieto o en movimiento, pide ubicación, guarda los puntos y los envía.
- **Android**: da el reconocimiento de actividad, las lecturas de la fuente de ubicación y las lecturas pasivas.
- **Server**: recibe los puntos como fixes de un lote (contrato de #13, sin cambios).
- **Persona del panel**: ve los puntos en la traza del día del mapa.
- **Persona del device**: ve la notificación del servicio.

## Alcance

- Rastreo continuo siempre activo mientras funciona el servicio de ubicación, sin forma de apagarlo.
- Estados quieto y en movimiento según el reconocimiento de actividad.
- Petición de ubicación en movimiento; ninguna petición activa estando quieto; punto al quedarse quieto.
- Lecturas pasivas guardadas como puntos.
- Entrada de los puntos en la cola offline y envío en como mucho 1 min.
- Rastreo tras reiniciar el device y tras morir el proceso.
- Permiso `ACTIVITY_RECOGNITION` en el manifiesto.
- Ninguna coordenada en los logs.
- Tests de JVM y documentación en `apps/locator/README.md`.

## Exclusiones

- Cambios en el server, el panel o el contrato del lote: los puntos son fixes normales y la traza del día del mapa ya
  los muestra (`FR-MAP`).
- Estado del rastreo en el panel: lo especifica `FR-TRKSTATUS` (#86), que además hace que el locator produzca una
  muestra al arrancar el servicio y al cambiar el estado del rastreo.
- Usar alta precisión cuando la precisión es mala: lo especifica `FR-HYBRID` (#84).
- Modo reducido con batería baja: lo especifica `FR-LOWBATT` (#85).
- Cambios en el fix one-shot, «Actualizar ahora» y la orden del shell root: siguen como en `FR-ONESHOT`,
  `FR-FGSERVICE` y `FR-REFRESH`.
- Conceder el permiso de reconocimiento de actividad en el device: lo hace el agente (#82, FR-AGENTPERM-001).
- Muestras de batería y red en el rastreo: un punto del rastreo es solo un fix; las muestras siguen saliendo de los
  reportes del one-shot.
- La caché del último fix (`last.json`) sigue siendo el resultado del último one-shot: el rastreo no la cambia.
- Un texto de la notificación distinto según el device esté quieto o en movimiento: el texto en reposo es el mismo en
  los dos estados (FR-TRACKING-024).
- La comprobación manual del agente en `agent/README.md`, que busca «Atalaya activo»: la actualiza el owner fuera de
  este cambio.
- Retirar el permiso de reconocimiento de actividad con el servicio funcionando: Android mata el proceso del locator
  y el servicio vuelve como en FR-FGSERVICE-017 y FR-TRACKING-002. #98 no lo cambia.
- Cambios en el agente: sigue arrancando el servicio solo cuando el locator no funciona (FR-AGENTPERM); el locator
  no depende de esa orden para notar el permiso.
- La geovalla de respaldo de #79 es una técnica que la implementación puede usar para detectar antes la vuelta al
  movimiento; no es un requisito observable de esta especificación.
- Leer la actividad actual al arrancar el servicio (#100) es una técnica que la implementación puede usar para pasar
  a quieto antes; lo observable es el límite de FR-TRACKING-025.

## Definiciones

- **Reconocimiento de actividad**: lo que Android informa sobre la actividad física del device (quieto, a pie, en
  vehículo…), con el permiso `ACTIVITY_RECOGNITION`.
- **Quieto**: el último dato del reconocimiento de actividad es `STILL`, o el locator ha pasado a quieto por falta de
  movimiento (FR-TRACKING-025) y todavía no ha vuelto a en movimiento (FR-TRACKING-009, FR-TRACKING-026).
- **En movimiento**: cualquier otro caso: otra actividad, ningún dato todavía, o reconocimiento de actividad no
  disponible (sin permiso o sin Google Play services).
- **Falta de movimiento**: con el reconocimiento de actividad disponible y en movimiento, pasan 10 min, medidos con el
  reloj, sin guardar ningún punto del rastreo a 50 m o más del punto del rastreo anterior. La cuenta empieza al pasar a
  en movimiento (también al arrancar el servicio) y vuelve a empezar con cada punto guardado a 50 m o más del anterior.
  Un punto sin punto anterior, o a menos de 50 m del anterior, no vuelve a empezar la cuenta.
- **Punto del rastreo**: fix que guarda el rastreo continuo, con `lat`, `lon`, `acc`, `ts` y `prov` de la lectura de la
  que sale; `ts` es la hora de la lectura (FR-LOCSTATUS-012).
- **Lectura pasiva**: lectura de ubicación que Android obtiene para otra app y entrega también al locator, sin que el
  locator la pida.
- **Petición de ubicación activa**: petición del locator a un proveedor de ubicación que no es el pasivo. Escuchar
  lecturas pasivas no es una petición activa.

## Rastreo siempre activo

- **FR-TRACKING-001**: Mientras el servicio de ubicación funciona con permiso de ubicación, el rastreo continuo está
  activo. No hay orden (shell, intent, comando del server), ajuste, botón de la notificación ni acción de la pantalla de
  estado que lo apague o lo pause (ADR 0006). Un fix one-shot no lo interrumpe: durante el one-shot y después, el
  rastreo sigue en el estado que corresponda.
- **FR-TRACKING-002**: Al arrancar el servicio de ubicación (orden del shell, arranque del device o reanudación tras
  morir el proceso, FR-FGSERVICE-004 y FR-FGSERVICE-017) el rastreo empieza en movimiento, sin necesidad de abrir el
  locator ni de ninguna otra orden. Tras reiniciar el device, el rastreo vuelve solo.
- **FR-TRACKING-003**: Sin permiso de ubicación o de notificaciones el servicio no queda funcionando
  (FR-FGSERVICE-018, FR-FGSERVICE-019) y, por tanto, no hay rastreo ni ninguna petición de ubicación del rastreo.

## Notificación

- **FR-TRACKING-024**: Respuesta del owner a la pregunta 1 (opción b). En reposo, la notificación del servicio dice
  «Rastreo activo», que sustituye a «Atalaya activo», tanto quieto como en movimiento. Mientras dura un fix one-shot
  sigue diciendo «Obteniendo la ubicación» y, al terminar, vuelve a «Rastreo activo». Ninguna notificación del locator
  dice ya «Atalaya activo». El resto de FR-FGSERVICE-012 a FR-FGSERVICE-015 no cambia: una sola notificación,
  silenciosa, que vuelve si se descarta con el texto que corresponda.

## En movimiento

- **FR-TRACKING-004**: En movimiento, el locator mantiene una petición de ubicación activa con precisión equilibrada
  (`PRIORITY_BALANCED_POWER_ACCURACY` con Google Play services), con un intervalo de como mucho 5 min y una distancia
  mínima de 50 m. Sin Google Play services, la petición va a la ubicación por red de la plataforma (`LocationManager`
  con `NETWORK_PROVIDER`) con el mismo intervalo y la misma distancia mínima. Solo pasa a alta precisión según la
  precisión híbrida (FR-HYBRID-002 a FR-HYBRID-008).
- **FR-TRACKING-005**: Cada lectura que entrega esa petición se guarda como un punto del rastreo. Mientras el device se
  desplaza, entre dos puntos seguidos no pasan más de 5 min (salvo que la fuente de ubicación no dé lecturas), y dos
  puntos seguidos de esa petición están a 50 m o más uno del otro.
- **FR-TRACKING-006**: Un paseo de 20 min en movimiento, con la fuente de ubicación dando lecturas, deja al menos 4
  puntos del rastreo.
- **FR-TRACKING-027**: Ninguna petición del rastreo (la de FR-TRACKING-004 ni la del punto de parada de
  FR-TRACKING-007) espera a tener una ubicación precisa: con Google Play services, la petición en movimiento se hace
  con `waitForAccurateLocation` desactivado. Fuera de un fix one-shot y de la alta precisión de FR-HYBRID-008,
  `dumpsys location` en el device no muestra ninguna petición del proveedor `gps` ni de alta precisión hecha para
  `com.jorge.locator`.

## Quieto

- **FR-TRACKING-007**: Al pasar de en movimiento a quieto, el locator guarda un punto del rastreo con la posición donde
  se ha detenido: pide una lectura con precisión equilibrada (por red sin Google Play services) y la guarda como punto,
  aunque esté a menos de 50 m del punto anterior. Si en 30 s, medidos con el reloj, no obtiene ninguna lectura, no
  guarda punto de parada. En los dos casos, después termina esa petición.
- **FR-TRACKING-008**: Mientras el device está quieto, el locator no tiene ninguna petición de ubicación activa: en el
  device, `dumpsys location` no muestra peticiones activas de `com.jorge.locator`, durante todo el tiempo que siga
  quieto (por ejemplo, 1 h sobre una mesa). Solo escucha lecturas pasivas.
- **FR-TRACKING-009**: Cuando, estando quieto (por `STILL` o por falta de movimiento), el reconocimiento de actividad
  informa de una actividad que no es `STILL`, o de que el device deja `STILL`, el device pasa a en movimiento y el
  locator vuelve a la petición de FR-TRACKING-004.
- **FR-TRACKING-010**: Sin permiso de reconocimiento de actividad, o sin Google Play services, el device nunca está
  quieto: el rastreo funciona siempre en movimiento (FR-TRACKING-004) y la falta de movimiento no se aplica
  (FR-TRACKING-025). Si el permiso se concede después (lo hace el agente, #82), se aplica FR-TRACKING-028, sin
  esperar al siguiente arranque del servicio (corregido por #98).
- **FR-TRACKING-025**: El paso a quieto no depende de que el reconocimiento de actividad informe de `STILL`. Con el
  reconocimiento de actividad disponible, ante una falta de movimiento el locator pasa a quieto igual que con `STILL`:
  hace el punto de parada de FR-TRACKING-007 y queda sin peticiones activas (FR-TRACKING-008). Así, si el servicio
  arranca con el device ya quieto y el reconocimiento de actividad no informa de nada, como mucho 10 min y 30 s
  después del arranque no queda ninguna petición de ubicación activa del locator, y sigue sin haberla mientras el
  device no se mueva. Pasar a quieto antes (por ejemplo, porque el reconocimiento de actividad ya da `STILL`) también
  cumple.
- **FR-TRACKING-026**: Estando quieto, una lectura pasiva a 50 m o más del último punto del rastreo guardado, además de
  guardarse como punto (FR-TRACKING-011), pasa el device a en movimiento y el locator vuelve a la petición de
  FR-TRACKING-004. Una lectura pasiva a menos de 50 m no cambia el estado.
- **FR-TRACKING-028** (#98): Si el permiso de reconocimiento de actividad se concede mientras el servicio de ubicación
  ya funciona y el rastreo ya está activo, con Google Play services, el locator empieza a usar el reconocimiento de
  actividad sin reiniciar el servicio ni el device, sin abrir el locator y sin que nadie le dé ninguna orden: como
  mucho 5 min después de concederse, medidos con el reloj, o antes si entretanto el servicio recibe una orden
  (arranque desde un shell root o desde el agente, fix one-shot, `REQUEST_LOCATION` o «Actualizar ahora»). Desde ese
  momento el rastreo se comporta como en FR-TRACKING-007 a FR-TRACKING-009: el siguiente `STILL` deja el punto de
  parada y cierra la petición de ubicación activa, y el device ya no queda en movimiento para siempre.
- **FR-TRACKING-029** (#98): Conceder el permiso con el rastreo ya activo no reinicia el rastreo ni lo interrumpe: no
  aparece otra notificación, no se pierde ni se duplica ningún punto ya guardado y no queda abierta más de una
  petición de ubicación activa del rastreo a la vez.

## Lecturas pasivas

- **FR-TRACKING-011**: En los dos estados, el locator escucha las lecturas pasivas y guarda como punto del rastreo cada
  una que esté a 50 m o más del último punto del rastreo guardado (o la primera, si no hay ninguno). Una lectura pasiva
  a menos de 50 m no se guarda.
- **FR-TRACKING-012**: Una lectura (activa o pasiva) cuyo proveedor no es `gps`, `fused` ni `network`, o sin `lat`,
  `lon` o `acc` válidos para el lote (`FR-TELEMETRY-BATCH`), no se guarda como punto.

## Envío

- **FR-TRACKING-013**: Cada punto del rastreo entra en la cola offline como un fix, con su propio ID de cliente y sin
  muestra (amplía FR-OFFQUEUE-001). Desde ahí sigue las reglas de la cola: persistencia, descarte por 24 horas y por
  5000 elementos, borrado solo tras la confirmación del lote y reenvío con el mismo ID de cliente
  (FR-OFFQUEUE-002 a FR-OFFQUEUE-019).
- **FR-TRACKING-014**: Al entrar un punto del rastreo en la cola con red, el locator intenta enviar la cola en ese
  momento (amplía FR-OFFQUEUE-026). Con red y el server confirmando con `200`, cada punto llega al server como mucho
  1 min después de obtener su lectura, según el reloj, y aparece en la traza del día del mapa al recargarlo.
- **FR-TRACKING-015**: Sin red, los puntos del rastreo se acumulan en la cola y se envían al volver la red
  (FR-OFFQUEUE-007), sin duplicados en el server (FR-OFFQUEUE-014).

## One-shot y caché

- **FR-TRACKING-016**: «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root siguen haciendo un fix one-shot
  con la fuente de alta precisión, inmediato, con su tiempo límite, su reporte y su caché, también mientras el device
  está quieto (`FR-ONESHOT`). El fix del one-shot entra en la cola como hasta ahora y no se guarda además como punto
  del rastreo.
- **FR-TRACKING-017**: Los puntos del rastreo no cambian `last.json`.

## Privacidad de los logs

- **FR-TRACKING-018**: Ningún log del locator (logcat, ficheros) contiene coordenadas (`lat`, `lon`) de un punto del
  rastreo, de una lectura ni de un fix one-shot.

## Permisos

- **FR-TRACKING-019**: El manifiesto final de la app declara `ACTIVITY_RECOGNITION` además de los permisos de
  FR-FGSERVICE-007, y ningún otro nuevo. El test de FR-FGSERVICE-009 acepta ese permiso y sigue fallando con cualquier
  otro fuera de la lista.

## Tests de JVM

- **FR-TRACKING-020**: Con fakes del reconocimiento de actividad, de la fuente de ubicación (lecturas activas y
  pasivas) y del reloj, y el servidor HTTP de prueba local, sin device ni emulador y sin esperar tiempo real, los
  tests de JVM comprueban:
  1. al arrancar, el rastreo está en movimiento y pide ubicación con precisión equilibrada, intervalo de como mucho
     5 min y distancia mínima de 50 m (FR-TRACKING-002, FR-TRACKING-004);
  2. cada lectura en movimiento entra en la cola como fix sin muestra y se envía en el momento con red
     (FR-TRACKING-005, FR-TRACKING-013, FR-TRACKING-014);
  3. al pasar a quieto queda un punto de parada y no queda ninguna petición activa; sin lectura en 30 s del reloj, no
     queda punto y tampoco petición (FR-TRACKING-007, FR-TRACKING-008);
  4. al volver una actividad que no es `STILL`, vuelve la petición (FR-TRACKING-009);
  5. sin reconocimiento de actividad, nunca se pasa a quieto (FR-TRACKING-010);
  6. una lectura pasiva a 50 m o más se guarda y una a menos no, en los dos estados (FR-TRACKING-011);
  7. sin red, los puntos esperan en la cola y se envían al volver la red (FR-TRACKING-015);
  8. un one-shot no se guarda como punto del rastreo y el rastreo sigue tras él; los puntos no cambian `last.json`
     (FR-TRACKING-001, FR-TRACKING-016, FR-TRACKING-017);
  9. el manifiesto declara `ACTIVITY_RECOGNITION` y nada fuera de la lista (FR-TRACKING-019);
  10. la notificación dice «Rastreo activo» en reposo (al arrancar, quieto y en movimiento), «Obteniendo la ubicación»
      durante un one-shot y de nuevo «Rastreo activo» al terminarlo (FR-TRACKING-024);
  11. arrancado con el reconocimiento de actividad disponible y sin que informe de nada, con lecturas a menos de 50 m
      unas de otras, al avanzar el reloj 10 min queda un punto de parada y, como mucho 30 s del reloj después, ninguna
      petición activa; antes de 10 min, un punto a 50 m o más del anterior vuelve a empezar la cuenta (FR-TRACKING-025);
  12. tras pasar a quieto por falta de movimiento, una actividad que no es `STILL` vuelve a abrir la petición en
      movimiento, y lo mismo una lectura pasiva a 50 m o más del último punto; una a menos de 50 m no
      (FR-TRACKING-009, FR-TRACKING-026);
  13. sin reconocimiento de actividad, 10 min sin movimiento no cierran la petición en movimiento (FR-TRACKING-010);
  14. la petición en movimiento con Google Play services se construye sin esperar una ubicación precisa
      (`waitForAccurateLocation` desactivado) y ninguna petición del rastreo es de alta precisión fuera de la precisión
      híbrida (FR-TRACKING-027, `FR-HYBRID`).
  15. con el rastreo arrancado sin el permiso de reconocimiento de actividad y el permiso concedido después, sin
      ninguna orden, tras avanzar el reloj como mucho 5 min el siguiente `STILL` deja el punto de parada y no queda
      ninguna petición activa; y lo mismo, sin avanzar el reloj, si tras la concesión llega una orden al servicio;
      en los dos casos sigue habiendo una sola petición activa mientras está en movimiento (FR-TRACKING-028,
      FR-TRACKING-029).
- **FR-TRACKING-021**: Las coordenadas de los tests y ejemplos son ficticias.

## Documentación

- **FR-TRACKING-022**: `apps/locator/README.md` describe el rastreo continuo: siempre activo y sin forma de apagarlo,
  estados quieto y en movimiento según el reconocimiento de actividad, la petición en movimiento (precisión
  equilibrada, 5 min, 50 m; por red sin Google Play services; sin esperar una ubicación precisa), el punto de parada,
  el paso a quieto por falta de movimiento a los 10 min y la vuelta a en movimiento por una lectura pasiva a 50 m o
  más, la ausencia de peticiones activas estando quieto, las lecturas pasivas, el envío por la cola offline y el permiso `ACTIVITY_RECOGNITION` que concede
  el agente. Donde el README nombra el texto de la notificación en reposo, dice «Rastreo activo» (FR-TRACKING-024).
- **FR-TRACKING-023**: La lista de comprobación manual de `apps/locator/README.md` añade, en el device de referencia:
  - caminar 20 min con red y el mapa del día abierto en el panel: al recargar aparecen al menos 4 puntos nuevos, cada
    uno como mucho 1 min después de tomarse;
  - dejar el device sobre la mesa 1 h: queda un punto al detenerse y `dumpsys location` no muestra peticiones activas
    del locator durante la hora;
  - caminar sin red y recuperarla: los puntos aparecen en el mapa, sin duplicados;
  - reiniciar el device sin abrir el locator y caminar: aparecen puntos nuevos;
  - revisar `logcat` del locator durante el paseo: no aparece ninguna coordenada;
  - ver la notificación «Rastreo activo» con el device quieto y en movimiento, «Obteniendo la ubicación» durante un fix
    pedido desde un shell root y de nuevo «Rastreo activo» al terminar. Los puntos de la lista de FR-FGSERVICE-011 que
    nombran «Atalaya activo» pasan a decir «Rastreo activo»;
  - con el device ya sobre la mesa, reiniciar el servicio (o el device) y no tocarlo: como mucho 11 min después,
    `dumpsys location` no muestra peticiones activas del locator, y en ningún momento muestra una petición del
    proveedor `gps` del locator fuera de un fix one-shot y de la precisión híbrida en movimiento (FR-TRACKING-025,
    FR-TRACKING-027, FR-HYBRID-008).
- **FR-TRACKING-030** (#98): `apps/locator/README.md` dice que, si el permiso de reconocimiento de actividad llega con
  el servicio ya funcionando, se usa como mucho 5 min después sin reiniciar nada (FR-TRACKING-028), y su lista de comprobación manual añade, en el device de referencia: con el
  servicio arrancado desde un shell root sin el permiso de reconocimiento de actividad, concederlo desde el shell root
  sin tocar el locator, dejar el device sobre la mesa y, pasados 10 min, `dumpsys location` no muestra peticiones
  activas del locator y en el mapa hay un punto de parada.

## Flujos

- **Paseo con red**: el device está en movimiento; el locator pide ubicación con precisión equilibrada; cada lectura es
  un punto que entra en la cola y se envía en el momento; la persona del panel recarga el mapa del día y ve los puntos.
- **Parada**: el reconocimiento de actividad dice `STILL`; el locator guarda un punto de parada y deja de pedir
  ubicación; solo escucha lecturas pasivas.
- **Reanudación**: el reconocimiento de actividad informa de otra actividad, o llega una lectura pasiva a 50 m o más
  del último punto; vuelve la petición en movimiento.
- **Arranque ya quieto**: el servicio arranca con el device sobre la mesa y el reconocimiento de actividad no informa
  de nada; a los 10 min sin un punto a 50 m o más del anterior, el locator guarda el punto de parada y deja de pedir
  ubicación.
- **Paseo sin red**: los puntos se acumulan en la cola; al volver la red se envían, lo más antiguo primero, sin
  duplicados.
- **Otra app pide ubicación**: llega una lectura pasiva a 50 m o más del último punto; se guarda como punto.
- **Reinicio del device**: el servicio arranca solo y el rastreo empieza en movimiento.
- **Permiso concedido tarde** (#98): el servicio arranca antes de que el agente conceda el reconocimiento de actividad
  y el rastreo va en movimiento; el agente concede el permiso; como mucho 5 min después el locator empieza a usar el
  reconocimiento de actividad y, al llegar `STILL`, guarda el punto de parada y deja de pedir ubicación.

No hay pantallas, estados de carga ni mensajes de error nuevos. La persona del device ve «Rastreo activo» en la
notificación del servicio. La persona del panel ve los puntos en la traza del día
del mapa que ya existe; en el device, la pantalla de estado cuenta los puntos pendientes en «Elementos en cola».

## Criterios de aceptación

1. Un paseo de 20 min deja al menos 4 puntos en el mapa del día, cada uno visible como mucho 1 min después de tomarse
   (FR-TRACKING-004 a FR-TRACKING-006, FR-TRACKING-014).
2. Con el device 1 h sobre la mesa, queda un punto al detenerse y no hay ninguna petición de ubicación activa del
   locator durante la hora (`dumpsys location`) (FR-TRACKING-007, FR-TRACKING-008).
3. Sin red durante el paseo, los puntos aparecen al recuperar la red, sin duplicados (FR-TRACKING-015).
4. No hay orden, ajuste ni botón que apague el rastreo, y vuelve solo tras reiniciar el device (FR-TRACKING-001,
   FR-TRACKING-002).
5. Las lecturas pasivas a 50 m o más del último punto se guardan (FR-TRACKING-011).
6. «Actualizar ahora» sigue dando un fix one-shot de alta precisión inmediato, y el rastreo no cambia `last.json`
   (FR-TRACKING-016, FR-TRACKING-017).
7. Ningún log contiene coordenadas (FR-TRACKING-018).
8. El manifiesto declara `ACTIVITY_RECOGNITION` y ningún otro permiso nuevo (FR-TRACKING-019).
9. Los tests de JVM de FR-TRACKING-020 pasan sin device ni emulador, y el README describe el rastreo y su
   comprobación manual (FR-TRACKING-022, FR-TRACKING-023).
10. La notificación dice «Rastreo activo» en reposo y «Obteniendo la ubicación» durante un one-shot; ya no dice
    «Atalaya activo» (FR-TRACKING-024).
11. Si el servicio arranca con el device ya quieto, como mucho 10 min y 30 s después no queda ninguna petición activa
    del locator aunque el reconocimiento de actividad no informe de nada; al moverse, vuelve la petición en movimiento
    (FR-TRACKING-009, FR-TRACKING-025, FR-TRACKING-026).
12. Ninguna petición del rastreo espera una ubicación precisa, y el rastreo solo pide alta precisión en movimiento
    según la precisión híbrida, nunca estando quieto (FR-TRACKING-027, `FR-HYBRID`).
13. Con el permiso de reconocimiento de actividad concedido después de arrancar el servicio, sin reiniciar nada ni dar
    ninguna orden, el device sobre la mesa deja un punto de parada y no tiene peticiones activas del locator como
    mucho 5 min después de la concesión más lo que tarde el reconocimiento en informar de `STILL` (FR-TRACKING-028,
    FR-TRACKING-029, FR-TRACKING-030).
