# Locator: rastreo reducido con batería baja

Origen: issue #85 (parte de #79; decisiones Q4 y Q9 de #79: con poca batería el rastreo se reduce, no se pausa). Se
apoya en el rastreo continuo (`docs/specifications/locator-tracking/functional.md`, `FR-TRACKING`, #83 y #100) y en la
precisión híbrida (`docs/specifications/locator-hybrid-accuracy/functional.md`, `FR-HYBRID`, #84). Corrige el texto
en reposo de FR-TRACKING-024, la duración de la falta de movimiento (FR-TRACKING-025) y el intervalo de FR-TRACKING-004
mientras dura el rastreo reducido, y recoge la regla de #84 «en modo reducido nunca se usa GPS» que `FR-HYBRID` dejó
fuera. El rastreo reducido no es un interruptor: lo decide solo la batería (ADR 0006).
Issue #112 retira la precisión híbrida (`FR-HIACC`, `docs/specifications/locator-high-accuracy/functional.md`): el
rastreo normal pide alta precisión en movimiento. Al volver a rastreo normal estando en movimiento, la petición es de
alta precisión (corrige FR-LOWBATT-010 y el punto 2 de FR-LOWBATT-020). El rastreo reducido no cambia: nunca alta
precisión, tampoco para el punto de parada.

Issue #146: con una activación conocida del modo antirrobo, el rastreo de alta frecuencia sustituye al rastreo normal y
al reducido salvo por debajo del 5 % sin cargar; el modo de batería de esta especificación se sigue evaluando y decide
el texto de la notificación y el rastreo al salir (FR-ATTRACK-022 a FR-ATTRACK-024, FR-ATTRACK-015).

## Propósito

Con poca batería, el device sigue dejando en el mapa un recorrido aproximado sin agotarse antes de tiempo. Mientras la
batería está baja y el device no está cargando, el locator pasa a **rastreo reducido**: en movimiento pide ubicación
cada 15 min y nunca con alta precisión, y la notificación del servicio lo dice. Al cargar o al recuperar batería vuelve
al rastreo normal.

## Actores

- **Locator**: lee el nivel de batería y si el device está cargando, decide el modo del rastreo y cambia la petición en
  movimiento y la notificación.
- **Android**: informa del nivel de batería y de la conexión a la corriente.
- **Persona del device**: ve el texto de la notificación del servicio.
- **Persona del panel**: ve los puntos en la traza del día del mapa, sin cambios en el panel.

## Alcance

- Entrada y salida del rastreo reducido según el nivel de batería y la carga, con hueco entre umbrales.
- Petición en movimiento en rastreo reducido: precisión equilibrada, 15 min, sin alta precisión.
- Falta de movimiento en rastreo reducido.
- Texto de la notificación en rastreo reducido.
- Tests de JVM y documentación en `apps/locator/README.md`.

## Exclusiones

- Otros modos de ahorro del sistema (ahorro de batería de Android, modo de ahorro extremo, optimización de batería):
  no cambian el modo del rastreo.
- Pausar o apagar el rastreo con batería baja: el rastreo se reduce, nunca se pausa (ADR 0006).
- Ajustar los umbrales (15 %, 20 %) o el intervalo (15 min) desde un ajuste, una orden o el server.
- Cambios en el server, el panel o el contrato del lote: los puntos siguen siendo fixes normales. Desde #86 el panel
  muestra el rastreo reducido en la línea «Rastreo: …» (`FR-TRKSTATUS`).
- La pantalla de estado no muestra el modo del rastreo.
- Cambios en el fix one-shot, «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root (`FR-ONESHOT`,
  `FR-REFRESH`, FR-TRACKING-016): siguen igual en rastreo reducido, con su fuente de alta precisión.
- Cambios en las lecturas pasivas (FR-TRACKING-011): no gastan batería y se guardan igual en los dos modos.
- Cambios en el estado quieto, el punto de parada y la cola offline, salvo lo que dice esta especificación.
- Permisos nuevos: leer la batería no necesita ninguno (FR-TRACKING-019 no cambia).

## Definiciones

- **Cargando**: el device está conectado a la corriente (cargador, USB o inalámbrica), esté o no la batería llena.
  **Sin cargar**: no está conectado a ninguna.
- **Nivel de batería**: porcentaje de carga que informa Android, de 0 a 100.
- **Rastreo normal**: el rastreo continuo de `FR-TRACKING` con la precisión híbrida de `FR-HYBRID`.
- **Rastreo reducido**: el modo del rastreo continuo con batería baja descrito aquí. El rastreo sigue activo; solo
  cambia la petición en movimiento, la falta de movimiento y la notificación.

## Entrada y salida

- **FR-LOWBATT-001**: Estando en rastreo normal, cuando el nivel de batería es menor que 15 % y el device está sin
  cargar, el rastreo pasa a rastreo reducido.
- **FR-LOWBATT-002**: Estando en rastreo reducido, cuando el device pasa a cargando, o el nivel de batería es 20 % o
  mayor, el rastreo vuelve a rastreo normal.
- **FR-LOWBATT-003**: Entre 15 % y 19 %, sin cargar, el modo no cambia: sigue en rastreo reducido si ya lo estaba y en
  rastreo normal si lo estaba. Ejemplos: 14 % sin cargar → reducido; después 17 % sin cargar → reducido; después 20 %
  → normal; después 17 % sin cargar → normal.
- **FR-LOWBATT-004**: Al arrancar el servicio de ubicación (orden del shell, arranque del device o reanudación tras
  morir el proceso), el rastreo empieza en rastreo normal y aplica en ese momento FR-LOWBATT-001 con el nivel y la
  carga actuales: con menos de 15 % y sin cargar, arranca en rastreo reducido; con 15 % a 19 % sin cargar, arranca en
  rastreo normal.
- **FR-LOWBATT-005**: El locator aplica FR-LOWBATT-001 y FR-LOWBATT-002 cada vez que Android informa de un cambio del
  nivel de batería o de la carga, sin esperar a ninguna lectura de ubicación: la petición y la notificación cambian
  como mucho 1 min después del cambio de la batería, según el reloj.
- **FR-LOWBATT-006**: Si el locator no puede leer el nivel de batería o la carga, el rastreo está en rastreo normal.
- **FR-LOWBATT-007**: Ninguna orden (shell, intent, comando del server), ajuste, botón de la notificación ni acción de
  la pantalla de estado activa, desactiva ni fuerza el rastreo reducido (ADR 0006).

## Rastreo reducido en movimiento

- **FR-LOWBATT-008**: En rastreo reducido y en movimiento, el locator mantiene una única petición de ubicación activa
  con precisión equilibrada (`PRIORITY_BALANCED_POWER_ACCURACY` con Google Play services; `NETWORK_PROVIDER` de
  `LocationManager` sin ellos), con un intervalo de 15 min, sin entregar más de una lectura cada 15 min, con la
  distancia mínima de 50 m y sin esperar una ubicación precisa (`waitForAccurateLocation` desactivado). Sustituye a la
  petición de FR-TRACKING-004; nunca hay dos peticiones activas del rastreo a la vez.
- **FR-LOWBATT-009**: En rastreo reducido, el rastreo nunca usa alta precisión ni el proveedor `gps`: la precisión
  híbrida no se aplica y una lectura con `acc` mayor que 100 m se guarda como punto (FR-TRACKING-005) sin cambiar la
  precisión. Fuera de un fix one-shot, `dumpsys location` en el device no muestra ninguna petición del proveedor `gps`
  ni de alta precisión hecha para `com.jorge.locator` mientras dura el rastreo reducido.
- **FR-LOWBATT-010**: Al pasar a rastreo reducido estando en movimiento, la petición en movimiento (equilibrada o de alta
  precisión) termina y la sustituye la de FR-LOWBATT-008. Al volver a rastreo normal estando en movimiento, la petición
  pasa a la de FR-TRACKING-004 con precisión equilibrada (FR-HYBRID-001), y la precisión híbrida vuelve a aplicarse
  desde ahí.
- **FR-LOWBATT-011**: Cada lectura de la petición de FR-LOWBATT-008 se guarda como punto del rastreo (FR-TRACKING-005,
  FR-TRACKING-012). Con el device desplazándose y la fuente de ubicación dando lecturas, entre dos puntos seguidos de
  esa petición pasan como mucho 15 min: 1 h en movimiento deja al menos 4 puntos del rastreo.
- **FR-LOWBATT-012**: Con red y el server confirmando con `200`, cada punto del rastreo guardado en rastreo reducido
  llega al server como mucho 15 min después de obtener su lectura, según el reloj. Enviarlo en el momento, como en
  FR-TRACKING-014, también cumple. Sin red siguen las reglas de la cola offline (FR-TRACKING-015).

## Quieto y falta de movimiento

- **FR-LOWBATT-013**: Quieto, en rastreo reducido, el locator sigue sin ninguna petición de ubicación activa
  (FR-TRACKING-008). Pasar a rastreo reducido o a rastreo normal estando quieto no abre ninguna petición: el device
  sigue quieto hasta que se cumpla FR-TRACKING-009 o FR-TRACKING-026, y entonces abre la petición del modo en que esté.
- **FR-LOWBATT-014**: El punto de parada (FR-TRACKING-007) se pide con precisión equilibrada también en rastreo
  reducido, con el mismo límite de 30 s.
- **FR-LOWBATT-015**: En rastreo reducido, la falta de movimiento (FR-TRACKING-025) se cuenta con 30 min en lugar de
  10 min (dos intervalos de la petición, como en rastreo normal), para que un device que se desplaza no pase a quieto
  entre dos lecturas de 15 min. Al cambiar de modo estando en movimiento, la cuenta vuelve a empezar. El resto de
  FR-TRACKING-025 no cambia: sin reconocimiento de actividad, la falta de movimiento no se aplica (FR-TRACKING-010).

## Notificación

- **FR-LOWBATT-016**: En reposo y en rastreo reducido, la notificación del servicio dice «Rastreo reducido: batería
  baja», tanto quieto como en movimiento. En reposo y en rastreo normal sigue diciendo «Rastreo activo»
  (FR-TRACKING-024). Mientras dura un fix one-shot dice «Obteniendo la ubicación» en los dos modos y, al terminar,
  vuelve al texto del modo en que esté el rastreo en ese momento.
- **FR-LOWBATT-017**: Al cambiar de modo, la notificación cambia al texto del modo nuevo (FR-LOWBATT-005), sin sonar ni
  vibrar y sin crear otra notificación (FR-FGSERVICE-013 a FR-FGSERVICE-015). Si se descarta, vuelve con el texto del
  modo en que esté (FR-FGSERVICE-014).

## One-shot

- **FR-LOWBATT-018**: En rastreo reducido, «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root hacen el
  mismo fix one-shot que en rastreo normal: inmediato, con la fuente de alta precisión, su tiempo límite, su reporte y
  su caché (`FR-ONESHOT`, FR-TRACKING-016). El one-shot no cambia el modo del rastreo, y al terminar el rastreo sigue en
  el modo y el estado que correspondan.

## Logs

- **FR-LOWBATT-019**: Ningún log del locator contiene coordenadas (FR-TRACKING-018). Un log del cambio de modo puede
  nombrar el modo nuevo, el nivel de batería y si está cargando.

## Tests de JVM

- **FR-LOWBATT-020**: Con fakes de la batería (nivel y carga), del reconocimiento de actividad, de la fuente de
  ubicación y del reloj, sin device ni emulador y sin esperar tiempo real, los tests de JVM comprueban:
  1. 14 % sin cargar y en movimiento → la petición es de precisión equilibrada con intervalo de 15 min, distancia
     mínima de 50 m y sin esperar una ubicación precisa, y la notificación dice «Rastreo reducido: batería baja»
     (FR-LOWBATT-001, FR-LOWBATT-008, FR-LOWBATT-016);
  2. en rastreo reducido, 14 % y pasa a cargando → rastreo normal: petición de FR-TRACKING-004 con precisión
     equilibrada y notificación «Rastreo activo» (FR-LOWBATT-002, FR-LOWBATT-010);
  3. 14 % → 17 % sin cargar → sigue reducido; → 20 % → normal; → 17 % sin cargar → sigue normal (FR-LOWBATT-003);
  4. arranque con 10 % sin cargar → reducido; con 17 % sin cargar → normal; con 10 % cargando → normal; sin poder leer
     la batería → normal (FR-LOWBATT-004, FR-LOWBATT-006);
  5. en rastreo reducido, una lectura con `acc` 150 se guarda como punto y la petición sigue siendo de precisión
     equilibrada; en alta precisión, al pasar a rastreo reducido, la petición pasa a la de FR-LOWBATT-008 y no quedan
     dos peticiones activas (FR-LOWBATT-009, FR-LOWBATT-010);
  6. en rastreo reducido, cada lectura en movimiento entra en la cola como fix y se envía con red como mucho 15 min
     después (FR-LOWBATT-011, FR-LOWBATT-012);
  7. quieto, pasar a rastreo reducido o volver a rastreo normal no abre ninguna petición; al volver a en movimiento se
     abre la petición del modo actual; el punto de parada en rastreo reducido es de precisión equilibrada
     (FR-LOWBATT-013, FR-LOWBATT-014);
  8. en rastreo reducido, con lecturas cada 15 min a 50 m o más, al avanzar el reloj 30 min el device sigue en
     movimiento; con lecturas a menos de 50 m, a los 30 min pasa a quieto y no antes de 30 min (FR-LOWBATT-015);
  9. en rastreo reducido, un one-shot muestra «Obteniendo la ubicación», usa la fuente de alta precisión y, al
     terminar, la notificación vuelve a «Rastreo reducido: batería baja» (FR-LOWBATT-016, FR-LOWBATT-018);
  10. un cambio de batería cambia la petición y la notificación sin que llegue ninguna lectura de ubicación
      (FR-LOWBATT-005);
  11. el manifiesto no declara ningún permiso nuevo (FR-TRACKING-019).
- **FR-LOWBATT-021**: Las coordenadas de los tests y ejemplos son ficticias.

## Documentación

- **FR-LOWBATT-022**: `apps/locator/README.md` describe el rastreo reducido: entrada con menos de 15 % y sin cargar,
  salida al cargar o con 20 % o más, petición en movimiento de precisión equilibrada cada 15 min y nunca alta precisión
  ni GPS, falta de movimiento a los 30 min, ninguna petición estando quieto, el texto «Rastreo reducido: batería baja»
  de la notificación y que «Actualizar ahora» sigue igual. Donde el README diga que la notificación en reposo siempre
  dice «Rastreo activo», añade la excepción del rastreo reducido.
- **FR-LOWBATT-023**: La lista de comprobación manual de `apps/locator/README.md` añade, en el device de referencia y
  desde un shell root:
  - `dumpsys battery set level 10` y `dumpsys battery unplug`: la notificación pasa a «Rastreo reducido: batería baja»;
    `dumpsys battery reset`: vuelve a «Rastreo activo»;
  - `dumpsys battery set level 14`, `unplug`, y después `set level 17`: sigue «Rastreo reducido: batería baja»;
    `set level 20`: «Rastreo activo»;
  - en rastreo reducido y en movimiento, `dumpsys location` muestra una petición del locator de precisión equilibrada
    con intervalo de 15 min y ninguna del proveedor `gps`;
  - en rastreo reducido, pulsar «Actualizar ahora» en el panel: llega un fix nuevo y la notificación vuelve a «Rastreo
    reducido: batería baja».

## Flujos

- **Batería baja en movimiento**: el nivel baja a 14 % sin cargar; la notificación pasa a «Rastreo reducido: batería
  baja» y la petición en movimiento pasa a precisión equilibrada cada 15 min; cada lectura es un punto que llega al
  server.
- **Enchufar**: en rastreo reducido el device pasa a cargando; la notificación vuelve a «Rastreo activo» y la petición
  a la de rastreo normal.
- **Recuperar batería sin cargar**: el nivel sube a 17 %: sigue reducido; llega a 20 %: rastreo normal.
- **Batería baja quieto**: el device está quieto; pasa a rastreo reducido sin abrir ninguna petición y la notificación
  lo dice; al moverse, abre la petición de 15 min.
- **Actualizar ahora en rastreo reducido**: la persona del panel pulsa «Actualizar ahora»; el locator hace el fix
  one-shot de alta precisión y vuelve a la notificación de rastreo reducido.

No hay pantallas, estados de carga ni mensajes de error nuevos. El único cambio visible en el device es el texto de la
notificación del servicio; en el panel, la traza del día tiene menos puntos mientras dura el rastreo reducido.

## Criterios de aceptación

1. 14 %, sin cargar, en movimiento → un punto del rastreo cada 15 min como mucho, sin alta precisión ni GPS, cada uno
   en el server como mucho 15 min después, y la notificación «Rastreo reducido: batería baja» (FR-LOWBATT-001,
   FR-LOWBATT-008, FR-LOWBATT-009, FR-LOWBATT-011, FR-LOWBATT-012, FR-LOWBATT-016).
2. 14 % y se enchufa → rastreo normal y notificación «Rastreo activo» (FR-LOWBATT-002).
3. 17 % tras haber bajado a 14 % → sigue reducido; 20 % → normal (FR-LOWBATT-003).
4. Quieto en rastreo reducido no hay ninguna petición de ubicación activa del locator (FR-LOWBATT-013).
5. «Actualizar ahora» funciona igual en rastreo reducido (FR-LOWBATT-018).
6. No hay forma de activar ni desactivar el rastreo reducido a mano (FR-LOWBATT-007).
7. Los tests de JVM de FR-LOWBATT-020 pasan sin device ni emulador, y el README describe el rastreo reducido y su
   comprobación manual (FR-LOWBATT-022, FR-LOWBATT-023).
