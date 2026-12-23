# UC-KIOSK-010: Verificar el kiosko con tests de JVM y la lista manual

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Desarrollador y operador.

## Precondiciones

- Locator compilable con Gradle; device de referencia para la lista manual.

## Flujo principal

1. El desarrollador ejecuta `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest`.
2. Los tests, con reloj y zona sustituibles, servidor local y superficie del kiosko falsa, cubren franja, medianoche,
   cambio de zona y de hora, manual sobre franja, ack, franjas, reinicio y manifiesto.
3. El operador lee en `apps/locator/README.md` cuándo entra y sale el kiosko (franjas en hora local, `LOCK`/`UNLOCK`,
   orden en vigor, arranque) y los comandos root de los permisos.
4. Recorre la lista manual en el device de referencia: franja que empieza en unos minutos sin red; `lock` y `unlock`
   desde el panel; Atrás sin efecto; ausencia en Recientes; emergencia, alarma y audio con el kiosko visible; kiosko de
   vuelta tras reiniciar dentro de una franja.

## Flujos alternativos

- Ninguno.

## Flujos de error

- **E1. Un test falla** (paso 2): el cambio no se da por terminado.
- **E2. Un paso manual falla** (paso 4): se corrige antes de desplegar.

## Postcondiciones

- Los criterios de aceptación y la lista manual pasan; los tests usan datos de ejemplo evidentes.

## Requisitos cubiertos

FR-KIOSK-030, FR-KIOSK-026.
