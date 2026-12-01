# UC-LOCSTATUS-002: Verificar el locator con Gradle y la lista de comprobación

Especificación: `docs/specifications/locator-status-screen/functional.md`.

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra cómo ejecutar compilación, lint y tests de JVM del
   locator con Gradle (FR-LOCSTATUS-010).
2. Ejecuta los comandos del README (`assembleDebug lintDebug testDebugUnitTest`). La compilación y el lint pasan.
3. Los tests de JVM pasan sin device ni emulador, e incluyen:
   - la presentación de la pantalla con fakes: dado un estado de cada permiso, la pantalla presenta "concedido" o
     "no concedido" para él, y "sin datos" para último fix, último envío y conexión de comandos
     (FR-LOCSTATUS-009);
   - la conversión de una lectura en un fix: con una fuente de ubicación simulada que devuelve una lectura con
     coordenadas ficticias (`lat`, `lon`, `acc`, `prov`) y una hora de ejemplo, y un reloj inyectado fijado a otra
     hora distinta, el fix producido tiene esos mismos `lat`, `lon`, `acc` y `prov` y un `ts` igual a la hora de la
     lectura en milisegundos desde la época Unix (FR-LOCSTATUS-012, FR-LOCSTATUS-013).
4. Los tests terminan sin esperar tiempo real.
5. El desarrollador instala el locator en el device y sigue el esqueleto de la lista de comprobación manual del
   README (FR-LOCSTATUS-011): abre el locator desde el lanzador y ve la pantalla de estado; ve nombre y versión; ve
   cada permiso como "concedido" / "no concedido"; cambia un permiso en los ajustes, vuelve y ve el estado nuevo; ve
   "sin datos" en último fix, último envío y conexión de comandos (UC-LOCSTATUS-001).

## Flujos alternativos

- **A1. Fuente distinta de la alta precisión**: la lectura viene de la ubicación por red o es la última posición
  conocida. El fix producido lleva igualmente en `ts` la hora de la propia lectura, nunca la del reloj
  (FR-LOCSTATUS-012, corregido por #26).

## Flujos de error

- **E1. Un test falla**: Gradle termina con error y nombra el test que falla; el desarrollador no despliega.
- **E2. Un punto de la lista manual no se cumple**: el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests de JVM pasan.
- Los tests y el README no contienen coordenadas reales, huellas, hostnames ni credenciales.
- Ningún fix se ha mostrado en la pantalla ni enviado al server.

## Requisitos cubiertos

FR-LOCSTATUS-009, FR-LOCSTATUS-010, FR-LOCSTATUS-011, FR-LOCSTATUS-012, FR-LOCSTATUS-013.
