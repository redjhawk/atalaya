# Locator: kiosko de reloj por franjas y por LOCK/UNLOCK

Origen: issue #128 (padre #118), sobre #127 (`docs/specifications/lock-schedules/functional.md`, `FR-LOCK`). Depende
de la conexión de comandos del locator (#32), del servicio de ubicación (`FR-FGSERVICE`) y del id del device
(`FR-OFFQUEUE-023`). Decisión de zona: `docs/adr/0007-locator-evaluates-lock-schedules-in-device-time-zone.md`.

## Propósito

Cuando el device debe estar bloqueado, el locator muestra a pantalla completa el **kiosko de reloj**: solo hora, fecha y
batería. Entra y sale del kiosko por dos caminos: las **franjas guardadas** en el device, que aplica con su propio reloj
también sin red, y los comandos `LOCK`/`UNLOCK` del server, que confirma con un ack. La última orden recibida manda
hasta el siguiente cambio de franja.

## Actores

- **Persona del device**: ve el kiosko mientras el device está bloqueado y el uso normal fuera de él.
- **Locator**: guarda las franjas, decide el estado del kiosko, lo muestra u oculta y confirma los comandos.
- **Server**: entrega las franjas (`GET /lock-schedules/{device}`) y los comandos `LOCK`, `UNLOCK` y
  `RELOAD_LOCK_SCHEDULES` (contrato de #127, sin cambios).
- **Operador**: concede al desplegar los permisos del kiosko y lo comprueba con la lista manual.

## Alcance

- Kiosko de reloj a pantalla completa, sin salida con Atrás.
- Franjas guardadas en el device, obtenidas del server al arrancar y al recibir `RELOAD_LOCK_SCHEDULES`.
- Entrada y salida del kiosko en cada cambio de franja, en la hora local del device, también sin red.
- Reevaluación ante un cambio de hora o de zona horaria del device.
- `LOCK` y `UNLOCK` (`reason` `schedule` o `manual`) recibidos por la conexión de comandos o por la consulta de
  pendientes, con su ack.
- Reaplicación del estado al arrancar el locator.
- Permisos del manifiesto para el kiosko y documentación en `apps/locator/README.md`.

## Exclusiones

- Cambios en el server, en su contrato o en el agente. Que el agente conceda y vuelva a conceder los permisos nuevos
  del kiosko es otra issue; aquí el operador los concede a mano (FR-KIOSK-026).
- Impedir salir del kiosko con Inicio, Recientes, la barra de notificaciones o los ajustes rápidos: solo se intercepta
  Atrás. El kiosko vuelve a mostrarse en la siguiente reaplicación (FR-KIOSK-012).
- Lista blanca de llamadas y bloqueo de apps: otras issues de #118.
- Encender la pantalla al entrar en el kiosko, mantenerla encendida o sustituir la pantalla de bloqueo de Android.
- Mostrar el estado del kiosko o las franjas en la pantalla de estado o en la notificación del servicio.
- Pedir a la persona del device permisos o confirmaciones.

## Definiciones

- **Kiosko de reloj** (*clock kiosk*): pantalla del locator que ocupa toda la pantalla mientras el device está
  bloqueado y muestra solo hora, fecha y batería.
- **Estado del kiosko**: `LOCKED` (kiosko visible) o `NORMAL` (kiosko oculto), lo que el locator decide en cada momento.
- **Franjas guardadas**: el último conjunto de franjas de bloqueo que el locator obtuvo del server, guardado en su
  almacenamiento privado. Tienen la forma y las reglas de la sección «Franja de bloqueo» de `FR-LOCK` (días en que
  empieza, `start`, `end`, `enabled`, cruce de la medianoche, `end` no incluido, solapes).
- **Hora local del device**: la hora del reloj del device en la zona horaria que tiene configurada Android en ese
  momento. `start` y `end` de las franjas guardadas se leen en ella, no en la zona de las franjas del server.
- **Estado de las franjas**: `LOCKED` si en ese instante, en hora local del device, lo cubre al menos una franja
  guardada habilitada; `NORMAL` si no.
- **Cambio de franja (en el locator)**: instante, en hora local del device, en que empieza o acaba una franja guardada
  habilitada.
- **Orden en vigor**: el último `LOCK` o `UNLOCK` aplicado, sea cual sea su `reason`, desde que el locator lo recibe
  hasta el primer cambio de franja posterior o hasta que las franjas guardadas cambian, lo que llegue antes.

## Kiosko de reloj

- **FR-KIOSK-001**: El kiosko ocupa toda la pantalla, sin barra de estado ni barra de navegación visibles (pantalla
  completa inmersiva). Un gesto desde el borde puede mostrarlas un momento; el kiosko sigue debajo.
- **FR-KIOSK-002**: El kiosko muestra solo: la hora local del device en formato 24 h `HH:MM` (p. ej. `07:05`), la fecha
  en español con día de la semana, día y mes (p. ej. «martes, 23 de diciembre») y el nivel de batería en porcentaje
  (p. ej. «85 %»), seguido de «cargando» cuando el device está cargando. No muestra contactos, botones de llamada,
  marcador, notificaciones, apps ni ningún control.
- **FR-KIOSK-003**: La hora y la fecha que muestra el kiosko cambian como mucho 1 minuto después de cambiar en el reloj
  del device; el nivel de batería, como mucho 1 minuto después de cambiar.
- **FR-KIOSK-004**: Atrás, con botón o con gesto, no hace nada con el kiosko visible: el kiosko sigue visible.
- **FR-KIOSK-005**: Hay como mucho un kiosko: entrar en el kiosko con el kiosko ya visible no abre otro, y Atrás nunca
  descubre un segundo kiosko debajo.
- **FR-KIOSK-006**: El kiosko no aparece en la lista de Recientes de Android.
- **FR-KIOSK-007**: Al pasar a `NORMAL`, el kiosko desaparece y la persona del device ve lo que había antes debajo (o el
  lanzador).

## Estado del kiosko

- **FR-KIOSK-008**: Sin orden en vigor, el estado del kiosko es el estado de las franjas. Con orden en vigor, es el de
  su tipo: `LOCKED` para `LOCK` y `NORMAL` para `UNLOCK`, aunque las franjas digan lo contrario.
- **FR-KIOSK-009**: Sin franjas guardadas (nunca obtenidas, o un conjunto vacío) y sin orden en vigor, el estado del
  kiosko es `NORMAL`.
- **FR-KIOSK-010**: Una franja guardada con `enabled: false` nunca pone el kiosko en `LOCKED` ni produce cambios de
  franja.
- **FR-KIOSK-011**: Una franja que cruza la medianoche cubre desde `start` del día indicado hasta `end` del día
  siguiente en hora local del device: con `{"days": ["mon"], "start": "22:00", "end": "07:00", "enabled": true}`, el
  kiosko está en `LOCKED` de lunes 22:00 a martes 07:00 y en `NORMAL` el martes a las 07:00.
- **FR-KIOSK-012**: Cada vez que el locator decide el estado del kiosko (cambio de franja, comando, cambio de hora o de
  zona, franjas nuevas, arranque), lo aplica: con `LOCKED` muestra el kiosko aunque la persona del device hubiera salido
  de él con Inicio; con `NORMAL` lo quita si está visible.
- **FR-KIOSK-013**: Una hora que no existe un día por el cambio al horario de verano vale ese día por el instante en que
  el reloj salta; una que ocurre dos veces por el cambio al horario de invierno vale por su primera vez (como
  FR-LOCK-029, en la zona del device).

## Cambios de franja sin red

- **FR-KIOSK-014**: En cada cambio de franja, el locator termina la orden en vigor, si la hay, y aplica el estado de las
  franjas, como mucho 1 minuto después del cambio, sin red, sin conexión de comandos y sin ninguna petición al server.
  Con el device en reposo profundo (Doze) también.
- **FR-KIOSK-015**: Dos franjas que se solapan o se encadenan no sacan del kiosko en el cambio de franja intermedio si
  el instante sigue cubierto: con `22:00`–`07:00` y `06:00`–`08:00`, el kiosko sigue a las 07:00 y desaparece a las
  08:00.
- **FR-KIOSK-016**: Ante un cambio de la hora del device o de su zona horaria, el locator vuelve a calcular en como
  mucho 1 minuto el estado del kiosko y el siguiente cambio de franja con la hora local nueva. La orden en vigor termina
  si, con la hora local nueva, ya hay un cambio de franja entre el momento en que se recibió y ahora; si no, sigue. Ej.:
  con una franja de 22:00 a 07:00 a las 21:30 en `Europe/Madrid`, sin orden en vigor, pasar el device a
  `Atlantic/Azores` (20:30) no cambia nada, y pasarlo a `Europe/Athens` (22:30) muestra el kiosko.

## LOCK y UNLOCK

Llegan como cualquier comando del locator: por la conexión de comandos o en los pendientes que consulta al conectarse,
con las reglas de entrega única de #32.

- **FR-KIOSK-017**: Al recibir un `LOCK` o un `UNLOCK`, con `reason` `schedule` o `manual`, el locator lo pone como
  orden en vigor y aplica su estado al momento: `LOCK` muestra el kiosko, `UNLOCK` lo quita. Un `LOCK` con el kiosko ya
  visible lo deja visible; un `UNLOCK` con el kiosko oculto no hace nada visible.
- **FR-KIOSK-018**: Tras aplicar el estado, el locator responde con un ack `ok` del `id` del comando, por la conexión de
  comandos o, si no está abierta, por HTTP, como los demás comandos. Si Android no le deja mostrar el kiosko (p. ej. sin
  el permiso de mostrar sobre otras apps), el ack de un `LOCK` es `error` y la orden en vigor sigue siendo `LOCK`.
- **FR-KIOSK-019**: La orden en vigor manda hasta el siguiente cambio de franja: con una franja de 22:00 a 07:00, un
  `UNLOCK` recibido a las 23:00 quita el kiosko, no pasa nada a las 07:00 y el kiosko vuelve a las 22:00 siguientes; un
  `LOCK` recibido a las 15:00 muestra el kiosko hasta las 22:00, y sigue hasta las 07:00 por la franja.
- **FR-KIOSK-020**: Un comando recibido otra vez con el mismo `id` no se aplica de nuevo: se responde con el mismo ack.
  Un `UNLOCK` recibido tras un `LOCK` sustituye su orden en vigor, y al revés.
- **FR-KIOSK-021**: El locator conserva la orden en vigor si su proceso o el device se reinician: al arrancar la aplica
  si desde que la recibió no ha habido ningún cambio de franja de las franjas guardadas; si lo ha habido, la descarta y
  aplica el estado de las franjas.

## Franjas guardadas

- **FR-KIOSK-022**: Al arrancar el servicio de ubicación (también tras arrancar el device o tras morir el proceso), el
  locator aplica en seguida el estado del kiosko con las franjas guardadas y la orden en vigor, sin esperar a la red.
  Después pide sus franjas con `GET /lock-schedules/{device}`; si responde `200`, las guarda y vuelve a aplicar el
  estado. Si no hay red, no está dado de alta o la respuesta no es `200`, sigue con las franjas guardadas.
- **FR-KIOSK-023**: Al recibir `RELOAD_LOCK_SCHEDULES`, el locator pide sus franjas como en FR-KIOSK-022. Si responde
  `200`, guarda el conjunto recibido, termina la orden en vigor, aplica el estado de las franjas nuevas y responde con un
  ack `ok`. Si no, conserva las franjas guardadas y la orden en vigor y responde con un ack `error`.
- **FR-KIOSK-024**: Unas franjas obtenidas al arrancar que son distintas de las guardadas terminan la orden en vigor,
  como con `RELOAD_LOCK_SCHEDULES`; si son iguales, la orden en vigor sigue.
- **FR-KIOSK-025**: Las franjas guardadas se conservan tras reiniciar el locator o el device y solo cambian con una
  respuesta `200` del server. Un fichero de franjas ilegible cuenta como sin franjas guardadas.

## Permisos

- **FR-KIOSK-026**: El manifiesto final añade a la lista de FR-FGSERVICE-007 exactamente `SCHEDULE_EXACT_ALARM` (cambios
  de franja a su hora) y `SYSTEM_ALERT_WINDOW` (mostrar el kiosko desde segundo plano), y ninguno más; FR-FGSERVICE-008
  sigue igual. El operador los concede con root al desplegar (comandos en `apps/locator/README.md`). Sin
  `SCHEDULE_EXACT_ALARM`, los cambios de franja se aplican igualmente, pero pueden llegar más tarde de 1 minuto.

## Lo que el kiosko no toca

- **FR-KIOSK-027**: Con el kiosko visible siguen funcionando igual: la llamada de emergencia y el SOS de emergencia de
  Android, la alarma del reloj (suena y se puede parar desde su propia pantalla), la reproducción de audio y vídeo en
  curso, los botones de volumen y de encendido, y la pantalla de una llamada entrante. Al terminar una alarma o una
  llamada con el estado del kiosko `LOCKED`, el kiosko vuelve a verse.
- **FR-KIOSK-028**: El kiosko no apaga ni enciende la pantalla y no cambia la pantalla de bloqueo de Android: con la
  pantalla apagada, entrar en el kiosko no la enciende, y al encenderla se ve la pantalla de bloqueo de Android y, tras
  desbloquearla, el kiosko.
- **FR-KIOSK-029**: El rastreo continuo, los fixes one-shot, la cola offline y la conexión de comandos siguen funcionando
  igual con el kiosko visible o no.

## Documentación

- **FR-KIOSK-030**: `apps/locator/README.md` describe el kiosko, cuándo entra y sale (franjas en hora local del device,
  `LOCK`/`UNLOCK`, orden en vigor, arranque), los comandos root para conceder `SCHEDULE_EXACT_ALARM` y
  `SYSTEM_ALERT_WINDOW`, y añade a la lista de comprobación manual en el device de referencia: entrar y salir con una
  franja que empieza en unos minutos, con el device sin red; `lock` y `unlock` desde el panel; Atrás sin efecto; el
  kiosko no está en Recientes; la llamada de emergencia, una alarma y audio en curso con el kiosko visible; y el kiosko
  de vuelta tras reiniciar el device dentro de una franja.

## Flujos

- **Noche sin red**: el device tiene guardada una franja de lunes a viernes de 22:00 a 07:00 y está en modo avión. A las
  22:00 aparece el kiosko con la hora, la fecha y la batería; Atrás no hace nada. A las 07:00 desaparece.
- **Bloqueo manual**: a las 16:00, el device conectado recibe un `LOCK` `manual`; aparece el kiosko y el server recibe
  el ack `ok`. Recibe después un `UNLOCK` `manual`; el kiosko desaparece y se confirma con `ok`.
- **Desbloqueo dentro de la franja**: a las 23:00, dentro de la franja, un `UNLOCK` `manual` quita el kiosko; a las 07:00
  no pasa nada; a las 22:00 siguientes vuelve el kiosko.
- **Franjas nuevas**: la persona del panel guarda franjas nuevas; el locator recibe `RELOAD_LOCK_SCHEDULES`, las pide,
  las guarda, aplica su estado y confirma con `ok`.
- **Reinicio**: el device se reinicia a las 23:30 dentro de la franja, sin red; al arrancar el locator, el kiosko vuelve.

## Estados vacíos y errores

- Sin franjas guardadas ni orden en vigor: el kiosko no aparece nunca por el paso del tiempo.
- Sin alta o sin red al arrancar: el locator usa las franjas guardadas; no hay mensaje de error para la persona del
  device.
- Un `RELOAD_LOCK_SCHEDULES` que no consigue las franjas: ack `error`, nada cambia.
- Sin permiso para mostrar el kiosko: ack `error` del `LOCK`; el locator vuelve a intentarlo en la siguiente
  reaplicación (FR-KIOSK-012).

## Criterios de aceptación

Tests de JVM con el reloj y la zona horaria del reloj sustituibles, un servidor HTTP/WebSocket de prueba local y una
superficie del kiosko falsa que registra si el kiosko está visible:

1. Franja: con una franja de lunes de 10:00 a 11:00 guardada, el kiosko está oculto a las 09:59, visible a las 10:00 y
   oculto a las 11:00, sin el servidor de prueba (FR-KIOSK-008, FR-KIOSK-014).
2. Medianoche: con una franja de lunes de 22:00 a 07:00, visible de lunes 22:00 a martes 06:59 y oculto a las 07:00 del
   martes; oculto el martes a las 22:00 si el martes no está en `days` (FR-KIOSK-011). Solapes de FR-KIOSK-015.
3. Cambio de zona y de hora: los casos de FR-KIOSK-016, y el siguiente cambio de franja calculado con la zona nueva.
4. Manual sobre franja: los casos de FR-KIOSK-019; un `LOCK` seguido de un `UNLOCK` deja el kiosko oculto.
5. Ack: un `LOCK` y un `UNLOCK` por la conexión de comandos reciben un ack `ok` con su `id`; sin conexión, por HTTP; un
   `LOCK` sin poder mostrar el kiosko recibe `error`; un `id` repetido no se aplica dos veces (FR-KIOSK-017,
   FR-KIOSK-018, FR-KIOSK-020).
6. Franjas: `RELOAD_LOCK_SCHEDULES` con `200` guarda las franjas, termina la orden en vigor y responde `ok`; con error
   responde `error` sin cambiar nada; al arrancar se aplican las franjas guardadas antes de la respuesta del servidor de
   prueba y las del servidor después (FR-KIOSK-022 a FR-KIOSK-025).
7. Reinicio: una orden en vigor sin cambio de franja intermedio se conserva tras recrear el locator; con un cambio de
   franja intermedio se descarta (FR-KIOSK-021).
8. El test del manifiesto de FR-FGSERVICE-009 acepta además `SCHEDULE_EXACT_ALARM` y `SYSTEM_ALERT_WINDOW` y sigue
   fallando con cualquier otro permiso (FR-KIOSK-026).
9. Los tests usan ids, huellas y franjas de ejemplo evidentes; el repo no contiene datos reales.
