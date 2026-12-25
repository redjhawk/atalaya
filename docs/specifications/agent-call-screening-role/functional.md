# Rol de filtrado de llamadas asignado por el agente

Origen: issue #134 (padre #118), sobre #133 (`docs/specifications/locator-call-screening/functional.md`,
`FR-CALLSCREEN`), que dejó al operador asignar el rol a mano (FR-CALLSCREEN-024) y dijo que el agente lo haría en otra
issue. Amplía el contrato del agente con el locator (`agent/README.md`, `FR-AGENTPERM`). **Cambio privilegiado del
módulo Magisk: requiere revisión humana.**

## Propósito

Sin el rol de filtrado de llamadas, el locator no corta ni rechaza ninguna llamada (FR-CALLSCREEN-021): la política de
llamadas deja de aplicarse sin que nadie lo note. El agente asigna el rol al locator cuando no lo tiene, también tras
reiniciar el device, actualizar el módulo o actualizar o reinstalar el locator, sin que nadie toque el móvil.

## Actores

- **Agente** (`atalaya-agent`): módulo Magisk que corre como root y hace un ciclo cada 5 minutos (`WATCH_INTERVAL`).
- **Locator**: la app `com.jorge.locator` (`LOCATOR_PACKAGE`), que filtra las llamadas cuando tiene el rol.
- **Operador**: instala el módulo y comprueba la lista manual en el device de referencia.

## Alcance

- Comprobar en cada ciclo si el locator tiene el rol de filtrado de llamadas del usuario principal del device y
  asignárselo si no lo tiene.
- Registro en el log del agente de las asignaciones y sus fallos.
- Contrato del agente y lista de comprobación manual en `agent/README.md`.

## Exclusiones

- Conceder y volver a conceder `READ_CONTACTS`: la issue pide solo el rol. Sin ese permiso, `ALL_CONTACTS` sigue
  FR-CALLSCREEN-021; el operador lo concede a mano (FR-CALLSCREEN-024). La lista de FR-AGENTPERM-001 no cambia.
- Cambios en el locator, en el server o en la política de llamadas.
- Retirar el rol a otra app de forma explícita o cualquier otro rol de Android.
- Fijar el rol para que no se pueda quitar: el agente lo vuelve a asignar, como hace con los permisos.
- Firmar las actualizaciones del módulo (ADR 0002).

## Definiciones

- **Rol de filtrado de llamadas** (*call-screening role*): el rol de Android `android.app.role.CALL_SCREENING` del
  usuario principal del device (usuario `0`). Solo una app lo tiene a la vez: asignarlo al locator se lo quita a la que
  lo tuviera.

## Requisitos

- **FR-AGENTROLE-001**: En cada ciclo, con el locator instalado (o reinstalado en ese ciclo, `FR-PERSIST`), el agente
  comprueba si el locator tiene el rol de filtrado de llamadas. Si no lo tiene, se lo asigna en ese mismo ciclo y
  escribe en el log `call screening role assigned`.
- **FR-AGENTROLE-002**: Si el locator ya tiene el rol, el agente no lo asigna de nuevo y no escribe nada en el log por
  el rol. Un ciclo sin cambios (locator instalado, permisos concedidos, rol asignado y locator en marcha) sigue sin
  escribir nada y sin copiar nada.
- **FR-AGENTROLE-003**: El primer ciclo tras arrancar el device comprueba el rol como cualquier otro: tras un reinicio,
  y por tanto tras actualizar el módulo (que se aplica al reiniciar), el locator sin rol lo recupera en ese primer
  ciclo.
- **FR-AGENTROLE-004**: Tras instalar, actualizar o reinstalar el locator, el agente comprueba y, si falta, asigna el
  rol en el mismo ciclo en que concede los permisos (FR-AGENTPERM-001).
- **FR-AGENTROLE-005**: Si el rol se quita al locator (desde los ajustes de Android o porque otra app lo toma), el
  agente se lo vuelve a asignar en el ciclo siguiente.
