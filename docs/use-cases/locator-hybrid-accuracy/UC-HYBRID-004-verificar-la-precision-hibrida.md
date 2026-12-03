# UC-HYBRID-004: Verificar la precisión híbrida con tests de JVM y la lista de comprobación

Especificación: `docs/specifications/locator-hybrid-accuracy/functional.md` (issue #84).

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device
de referencia.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra la precisión híbrida: precisión equilibrada por defecto,
   paso a alta precisión en movimiento tras una lectura con `acc` > 100 m, vuelta a precisión equilibrada tras 3
   lecturas seguidas con `acc` ≤ 50 m o al pasar a quieto, y que estando quieto nunca queda una petición de alta
   precisión. El README ya no dice que el rastreo nunca usa alta precisión o GPS (FR-HYBRID-012).
2. Ejecuta `assembleDebug lintDebug testDebugUnitTest`. Los tests de JVM pasan con fakes del reconocimiento de
   actividad, de la fuente de ubicación y del reloj, sin esperar tiempo real, y cubren los 8 puntos de FR-HYBRID-010:
   arranque en precisión equilibrada; `acc` 40 y 150 pasan a alta precisión y `acc` 100 no; `acc` 10, 12 y 9 vuelven a
   precisión equilibrada y `acc` 10, 80, 12, 9 no; intervalo, distancia mínima y `waitForAccurateLocation` de la
   petición de alta precisión; la lectura con mala precisión se guarda; paso a quieto (por `STILL` y por falta de
   movimiento) sin petición activa y vuelta en precisión equilibrada; las lecturas pasivas no cambian la precisión; y
   nunca dos peticiones activas a la vez.
3. Las coordenadas de tests y ejemplos son ficticias (FR-HYBRID-011).
4. En el device de referencia sigue la lista de comprobación manual (FR-HYBRID-013):
   1. va en coche por una zona sin Wi-Fi: cuando llega un punto con `acc` > 100 m, `dumpsys location` muestra una
      petición de alta precisión del locator, y la traza del día no salta cientos de metros después;
   2. se detiene estando en alta precisión: tras el punto de parada, `dumpsys location` no muestra peticiones activas
      del locator.
5. Revisa `logcat` del locator durante el trayecto: el cambio de precisión no muestra ninguna coordenada
   (FR-HYBRID-009).

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. Un test falla**: Gradle termina con error y nombra el test; el desarrollador no despliega.
- **E2. Un test espera tiempo real** (p. ej. los 30 s del punto de parada o los 10 min de la falta de movimiento):
  incumple FR-HYBRID-010 y no se acepta.
- **E3. Un punto de la lista manual no se cumple** (p. ej. `dumpsys location` muestra una petición de alta precisión
  del locator con el device quieto): el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests de JVM de la precisión híbrida pasan sin device, emulador ni tiempo real.
- Tests, ejemplos y README no contienen coordenadas reales.

## Requisitos cubiertos

FR-HYBRID-009, FR-HYBRID-010, FR-HYBRID-011, FR-HYBRID-012, FR-HYBRID-013.
