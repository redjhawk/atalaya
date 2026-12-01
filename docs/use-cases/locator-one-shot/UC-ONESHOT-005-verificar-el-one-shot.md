# UC-ONESHOT-005: Verificar el one-shot con tests de JVM y la lista de comprobación

Especificación: `docs/specifications/locator-one-shot/functional.md`.

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device
con un shell root.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra cómo arrancar el servicio de ubicación, el tiempo
   límite de 30 s, el orden de la alternativa, el reporte sin ubicación, y la ruta y el formato de `last.json` con y
   sin fix (FR-ONESHOT-017).
2. Ejecuta `assembleDebug lintDebug testDebugUnitTest`. Los tests de JVM pasan sin device ni emulador, con una fuente
   de ubicación simulada, un reloj inyectado y batería y red simuladas, y cubren (FR-ONESHOT-013):
   - fix a tiempo: los cinco campos del fix y la muestra del reporte;
   - alternativa: última posición conocida de exactamente 2 minutos, que se usa, y de más de 2 minutos con ubicación
     por red, que da un fix con `prov` `network` (FR-ONESHOT-022);
   - sin fix: reporte sin fix y con la muestra;
   - la caché del último fix tras un reporte con fix y tras uno sin fix (FR-ONESHOT-015).
3. El caso de una fuente de alta precisión que nunca responde termina sin esperar tiempo real: el tiempo límite y la
   antigüedad de la última posición conocida se miden con el reloj inyectado (FR-ONESHOT-014).
4. El desarrollador instala el locator en el device y sigue la lista de comprobación manual del README
   (FR-ONESHOT-023): arranca el servicio desde un shell root al aire libre, ve la notificación mientras dura y cómo
   vuelve a «Atalaya activo» (corregido por #30), y lee con root `last.json` con un fix.
5. Desactiva la ubicación del device, vuelve a arrancar el servicio y, como mucho a los 30 s, lee
   `{ "error": "no_fix" }` en `last.json`.

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. Un test falla**: Gradle termina con error y nombra el test que falla; el desarrollador no despliega.
- **E2. Un test espera tiempo real**: el test tarda lo que el tiempo límite; incumple FR-ONESHOT-014 y no se acepta.
- **E3. Un punto de la lista manual no se cumple**: el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests de JVM pasan sin esperar tiempo real.
- Los tests, ejemplos y el README no contienen coordenadas reales, huellas, hostnames ni credenciales
  (FR-ONESHOT-016).

## Requisitos cubiertos

FR-ONESHOT-013, FR-ONESHOT-014, FR-ONESHOT-015, FR-ONESHOT-016, FR-ONESHOT-017, FR-ONESHOT-022, FR-ONESHOT-023,
FR-LOCSTATUS-013.
