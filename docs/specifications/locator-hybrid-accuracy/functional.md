# Locator: precisión híbrida del rastreo

> **Retirada por #112.** La alta precisión en movimiento (`docs/specifications/locator-high-accuracy/functional.md`,
> `FR-HIACC`) sustituye toda esta especificación: en rastreo normal la petición en movimiento y el punto de parada son
> siempre de alta precisión, sin cambios según el `acc`. Los requisitos `FR-HYBRID` ya no se aplican; se conservan
> como historia.

Origen: issue #84 (parte de #79; decisión «precisión híbrida» de #79). Se apoya en el rastreo continuo
(`docs/specifications/locator-tracking/functional.md`, #83 y #100). Corrige FR-TRACKING-004 («nunca de alta
precisión»), FR-TRACKING-027 y el criterio de aceptación 12 de `FR-TRACKING`: en movimiento, el rastreo puede pedir
ubicación con alta precisión cuando la precisión es mala.

## Propósito

En carretera o en el campo, sin Wi-Fi cerca, la ubicación por red solo tiene celdas y su error puede ser de cientos de
metros. Para que la traza del día siga siendo fiable sin gastar batería de más, el locator usa **precisión híbrida**:
en movimiento pide ubicación con precisión equilibrada y, solo cuando un punto llega con mala precisión, pasa a pedirla
con alta precisión hasta que la precisión vuelve a ser buena o el device se queda quieto.

## Actores

- **Locator**: decide la precisión de la petición en movimiento según el `acc` de las lecturas.
- **Android**: entrega las lecturas de la fuente de ubicación con su `acc`.
- **Persona del panel**: ve los puntos en la traza del día del mapa, sin cambios en el panel.

## Alcance

- Precisión de la petición de ubicación activa del rastreo en movimiento: equilibrada o alta.
- Paso a alta precisión, vuelta a precisión equilibrada y apagado al pasar a quieto.
- Tests de JVM y documentación en `apps/locator/README.md`.

## Exclusiones

