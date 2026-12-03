# UC-TRACKING-007: Verificar el rastreo con tests de JVM y la lista de comprobación

Especificación: `docs/specifications/locator-tracking/functional.md`.

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device
de referencia.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra el rastreo continuo: siempre activo y sin forma de
   apagarlo, estados quieto y en movimiento, la petición en movimiento (precisión equilibrada, 5 min, 50 m; por red
   sin Google Play services; sin esperar una ubicación precisa), el punto de parada, el paso a quieto por falta de
   movimiento a los 10 min y la vuelta a en movimiento por una lectura pasiva a 50 m o más, ninguna petición activa
   estando quieto, las lecturas pasivas, el envío por la cola offline, el permiso `ACTIVITY_RECOGNITION` que concede
   el agente y la notificación «Rastreo activo» (FR-TRACKING-022). También dice que, si el permiso de reconocimiento
   de actividad llega con el servicio ya funcionando, se usa como mucho 5 min después sin reiniciar nada
   (FR-TRACKING-030).
2. Ejecuta `assembleDebug lintDebug testDebugUnitTest`. Los tests de JVM pasan con fakes del reconocimiento de
   actividad, de la fuente de ubicación y del reloj, y el servidor HTTP de prueba local, sin esperar tiempo real, y
   cubren los 15 puntos de FR-TRACKING-020, entre ellos: arrancado sin que el reconocimiento de actividad informe de
   nada, a los 10 min del reloj queda un punto de parada y ninguna petición activa (FR-TRACKING-025); tras eso, una
   actividad que no es `STILL` o una lectura pasiva a 50 m o más vuelven a abrir la petición en movimiento
   (FR-TRACKING-009, FR-TRACKING-026); sin reconocimiento de actividad la petición sigue abierta (FR-TRACKING-010); y
   la petición en movimiento se construye sin `waitForAccurateLocation` (FR-TRACKING-027). El punto 15 arranca el
   rastreo sin el permiso de reconocimiento de actividad, lo concede después y comprueba que, tras avanzar el reloj
   como mucho 5 min o tras una orden al servicio, el siguiente `STILL` deja el punto de parada y no queda ninguna
   petición activa, con una sola petición activa mientras está en movimiento (FR-TRACKING-028, FR-TRACKING-029).
3. El test del manifiesto acepta `ACTIVITY_RECOGNITION` y falla con cualquier otro permiso fuera de la lista
   (FR-TRACKING-019).
4. Las coordenadas de tests y ejemplos son ficticias (FR-TRACKING-021).
5. En el device de referencia sigue la lista de comprobación manual (FR-TRACKING-023):
   1. camina 20 min con red y el mapa del día abierto: al recargar aparecen al menos 4 puntos nuevos, cada uno como
      mucho 1 min después de tomarse;
   2. deja el device 1 h sobre la mesa: queda un punto al detenerse y `dumpsys location` no muestra peticiones activas
      del locator durante la hora;
   3. camina sin red y la recupera: los puntos aparecen sin duplicados;
   4. reinicia el device sin abrir el locator y camina: aparecen puntos nuevos;
   5. revisa `logcat` del locator durante el paseo: no aparece ninguna coordenada (FR-TRACKING-018);
   6. ve «Rastreo activo» quieto y en movimiento, «Obteniendo la ubicación» durante un fix pedido desde un shell root
      y de nuevo «Rastreo activo» al terminar;
   7. con el device ya sobre la mesa, reinicia el servicio (o el device) y no lo toca: como mucho 11 min después,
      `dumpsys location` no muestra peticiones activas del locator, y en ningún momento muestra una petición del
      proveedor `gps` del locator fuera de un fix one-shot y de la precisión híbrida en movimiento (FR-TRACKING-025,
      FR-TRACKING-027, UC-HYBRID-004);
   8. con el servicio arrancado desde un shell root sin el permiso de reconocimiento de actividad, lo concede desde
      el shell root sin tocar el locator y deja el device sobre la mesa: pasados 10 min, `dumpsys location` no muestra
      peticiones activas del locator y en el mapa hay un punto de parada (FR-TRACKING-030, UC-TRACKING-009).

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. Un test falla**: Gradle termina con error y nombra el test; el desarrollador no despliega.
- **E2. Un test espera tiempo real** (p. ej. los 30 s del punto de parada, los 5 min del intervalo o los 10 min de la
  falta de movimiento): incumple
  FR-TRACKING-020 y no se acepta.
- **E3. El manifiesto declara otro permiso nuevo**: el test del manifiesto falla (FR-TRACKING-019).
- **E4. Un punto de la lista manual no se cumple** (p. ej. `dumpsys location` muestra una petición del locator con el
  device quieto, o aparece una coordenada en `logcat`): el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests de JVM del rastreo pasan sin device, emulador ni tiempo real.
- Tests, ejemplos y README no contienen coordenadas reales.

## Requisitos cubiertos

FR-TRACKING-018, FR-TRACKING-019, FR-TRACKING-020, FR-TRACKING-021, FR-TRACKING-022, FR-TRACKING-023,
FR-TRACKING-025, FR-TRACKING-027, FR-TRACKING-030.
