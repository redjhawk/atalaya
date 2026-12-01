# UC-FGSERVICE-007: Verificar el servicio con tests de JVM y la lista de comprobación

Especificación: `docs/specifications/locator-foreground-service/functional.md`.

## Actor

Desarrollador del locator (o el operador antes de desplegarlo), en su máquina y, para la lista manual, en el device
con un shell root.

## Precondiciones

- El repositorio está clonado y el entorno de Gradle del locator está preparado.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `apps/locator/README.md` y encuentra que el servicio de ubicación está siempre activo con una
   notificación visible y silenciosa («Atalaya activo» / «Obteniendo la ubicación») que vuelve si se descarta, que se
   inicia al arrancar el device y se reanuda si Android mata el proceso, que no hay forma de pararlo, cómo arrancarlo y
   pedir un fix desde un shell root, qué pasa sin permiso de ubicación o de notificaciones y la lista de permisos
   declarados (FR-FGSERVICE-010).
2. Ejecuta `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest`. Pasa, sin
   device ni emulador, y sin que ningún test espere tiempo real (FR-FGSERVICE-020).
3. Un test comprueba el manifiesto de la app contra la lista de FR-FGSERVICE-007 y contra los permisos prohibidos de
   FR-FGSERVICE-008 (FR-FGSERVICE-009).
4. Los tests de JVM con fakes comprueban (FR-FGSERVICE-020): el texto de la notificación en reposo, durante un
   one-shot y tras terminarlo; que tras un one-shot con permisos el servicio sigue funcionando; que un arranque sin
   petición de fix (arranque del device o reanudación) no hace one-shot ni cambia la caché; y los casos sin permiso de
   ubicación y sin permiso de notificaciones.
5. El desarrollador instala el locator en el device y sigue la lista de comprobación manual del README
   (FR-FGSERVICE-011):
   - aplica los comandos de permisos (UC-FGSERVICE-006) y ve en Ajustes que no se pueden revocar;
   - arranca el servicio desde un shell root, ve «Obteniendo la ubicación» y luego «Atalaya activo», con la
     notificación aún visible y sin sonido, vibración ni aviso emergente (UC-FGSERVICE-001);
   - descarta la notificación y la ve volver (UC-FGSERVICE-003);
   - comprueba que ni la notificación ni la pantalla de estado tienen botón o acción para parar el servicio;
   - mata el proceso del locator con root y ve volver el servicio con «Atalaya activo» sin que cambie `last.json`
     (UC-FGSERVICE-004);
   - reinicia el device y ve «Atalaya activo» sin abrir el locator, con `last.json` sin cambios (UC-FGSERVICE-002);
   - pide un fix desde un shell root y lee `last.json` con root;
   - en Ajustes ve que los permisos de la app no incluyen cámara, micrófono, SMS ni llamadas.

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. El manifiesto declara un permiso de más**: por ejemplo, una dependencia añade `CAMERA` o un permiso fuera de la
  lista. El test de FR-FGSERVICE-009 falla y Gradle termina con error; el desarrollador no despliega.
- **E2. Otro test falla**: Gradle termina con error y nombra el test que falla; el desarrollador no despliega.
- **E3. Un test espera tiempo real**: incumple FR-FGSERVICE-020 y no se acepta.
- **E4. Un punto de la lista manual no se cumple**: el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- El locator compila, pasa lint y sus tests de JVM pasan sin esperar tiempo real.
- El README describe el servicio, los comandos de permisos y la lista de comprobación manual, sin coordenadas reales,
  huellas, hostnames ni credenciales.

## Requisitos cubiertos

FR-FGSERVICE-007, FR-FGSERVICE-008, FR-FGSERVICE-009, FR-FGSERVICE-010, FR-FGSERVICE-011, FR-FGSERVICE-020,
FR-FGSERVICE-021.
