# Locator: alta precisión en movimiento

Origen: issue #112 (sigue a #79 y #89). Sustituye la precisión híbrida de #84
(`docs/specifications/locator-hybrid-accuracy/functional.md`, `FR-HYBRID`), que queda retirada. Corrige
FR-TRACKING-004, FR-TRACKING-007, FR-TRACKING-027, los puntos 1 y 14 de FR-TRACKING-020, el criterio de aceptación 12
de `FR-TRACKING`, FR-LOWBATT-010 y el punto 2 de FR-LOWBATT-020. El rastreo reducido (`FR-LOWBATT`) no cambia: en él
nunca se usa alta precisión.

## Propósito

La traza del día en el panel es precisa: en movimiento, cada punto del rastreo refleja dónde estaba el device con un
error de metros, no de decenas o cientos. La medición de #89 (9 mAh en 22,5 h, GPS encendido 8 min) deja margen para
que, en rastreo normal, el locator pida siempre **alta precisión en movimiento** y, al detenerse, tome el punto de
parada también con alta precisión. Quieto sigue sin ninguna petición activa.

## Actores

- **Locator**: pide ubicación con alta precisión en movimiento y para el punto de parada, en rastreo normal.
- **Android**: entrega las lecturas de la fuente de ubicación (el proveedor fusionado combina GPS, Wi-Fi, celdas y
  sensores).
- **Persona del panel**: ve los puntos en la traza del día del mapa, sin cambios en el panel.

## Alcance

- Precisión de la petición en movimiento y de la petición del punto de parada en rastreo normal.
- Retirada de la precisión híbrida: ningún cambio de precisión según el `acc` de las lecturas.
- Tests de JVM y documentación en `apps/locator/README.md`.

## Exclusiones

- Cambios en el server, el panel o el contrato del lote: los puntos siguen siendo fixes normales.
- Cambios en el rastreo reducido y en sus umbrales (15 %, 20 %, 15 min, 30 min): `FR-LOWBATT` sigue igual.
- Cambios en los intervalos: en movimiento, como mucho 5 min y distancia mínima de 50 m; cada punto en el server como
  mucho 1 min después con red (FR-TRACKING-004, FR-TRACKING-005, FR-TRACKING-014).
- Cambios en el estado quieto o en movimiento, la falta de movimiento, las lecturas pasivas, la cola offline, la
  notificación o el estado del rastreo (`FR-TRACKING`, `FR-TRKSTATUS`).
- Cambios en el fix one-shot, «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root (`FR-ONESHOT`,
  FR-TRACKING-016, FR-LOWBATT-018).
- Sin Google Play services: el rastreo sigue usando la ubicación por red de la plataforma, en movimiento y para el
  punto de parada, como hasta ahora.

## Definiciones

- **Alta precisión**: con Google Play services, petición con `PRIORITY_HIGH_ACCURACY` (el proveedor fusionado combina
  GPS, Wi-Fi, celdas y sensores).
- **Precisión equilibrada**: con Google Play services, petición con `PRIORITY_BALANCED_POWER_ACCURACY`.
- **Alta precisión en movimiento**: en rastreo normal y con Google Play services, la petición en movimiento y la del
  punto de parada son siempre de alta precisión, sin cambios según el `acc` de las lecturas.

## Requisitos

- **FR-HIACC-001**: En rastreo normal, con Google Play services y en movimiento, la petición de ubicación activa del
  rastreo es siempre de alta precisión: al arrancar el servicio (FR-TRACKING-002), al pasar de quieto a en movimiento
  (FR-TRACKING-009, FR-TRACKING-026, FR-LOWBATT-013), al volver de rastreo reducido a rastreo normal estando en
  movimiento y cuando el permiso de reconocimiento de actividad llega tarde (FR-TRACKING-028). Sustituye a la precisión
  equilibrada de FR-TRACKING-004 y a FR-HYBRID-001.
- **FR-HIACC-002**: La petición de alta precisión en movimiento usa un intervalo de como mucho 5 min, una distancia
  mínima de 50 m y no espera una ubicación precisa (`waitForAccurateLocation` desactivado), como en FR-TRACKING-004 y
  FR-TRACKING-027.
