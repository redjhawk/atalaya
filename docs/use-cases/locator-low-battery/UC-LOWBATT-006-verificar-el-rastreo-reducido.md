# UC-LOWBATT-006: Verificar el rastreo reducido con tests de JVM y la lista de comprobación

Especificación: `docs/specifications/locator-low-battery/functional.md` (issue #85).

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device de
referencia con un shell root.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra el rastreo reducido: entrada con menos de 15 % y sin
   cargar, salida al cargar o con 20 % o más, petición en movimiento de precisión equilibrada cada 15 min y nunca alta
   precisión ni GPS, falta de movimiento a los 30 min, ninguna petición estando quieto, el texto «Rastreo reducido:
   batería baja» y que «Actualizar ahora» sigue igual. Donde el README decía que la notificación en reposo siempre dice
   «Rastreo activo», aparece la excepción del rastreo reducido (FR-LOWBATT-022).
2. Ejecuta `assembleDebug lintDebug testDebugUnitTest`. Los tests de JVM pasan con fakes de la batería, del
   reconocimiento de actividad, de la fuente de ubicación y del reloj, sin esperar tiempo real, y cubren los 11 puntos
   de FR-LOWBATT-020.
3. Las coordenadas de tests y ejemplos son ficticias (FR-LOWBATT-021).
4. En el device de referencia, desde un shell root, sigue la lista de comprobación manual (FR-LOWBATT-023):
   1. `dumpsys battery set level 10` y `dumpsys battery unplug`: la notificación pasa a «Rastreo reducido: batería
      baja»; `dumpsys battery reset`: vuelve a «Rastreo activo»;
   2. `dumpsys battery set level 14`, `unplug` y después `set level 17`: sigue «Rastreo reducido: batería baja»;
      `set level 20`: «Rastreo activo»;
   3. en rastreo reducido y en movimiento, `dumpsys location` muestra una petición del locator de precisión equilibrada
      con intervalo de 15 min y ninguna del proveedor `gps`;
   4. en rastreo reducido, pulsa «Actualizar ahora» en el panel: llega un fix nuevo y la notificación vuelve a «Rastreo
      reducido: batería baja».
5. Restaura la batería con `dumpsys battery reset` al terminar.

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. Un test falla**: Gradle termina con error y nombra el test; el desarrollador no despliega.
- **E2. Un test espera tiempo real** (p. ej. los 15 min de la petición o los 30 min de la falta de movimiento): incumple
  FR-LOWBATT-020 y no se acepta.
- **E3. Un punto de la lista manual no se cumple** (p. ej. `dumpsys location` muestra una petición `gps` del locator en
  rastreo reducido): el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests de JVM del rastreo reducido pasan sin device, emulador ni tiempo real.
- El manifiesto no declara ningún permiso nuevo.
- Tests, ejemplos y README no contienen coordenadas reales.

## Requisitos cubiertos

FR-LOWBATT-020, FR-LOWBATT-021, FR-LOWBATT-022, FR-LOWBATT-023.
