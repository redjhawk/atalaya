# UC-OFFQUEUE-006: Verificar la cola offline con tests de JVM y la lista de comprobación

Especificación: `docs/specifications/locator-offline-queue/functional.md`.

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra qué entra en la cola offline, que es persistente y
   privada, cuándo se envía y la espera de los reintentos, el borrado solo tras confirmación, el reenvío con los mismos
   ID de cliente, el borrado de un lote rechazado con `400`, el descarte por 7 días y por 5000 elementos, el id del
   device (forma, dónde se guarda, que no cambia) y que en el device no se envía nada sin certificado ni dirección del
   device API (FR-OFFQUEUE-022). Ni ese README ni `docs/OPERATIONS.md` dicen ya 24 horas para la caducidad de la cola
   offline: los dos dicen 7 días (FR-OFFQUEUE-033).
2. Ejecuta `assembleDebug lintDebug testDebugUnitTest`. Los tests de JVM pasan contra un servidor HTTP de prueba local,
   con el reloj inyectado y sin esperar tiempo real, y cubren (FR-OFFQUEUE-020): sin red; confirmación perdida;
   borrado solo tras confirmación; cola llena; cola de más de 7 días (lo de 169 horas se descarta; lo de 167 y 168
   horas se envía; lo de entre 24 horas y 7 días ya no se descarta); lotes de más de 500; `400`; persistencia;
   reintentos; id del device; pantalla de estado.
3. Los datos de los tests son ficticios: coordenadas, batería, señales, id del device y huellas (FR-OFFQUEUE-021).
4. En el device, sigue la lista de comprobación manual: «Último envío al server» muestra «sin datos» mientras el
   locator no ha enviado nada, y «Elementos en cola» cuenta 2 más tras un fix one-shot con fix (1 sin fix)
   (FR-OFFQUEUE-032).

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. Un test falla**: Gradle termina con error y nombra el test; el desarrollador no despliega.
- **E2. Un test espera tiempo real** (p. ej. los 15 min de un reintento): incumple FR-OFFQUEUE-020 y no se acepta.
- **E3. Un punto de la lista manual no se cumple**: el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests de JVM de la cola pasan sin device, emulador ni tiempo real.
- Tests, ejemplos y README no contienen coordenadas reales, huellas, hostnames ni credenciales.

## Requisitos cubiertos

FR-OFFQUEUE-020, FR-OFFQUEUE-021, FR-OFFQUEUE-022, FR-OFFQUEUE-032, FR-OFFQUEUE-033.
