# UC-HIACC-004: Verificar la alta precisión en movimiento con tests de JVM y la lista de comprobación

Especificación: `docs/specifications/locator-high-accuracy/functional.md` (issue #112).

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device de
referencia.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra la alta precisión en movimiento: petición de alta
   precisión en rastreo normal (5 min, 50 m, sin esperar una ubicación precisa) sin cambios según el `acc`, punto de
   parada con alta precisión, ninguna petición quieto, nunca alta precisión en rastreo reducido y ubicación por red sin
   Google Play services. La precisión híbrida ya no aparece (FR-HIACC-014).
2. Ejecuta `assembleDebug lintDebug testDebugUnitTest`. Los tests de JVM pasan con fakes, sin esperar tiempo real, y
   cubren los 8 puntos de FR-HIACC-012.
3. Las coordenadas de tests y ejemplos son ficticias (FR-HIACC-013).
4. En el device de referencia sigue la lista manual (FR-HIACC-015): en movimiento, `dumpsys location` muestra una
   petición de alta precisión del locator; al detenerse, tras el punto de parada no muestra ninguna; tras un día de uso
   normal, anota el consumo y el tiempo de GPS con `dumpsys batterystats` como en #89 y revisa la traza del día.

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. Un test falla**: Gradle termina con error y nombra el test; no se despliega.
- **E2. Un test espera tiempo real**: incumple FR-HIACC-012 y no se acepta.
- **E3. Un punto manual no se cumple** (p. ej. petición de alta precisión con el device quieto): se anota y no se da
  por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests pasan sin device, emulador ni tiempo real; el README y la lista manual
  describen la alta precisión.

## Requisitos cubiertos

FR-HIACC-012, FR-HIACC-013, FR-HIACC-014, FR-HIACC-015.
