# UC-CALLSCREEN-010: Verificar la aplicación de la política

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Desarrollador u operador del locator.

## Precondiciones

- Código del locator en `apps/locator/`.
- Para la lista manual: device de referencia (Android 14) con el rol y `READ_CONTACTS` concedidos.

## Flujo principal

1. El desarrollador ejecuta `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest`.
2. Los tests de JVM, con fakes de la agenda, del detector de emergencias, del reloj y del rol y un servidor de prueba
   local, cubren las decisiones de salientes, entrantes, ocultos, agenda, región y emergencias, la política guardada, los
   acks, la ausencia de registro y la falta de rol o permiso, y el test del manifiesto.
3. El operador sigue la lista manual de `apps/locator/README.md`: con `EXPLICIT_LIST` y sin red, una saliente permitida
   se establece y otra se corta; una entrante no permitida y una oculta no suenan; con `ALL_CONTACTS`, un contacto con
   dos números permite los dos; una llamada al número de emergencia de prueba se establece; y la política sigue
   aplicándose tras reiniciar el device sin red.

## Flujos alternativos

- **A1. Sin device** (paso 3): los tests de JVM son la verificación automática; la lista manual queda pendiente.

## Flujos de error

- **E1. Un test falla** (paso 2): el cambio no se da por verificado.
- **E2. El manifiesto declara un permiso no permitido** (paso 2): el test del manifiesto falla.

## Postcondiciones

- La aplicación de la política está verificada con tests y con la lista manual; el README describe modos, normalización,
  números ocultos, emergencias, política guardada y que no hay registro de llamadas.

## Requisitos cubiertos

FR-CALLSCREEN-023, FR-CALLSCREEN-024, FR-CALLSCREEN-025.