- **FR-HIACC-003**: En movimiento, el `acc` de las lecturas no cambia la precisión de la petición: con cualquier `acc`
  (por ejemplo 8, 150 y 12 seguidas) la petición sigue siendo la misma petición de alta precisión, sin terminarla ni
  sustituirla. Esto retira FR-HYBRID-002, FR-HYBRID-003 y FR-HYBRID-008.
- **FR-HIACC-004**: Cada lectura de la petición en movimiento, sea cual sea su `acc`, se guarda como punto del rastreo
  según FR-TRACKING-005 y FR-TRACKING-012.
- **FR-HIACC-005**: En rastreo normal y con Google Play services, al pasar de en movimiento a quieto (por `STILL` o por
  falta de movimiento), el locator termina la petición en movimiento y pide el punto de parada con alta precisión, sin
  esperar una ubicación precisa. El resto de FR-TRACKING-007 no cambia: la lectura se guarda como punto aunque esté a
  menos de 50 m del anterior; si en 30 s, medidos con el reloj, no llega ninguna lectura, no se guarda punto de parada;
  en los dos casos la petición termina.
- **FR-HIACC-006**: Quieto, el locator no tiene ninguna petición de ubicación activa (FR-TRACKING-008): la única
  petición de alta precisión que puede haber estando quieto es la del punto de parada, que dura como mucho hasta
  obtener su lectura o hasta los 30 s de FR-HIACC-005.
- **FR-HIACC-007**: Nunca hay dos peticiones activas del rastreo a la vez: al pasar a quieto, la petición en movimiento
  termina antes o al abrir la del punto de parada, y al volver a en movimiento solo queda la de alta precisión.
- **FR-HIACC-008**: En rastreo reducido nunca se usa alta precisión, tampoco para el punto de parada: la petición en
  movimiento es la de FR-LOWBATT-008 (precisión equilibrada, 15 min) y el punto de parada se pide con precisión
  equilibrada (FR-LOWBATT-014). Al pasar a rastreo reducido estando en movimiento, la petición de alta precisión
  termina y la sustituye la de FR-LOWBATT-008 (FR-LOWBATT-010).