- Ajustar los umbrales tras medir el consumo (100 m, 50 m y 3 lecturas son los de partida).
- Modo reducido con batería baja: lo especifica `FR-LOWBATT` (#85). En rastreo reducido la precisión híbrida no se
  aplica y el rastreo nunca usa alta precisión ni GPS (FR-LOWBATT-009, FR-LOWBATT-010).
- Cambios en el server, el panel o el contrato del lote: los puntos siguen siendo fixes normales.
- Cambios en el fix one-shot, «Actualizar ahora» y la orden del shell root (`FR-ONESHOT`, `FR-TRACKING-016`).
- Cambios en el estado quieto o en movimiento, la falta de movimiento, el punto de parada, las lecturas pasivas, la
  cola offline o la notificación (`FR-TRACKING`).
- Las lecturas pasivas no cambian la precisión: se guardan o no como hasta ahora (FR-TRACKING-011), pero su `acc` no
  cuenta para subir ni para bajar.

## Definiciones

- **Precisión equilibrada**: la petición en movimiento de FR-TRACKING-004 (`PRIORITY_BALANCED_POWER_ACCURACY` con
  Google Play services; `NETWORK_PROVIDER` de `LocationManager` sin ellos).
- **Alta precisión**: petición con `PRIORITY_HIGH_ACCURACY` con Google Play services; `GPS_PROVIDER` de
  `LocationManager` sin ellos.
- **Lectura de la petición en movimiento**: lectura que entrega la petición activa del rastreo en movimiento (en
  precisión equilibrada o en alta precisión). No lo son las lecturas pasivas, la del punto de parada ni la de un fix
  one-shot.
- **Lectura con mala precisión**: `acc` mayor que 100 m. **Lectura con buena precisión**: `acc` menor o igual que
  50 m. Una lectura con `acc` mayor que 50 m y menor o igual que 100 m no es ni buena ni mala.

## Requisitos

- **FR-HYBRID-001**: Al arrancar el servicio y cada vez que el device pasa a en movimiento (FR-TRACKING-002,
  FR-TRACKING-009, FR-TRACKING-026), la petición en movimiento es de precisión equilibrada.
- **FR-HYBRID-002**: En movimiento con precisión equilibrada, una lectura de la petición en movimiento con mala
  precisión (`acc` > 100 m) hace que el locator sustituya la petición por una de alta precisión. Una lectura con
  `acc` igual a 100 m o menor no cambia la precisión.
- **FR-HYBRID-003**: En alta precisión, tras 3 lecturas seguidas de la petición en movimiento con buena precisión
  (`acc` ≤ 50 m), el locator vuelve a una petición de precisión equilibrada. Una lectura con `acc` mayor que 50 m
  vuelve a empezar la cuenta; la cuenta empieza en cero al pasar a alta precisión.
- **FR-HYBRID-004**: La petición de alta precisión usa el mismo intervalo (como mucho 5 min) y la misma distancia
  mínima (50 m) que la de precisión equilibrada, y no espera una ubicación precisa (`waitForAccurateLocation`
  desactivado con Google Play services).
- **FR-HYBRID-005**: Cada lectura de la petición en movimiento, sea cual sea su precisión y su `acc`, se guarda como
  punto del rastreo según FR-TRACKING-005 y FR-TRACKING-012: la que dispara el paso a alta precisión también.
- **FR-HYBRID-006**: El paso a alta precisión solo ocurre en movimiento. Al pasar a quieto (por `STILL` o por falta de
  movimiento), el locator termina la petición de alta precisión; el punto de parada se pide con precisión equilibrada
  (FR-TRACKING-007) y después no queda ninguna petición activa (FR-TRACKING-008). Estando quieto nunca hay una petición
  de alta precisión del rastreo.
- **FR-HYBRID-007**: Nunca hay dos peticiones activas del rastreo a la vez: al cambiar de precisión, la anterior
  termina.
- **FR-HYBRID-008**: Fuera de un fix one-shot, el locator solo tiene una petición de alta precisión (o del proveedor
  `gps`) mientras está en movimiento y después de una lectura de la petición en movimiento con mala precisión, y como
  mucho hasta la tercera lectura seguida con buena precisión o hasta pasar a quieto.
- **FR-HYBRID-009**: Ningún log del locator contiene las coordenadas de las lecturas (FR-TRACKING-018). Un log del
  cambio de precisión puede nombrar la precisión nueva y el `acc`.

## Tests de JVM

- **FR-HYBRID-010**: Con fakes del reconocimiento de actividad, de la fuente de ubicación y del reloj, sin device ni
  emulador, los tests de JVM comprueban:
  1. al arrancar, la petición en movimiento es de precisión equilibrada (FR-HYBRID-001);
  2. lecturas con `acc` 40 y 150 → la petición siguiente es de alta precisión; con `acc` 100 no cambia
     (FR-HYBRID-002);
  3. en alta precisión, lecturas con `acc` 10, 12 y 9 → la petición siguiente es de precisión equilibrada; con `acc`
     10, 80, 12, 9 sigue en alta precisión hasta una tercera lectura seguida ≤ 50 m (FR-HYBRID-003);
  4. la petición de alta precisión tiene intervalo de como mucho 5 min, distancia mínima de 50 m y no espera una
     ubicación precisa (FR-HYBRID-004);
  5. la lectura con mala precisión se guarda como punto del rastreo (FR-HYBRID-005);
  6. en alta precisión, al pasar a quieto (por `STILL` y por falta de movimiento) el punto de parada se pide con
     precisión equilibrada y después no queda ninguna petición activa; al volver a en movimiento, la petición es de
     precisión equilibrada (FR-HYBRID-001, FR-HYBRID-006);
  7. una lectura pasiva con `acc` mayor que 100 m no pasa a alta precisión, y lecturas pasivas con buena precisión no
     bajan de alta precisión (Exclusiones);
  8. al cambiar de precisión no quedan dos peticiones activas del rastreo (FR-HYBRID-007).
- **FR-HYBRID-011**: Las coordenadas de los tests y ejemplos son ficticias.

## Documentación

- **FR-HYBRID-012**: `apps/locator/README.md` describe la precisión híbrida: precisión equilibrada por defecto, paso a
  alta precisión en movimiento tras una lectura con `acc` > 100 m, vuelta a precisión equilibrada tras 3 lecturas
  seguidas con `acc` ≤ 50 m o al pasar a quieto, y que estando quieto nunca queda una petición de alta precisión. Donde
  el README diga que el rastreo nunca usa alta precisión o GPS, pasa a decir esto.
- **FR-HYBRID-013**: La lista de comprobación manual de `apps/locator/README.md` añade, en el device de referencia:
  - ir en coche por una zona sin Wi-Fi: cuando llega un punto con `acc` > 100 m, `dumpsys location` muestra una
    petición de alta precisión del locator, y la traza del día no salta cientos de metros después;
  - detenerse estando en alta precisión: tras el punto de parada, `dumpsys location` no muestra peticiones activas del
    locator.

## Flujos

- **Ciudad con Wi-Fi**: las lecturas llegan con buena precisión; la petición sigue en precisión equilibrada.
- **Carretera sin Wi-Fi**: llega una lectura con `acc` 150; se guarda como punto y la petición siguiente es de alta
  precisión; los puntos siguientes llegan con pocos metros de error.
- **Vuelta a zona con Wi-Fi**: en alta precisión llegan 3 lecturas seguidas con `acc` ≤ 50 m; la petición vuelve a
  precisión equilibrada.
- **Parada**: en alta precisión, el device se queda quieto; el locator guarda el punto de parada con precisión
  equilibrada y no queda ninguna petición activa.

No hay pantallas, estados de carga ni mensajes de error nuevos. La notificación sigue diciendo «Rastreo activo» en las
dos precisiones.

## Criterios de aceptación

1. Lecturas con `acc` 40, 150 → la siguiente se pide con alta precisión (FR-HYBRID-002).
2. En alta precisión, lecturas con `acc` 10, 12, 9 → la siguiente se pide con precisión equilibrada (FR-HYBRID-003).
3. En alta precisión, el device se detiene → tras el punto de parada no queda ninguna petición activa
   (FR-HYBRID-006).
4. Estando quieto nunca hay una petición de alta precisión del rastreo, y al volver a moverse se empieza con precisión
   equilibrada (FR-HYBRID-001, FR-HYBRID-006).
5. Los tests de JVM de FR-HYBRID-010 pasan sin device ni emulador, y el README describe la precisión híbrida y su
   comprobación manual (FR-HYBRID-012, FR-HYBRID-013).
