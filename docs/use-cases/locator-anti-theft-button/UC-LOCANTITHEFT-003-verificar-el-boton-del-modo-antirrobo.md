# UC-LOCANTITHEFT-003: Verificar el botón del modo antirrobo

Especificación: `docs/specifications/locator-anti-theft-button/functional.md`.

## Actor

Desarrollador u operador del locator.

## Precondiciones

- El repositorio con el cambio de #150; para la lista manual, el locator desplegado en el device de referencia y el
  server en marcha.

## Flujo principal

1. El desarrollador ejecuta `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest`.
2. Los tests de JVM, con un server HTTP local simulado y reloj y zona horaria inyectados, sin device ni emulador ni
   esperas reales, comprueban la consulta, la activación y sus estados: consultando, activo con su hora y sin botón,
   inactivo, no se pudo consultar, activando, fallo de la activación sin nada pendiente y una sola petición a la vez.
   Comprueban la ruta y el método que recibe el server simulado y los textos y el botón del apartado; ninguna
   petición de desactivar ni de renovar.
3. El proyecto pasa los tres objetivos.
4. El operador sigue la lista de comprobación manual de `apps/locator/README.md`: ver el estado del modo; activarlo con
   un toque y ver «activo hasta HH:MM» sin botón, con `ACTIVATED` de `device` en el historial del panel; con el modo
   activado desde el panel, ver activo sin botón al volver; tras desactivarlo desde el panel, ver inactivo; sin red,
   ver «no se pudo consultar» y, si la red cae al pulsar, «No se pudo activar el modo antirrobo» sin que se active al
   volver la red.

## Flujos alternativos

- **A1. Un test falla**: se corrige el cambio hasta que pasan; los tests no se relajan.

## Flujos de error

- **E1. Sin tests**: un estado o un fallo sin test impide dar el cambio por verificado.

## Postcondiciones

- Los tests usan ids, horas y huellas de ejemplo evidentes.
- La lista manual de `apps/locator/README.md` incluye los pasos anteriores.

## Requisitos cubiertos

FR-LOCANTITHEFT-013, FR-LOCANTITHEFT-014.