- **FR-HIACC-009**: Sin Google Play services, el rastreo sigue usando la ubicación por red de la plataforma
  (`LocationManager` con `NETWORK_PROVIDER`) en movimiento (con el intervalo y la distancia mínima de FR-TRACKING-004)
  y para el punto de parada; nunca el proveedor `gps`, salvo en el rastreo de alta frecuencia del modo antirrobo
  (FR-ATTRACK-029, #146).
- **FR-HIACC-010**: Fuera de un fix one-shot, `dumpsys location` en el device muestra una petición de alta precisión
  hecha para `com.jorge.locator` solo en rastreo normal, con Google Play services, y mientras el device está en
  movimiento o durante la petición del punto de parada; estando quieto tras el punto de parada, ninguna petición
  activa del locator.
- **FR-HIACC-011**: Ningún log del locator contiene las coordenadas de las lecturas (FR-TRACKING-018).

## Tests de JVM

- **FR-HIACC-012**: Con fakes del reconocimiento de actividad, de la fuente de ubicación, de la batería y del reloj,
  sin device ni emulador y sin esperar tiempo real, los tests de JVM comprueban:
  1. al arrancar en rastreo normal, la petición en movimiento es de alta precisión, con intervalo de como mucho 5 min,
     distancia mínima de 50 m y sin esperar una ubicación precisa (FR-HIACC-001, FR-HIACC-002);
  2. en movimiento, lecturas con `acc` 8, 150 y 12 se guardan como puntos y la petición sigue siendo la misma de alta
     precisión, sin terminarla ni abrir otra (FR-HIACC-003, FR-HIACC-004);
  3. al pasar a quieto (por `STILL` y por falta de movimiento), el punto de parada se pide con alta precisión; tras
     obtener la lectura no queda ninguna petición activa; sin lectura en 30 s del reloj, no queda punto ni petición
     (FR-HIACC-005, FR-HIACC-006);
  4. al volver a en movimiento (por una actividad que no es `STILL` y por una lectura pasiva a 50 m o más), la petición
     es de alta precisión (FR-HIACC-001);
  5. en rastreo reducido y en movimiento, la petición es de precisión equilibrada cada 15 min y una lectura con `acc`
     150 no la cambia; al pasar a quieto, el punto de parada es de precisión equilibrada; al pasar de alta precisión a
     rastreo reducido no quedan dos peticiones activas (FR-HIACC-007, FR-HIACC-008);
  6. al volver de rastreo reducido a rastreo normal estando en movimiento, la petición es de alta precisión
     (FR-HIACC-001);
  7. sin Google Play services, la petición en movimiento y la del punto de parada van a la ubicación por red, nunca al
     proveedor `gps` (FR-HIACC-009);
  8. en ningún cambio de estado o de modo quedan dos peticiones activas del rastreo (FR-HIACC-007).
- **FR-HIACC-013**: Las coordenadas de los tests y ejemplos son ficticias.

## Documentación

- **FR-HIACC-014**: `apps/locator/README.md` describe la alta precisión en movimiento: en rastreo normal, petición de
  alta precisión en movimiento (5 min, 50 m, sin esperar una ubicación precisa) sin cambios según el `acc`, punto de
  parada con alta precisión y ninguna petición activa estando quieto; en rastreo reducido, nunca alta precisión; sin
  Google Play services, ubicación por red. Se retira la descripción de la precisión híbrida (subir tras `acc` > 100 m,
  bajar tras 3 lecturas ≤ 50 m).
- **FR-HIACC-015**: La lista de comprobación manual de `apps/locator/README.md` sustituye los puntos de la precisión
  híbrida (FR-HYBRID-013) por, en el device de referencia:
  - en movimiento, `dumpsys location` muestra una petición de alta precisión del locator;
  - detenerse: tras el punto de parada, `dumpsys location` no muestra peticiones activas del locator;
  - un día de uso normal con `dumpsys batterystats`, como en #89, anotando el consumo del locator y el tiempo de GPS, y
    revisar la traza del día en el panel.
  Donde la lista diga que no hay petición del proveedor `gps` fuera del one-shot y de la precisión híbrida, pasa a
  decir fuera del one-shot y de la alta precisión en movimiento.

## Flujos

- **Empieza a moverse**: el device pasa a en movimiento; el locator abre una petición de alta precisión; cada lectura
  es un punto que entra en la cola y llega al server en como mucho 1 min con red.
- **Precisión variable**: llegan lecturas con `acc` 8, 150 y 12; todas se guardan y la petición no cambia.
- **Parada**: el device se queda quieto; el locator pide el punto de parada con alta precisión, lo guarda y no queda
  ninguna petición activa hasta volver a moverse.
- **Batería baja en movimiento**: el rastreo pasa a reducido; la petición pasa a equilibrada cada 15 min y nunca hay
  alta precisión, tampoco para el punto de parada.

No hay pantallas, estados de carga ni mensajes de error nuevos. La notificación sigue como en `FR-TRACKING` y
`FR-LOWBATT`.

## Criterios de aceptación

1. El device empieza a moverse → la petición activa es de alta precisión (FR-HIACC-001).
2. En movimiento, lecturas con `acc` 8, 150, 12 → todas se guardan y la petición sigue siendo de alta precisión, sin
   cambios (FR-HIACC-003, FR-HIACC-004).
3. El device se detiene → se pide un punto de alta precisión para la parada; tras obtenerlo, o a los 30 s sin
   lectura, no queda ninguna petición activa (FR-HIACC-005, FR-HIACC-006).
4. Rastreo reducido en movimiento → petición equilibrada cada 15 min, nunca alta precisión, tampoco para el punto de
   parada (FR-HIACC-008).
5. Sin Google Play services, el rastreo sigue con la ubicación por red (FR-HIACC-009).
6. Los tests de JVM de FR-HIACC-012 pasan sin device ni emulador, y el README describe la alta precisión en movimiento
   y su comprobación manual (FR-HIACC-014, FR-HIACC-015).