- **FR-AGENTROLE-006**: Si no puede leer quién tiene el rol, el agente lo asigna como si faltara.
- **FR-AGENTROLE-007**: Si la asignación falla (p. ej. un locator anterior a #133 que no puede tener el rol), el agente
  escribe `call screening role failed` en el log una sola vez por cada versión instalada del locator (ruta de su APK),
  no en cada ciclo, y sigue con el resto del ciclo: permisos, copia del APK y arranque del locator funcionan igual. Lo
  vuelve a intentar en cada ciclo.
- **FR-AGENTROLE-008**: Con el locator no instalado y sin copia local de su APK, el agente no comprueba ni asigna el
  rol.
- **FR-AGENTROLE-009**: Para el rol de filtrado de llamadas, el agente solo asigna ese rol y solo al paquete
  `LOCATOR_PACKAGE`. Fuera del refuerzo del kiosko (FR-AGENTKIOSK) no toca ningún otro rol ni a ninguna otra app; el
  refuerzo del kiosko solo lee los roles HOME, DIALER y EMERGENCY y solo cambia HOME. Las líneas del log por el rol no contienen números de teléfono, ids,
  huellas ni ubicaciones.
- **FR-AGENTROLE-010**: `agent/README.md` describe en «What it does today» y en «Contract with the locator» que el
  agente comprueba y asigna el rol en cada ciclo, que un ciclo sin cambios también lee quién tiene el rol, y añade a la
  lista de comprobación manual en el device de referencia (Android 14): tras quitar el rol al locator (asignándolo a
  otra app o desde los ajustes), en un ciclo como mucho el log muestra `call screening role assigned` y el locator
  vuelve a tenerlo; tras reiniciar sin rol, el locator lo tiene tras el primer ciclo.

## Flujos

- **Rol perdido**: el locator tiene el rol; alguien elige otra app de filtrado de llamadas en los ajustes. En el
  siguiente ciclo, el agente ve que el locator no lo tiene, se lo asigna y lo anota en el log.
- **Arranque**: el device arranca y el locator no tiene el rol. En el primer ciclo, el agente se lo asigna.
- **Actualización del locator**: el locator se actualiza. En el ciclo siguiente, el agente concede los permisos, copia
  el APK y, si el rol falta, lo asigna.
- **Ciclo sin cambios**: todo está bien; el agente lee quién tiene el rol, no asigna nada y no escribe nada.

## Estados vacíos y errores

- Estado del rol ilegible: se asigna (FR-AGENTROLE-006).
- Asignación fallida: una línea de log por versión del locator, reintento cada ciclo, el resto del ciclo sigue
  (FR-AGENTROLE-007).
- Locator ausente sin copia: nada sobre el rol (FR-AGENTROLE-008).

## Criterios de aceptación

Tests de `agent/tests/run.sh`, sin device ni emulador, con un fake de `cmd role` en el `PATH` que registra cada llamada
y responde con el poseedor del rol guardado en un fichero; deben pasar con `sh` y `busybox sh` y con `shellcheck -s sh`:

1. Rol ausente: un ciclo asigna el rol de filtrado de llamadas del usuario `0` a `LOCATOR_PACKAGE` y el log dice
   `call screening role assigned` (FR-AGENTROLE-001).
2. Rol presente: un ciclo no llama a la asignación y, con todo lo demás en orden, no escribe nada en el log ni copia
   nada (FR-AGENTROLE-002).
3. Primer ciclo tras arrancar sin rol, y ciclo tras cambiar la ruta del APK: asignan el rol (FR-AGENTROLE-003,
   FR-AGENTROLE-004).
4. Rol en otra app: el ciclo siguiente lo asigna al locator (FR-AGENTROLE-005).
5. `cmd role` que falla al leer el poseedor: el ciclo asigna el rol (FR-AGENTROLE-006).
6. Asignación que falla: dos ciclos con la misma ruta del APK dejan una sola línea `call screening role failed`, ambos
   intentan asignar, y los permisos y el arranque del locator se hacen igual; con otra ruta, la línea vuelve a
   escribirse (FR-AGENTROLE-007).
7. Locator ausente sin copia: ninguna llamada a `cmd role` (FR-AGENTROLE-008).
8. Las llamadas registradas a `cmd role` solo nombran el rol de filtrado de llamadas y `LOCATOR_PACKAGE`
   (FR-AGENTROLE-009); el test existente que busca comandos de red o captura en el módulo sigue pasando.
