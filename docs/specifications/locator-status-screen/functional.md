# Locator: pantalla de estado

Origen: issue #25 (padre #1). Respuestas del owner en los comentarios de la issue.

## Propósito

El locator existe como app Android que compila, pasa lint y ejecuta tests de JVM. Al abrirlo, quien lleva el device
(o el operador al desplegarlo) ve una **pantalla de estado** mínima: qué app y qué versión es, qué permisos tiene
concedidos y, para el alta y la conexión, unos huecos que otras issues rellenarán con datos reales.

## Actores

- **Persona del device**: quien lleva el device y abre el locator desde el lanzador.
- **Operador**: quien despliega el device y comprueba la pantalla tras instalar.

## Alcance

- Pantalla de estado del locator, que se abre desde el lanzador.
- Fuente de ubicación y reloj sustituibles en los tests de JVM, y conversión de una lectura en un fix.
- `apps/locator/README.md`: cómo ejecutar los tests y esqueleto de la lista de comprobación manual.

## Exclusiones

- Pedir permisos, abrir los ajustes de la app o cualquier otra acción en la pantalla: es solo lectura.
- Datos reales de último fix, último envío al server o conexión de comandos: otras issues los rellenan.
- Actualización en vivo mientras la pantalla está abierta.
- Obtener ubicación real del device, enviar telemetría al server, abrir la conexión de comandos.
- CI: ya la cubre #61; esta issue no la cambia.
- Server y agente.

## Pantalla de estado

- **FR-LOCSTATUS-001**: Abrir el locator desde el lanzador muestra la pantalla de estado.
- **FR-LOCSTATUS-002**: Todos los textos de la pantalla están en español, sea cual sea el idioma del device.
- **FR-LOCSTATUS-003**: La pantalla muestra el nombre de la app ("Atalaya Locator") y su versión, la misma que
  figura en los ajustes de Android para la app (p. ej. "0.1.0").
- **FR-LOCSTATUS-004**: La pantalla muestra tres permisos, cada uno con su nombre y su estado:
  - ubicación precisa;
  - ubicación en segundo plano;
  - notificaciones.
- **FR-LOCSTATUS-005**: El estado de cada permiso es exactamente "concedido" o "no concedido", según Android lo
  tenga concedido o no a la app en el momento de leerlo. Un permiso concedido solo de forma aproximada (ubicación
  aproximada sin precisa) muestra la ubicación precisa como "no concedido".
- **FR-LOCSTATUS-006**: La pantalla muestra, bajo los apartados de alta y conexión, tres datos: último fix, último
  envío al server y conexión de comandos. En esta issue los tres muestran "sin datos". Desde #27, "último envío al
  server" muestra el último lote confirmado y la pantalla añade "Elementos en cola" (FR-OFFQUEUE-029, FR-OFFQUEUE-030).
- **FR-LOCSTATUS-007**: La pantalla es solo lectura: no tiene botones ni acciones, y abrirla no pide ningún permiso
  ni cambia ningún ajuste del device. Desde #150, la única excepción es el botón del modo antirrobo
  (FR-LOCANTITHEFT-001).
- **FR-LOCSTATUS-008**: Los datos se leen al abrir la pantalla y cada vez que vuelve a primer plano. Si un permiso
  cambia en los ajustes de Android y la persona vuelve a la pantalla, ve el estado nuevo. Mientras la pantalla está
  en primer plano, los datos no cambian.

## Tests de JVM

- **FR-LOCSTATUS-009**: La presentación de la pantalla se prueba en la JVM con fakes: dado un estado de cada permiso,
  la pantalla presenta "concedido" o "no concedido" para ese permiso, y "sin datos" para último fix, último envío y
  conexión de comandos; sin device ni emulador.

- **FR-LOCSTATUS-012**: Dada una lectura de la fuente de ubicación (`lat`, `lon`, `acc`, `prov` y la hora en que se
  obtuvo), el locator produce un fix con esos mismos `lat`, `lon`, `acc` y `prov`, sin cambiarlos, y con `ts` igual a
  la hora de la propia lectura, en milisegundos desde la época Unix (el mismo formato que `ts` en el lote). Vale para
  todas las fuentes: alta precisión, ubicación por red y última posición conocida. El `ts` nunca sale del reloj
  (corregido por #26).
- **FR-LOCSTATUS-013**: FR-LOCSTATUS-012 se prueba en la JVM con una fuente de ubicación simulada que da una lectura
  con una hora de ejemplo y un reloj inyectado fijado a otra hora distinta: el test comprueba los cinco campos del fix
  producido, con `ts` igual a la hora de la lectura, termina sin esperar tiempo real y no necesita device ni emulador.
  Las coordenadas del test son ficticias.

El plazo para obtener un fix y la alternativa sin GPS quedan fuera de esta issue (#26). El fix producido no se
muestra en la pantalla ni se envía al server en esta issue: el último fix sigue mostrando "sin datos"
(FR-LOCSTATUS-006).

## Documentación

- **FR-LOCSTATUS-010**: `apps/locator/README.md` describe cómo ejecutar compilación, lint y tests de JVM del locator
  con Gradle.
- **FR-LOCSTATUS-011**: `apps/locator/README.md` contiene el esqueleto de una lista de comprobación manual en el
  device, con al menos: abrir el locator desde el lanzador y ver la pantalla de estado; ver nombre y versión; ver
  cada permiso como "concedido" / "no concedido"; cambiar un permiso en los ajustes, volver y ver el estado nuevo;
  ver "sin datos" en último fix, último envío y conexión de comandos.

## Flujos

- **Éxito**: la persona abre el locator; ve "Atalaya Locator 0.1.0", "Ubicación precisa: concedido", "Ubicación en
  segundo plano: no concedido", "Notificaciones: concedido" y "sin datos" en último fix, último envío y conexión de
  comandos.
- **Permiso cambiado**: la persona va a los ajustes de Android, concede la ubicación en segundo plano y vuelve; la
  pantalla muestra ahora "Ubicación en segundo plano: concedido".
- **Sin permisos**: en una instalación nueva, los tres permisos aparecen como "no concedido"; la pantalla no los
  pide.

No hay estados de carga ni de error: todos los datos son locales y se leen al instante.

## Criterios de aceptación

1. El proyecto compila y pasa lint con Gradle (`assembleDebug lintDebug`).
2. Los tests de JVM (`testDebugUnitTest`) pasan, e incluyen los de FR-LOCSTATUS-009 y FR-LOCSTATUS-013.
3. La pantalla muestra nombre y versión de la app, los tres permisos con "concedido" / "no concedido" y "sin datos"
   en último fix, último envío y conexión de comandos, en español.
4. Volver a la pantalla tras cambiar un permiso muestra su estado nuevo.
5. La pantalla no tiene acciones ni pide permisos.
6. `apps/locator/README.md` explica cómo ejecutar los tests y contiene el esqueleto de la lista de comprobación
   manual.
7. Los tests y ejemplos no contienen coordenadas reales, huellas, hostnames ni credenciales.
