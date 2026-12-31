# GLOSSARY — Atalaya

Vocabulario compartido del proyecto. Todos los agentes y documentos usan **estos** términos para
evitar ambigüedad y verbosidad. Si un concepto no está aquí, se añade antes de usarlo en el código.

## Componentes
- **device**: el móvil gestionado; por ahora uno solo (Samsung Galaxy XCover 5, rooteado con Magisk).
- **atalaya-locator** (*locator*): app Kotlin on-device. Ubicación (one-shot + continua), escaneo
  WiFi/celdas, telemetría de sensores/pantalla, canal WebSocket y captura del SOS.
- **pantalla de estado** (*status screen*): pantalla del locator que se abre desde el lanzador; muestra versión,
  permisos y datos de alta y conexión. No es el **estado del device** del panel. Evitar *dashboard*, *home*.
- **fuente de ubicación** (*location source*): de donde el locator obtiene las lecturas de ubicación; sustituible por
  un fake en los tests. Evitar *proveedor* (eso es `prov`), *GPS* a secas.
- **lectura** (*reading*): lo que devuelve la fuente de ubicación (`lat`, `lon`, `acc`, `prov` y la hora en que se
  obtuvo); el locator la convierte en un fix con esa hora como `ts`. Evitar *muestra* (eso es batería y red),
  *posición*.
- **servicio de ubicación** (*location service*): servicio en primer plano del locator (`LocationService`), siempre
  activo y siempre con su notificación; se inicia al arrancar el device y desde un shell root, y la orden del shell
  pide además un fix one-shot que escribe la caché del último fix. Evitar *daemon*, *worker*.
- **en reposo** (*idle*): el servicio de ubicación funciona sin ningún one-shot en curso; su notificación dice «Rastreo
  activo» («Rastreo reducido: batería baja» en rastreo reducido). El rastreo continuo sigue funcionando en reposo. Evitar *inactivo*, *parado* (el servicio no está parado).
- **rastreo continuo** (*tracking*): lo que hace el locator, siempre que funciona el servicio de ubicación, para
  guardar puntos del rastreo sin que nadie los pida; no se puede apagar (ADR 0006). Evitar *seguimiento*, *tracking
  mode*. No es el fix one-shot.
- **punto del rastreo** (*tracking point*): fix que guarda el rastreo continuo, sin muestra. Evitar *posición*,
  *muestra*.
- **reconocimiento de actividad** (*activity recognition*): lo que Android informa de la actividad física del device
  (`STILL`, a pie, en vehículo…). Evitar *detector de movimiento*.
- **quieto** (*still*): el device cuando el reconocimiento de actividad dice `STILL`, o tras una falta de movimiento;
  el locator no tiene ninguna petición de ubicación activa. Evitar *parado* y *en reposo* (eso es del servicio).
- **en movimiento** (*moving*): el device cuando no está quieto, también sin reconocimiento de actividad disponible.
- **falta de movimiento** (*no-movement timeout*): 10 min en movimiento sin guardar un punto del rastreo a 50 m o más
  del anterior; con reconocimiento de actividad disponible, el locator pasa a quieto como con `STILL`. Evitar
  *inactividad*, *timeout de reposo* (en reposo es del servicio).
- **alta precisión en movimiento** (*high accuracy while moving*): en rastreo normal y con Google Play services, la
  petición en movimiento y la del punto de parada son siempre de alta precisión (`PRIORITY_HIGH_ACCURACY`), sin cambios
  según el `acc`; quieto, ninguna petición. Sustituye desde #112 a la **precisión híbrida** (subir tras `acc` > 100 m,
  bajar tras 3 lecturas ≤ 50 m), que ya no existe. Evitar *modo GPS*, *boost*. No es la fuente de alta precisión del
  fix one-shot.
- **rastreo reducido** (*reduced tracking*): modo del rastreo continuo con batería baja (menos de 15 % sin cargar,
  hasta cargar o llegar a 20 %): en movimiento, petición equilibrada cada 15 min, nunca alta precisión ni GPS. Lo
  decide solo la batería; el rastreo no se pausa. Su contrario es el **rastreo normal**. Evitar *modo ahorro*, *modo
  batería*, *pausa*.
- **estado del rastreo** (*tracking state*, campo `tracking`): lo que el locator informa en cada muestra sobre su
  rastreo continuo: `moving`, `still` (con `since`, cuándo pasó a quieto), `reduced`, `no_permission` o `anti_theft`
  (rastreo de alta frecuencia; «Rastreo: antirrobo»), con prioridad `no_permission` > `anti_theft` > `reduced` >
  `still`/`moving`. El panel lo muestra como «Rastreo: …»; «parado desde» es solo el texto
  del panel para `still`. Evitar *modo* (eso es rastreo normal o reducido), *estado del device* (eso es el bloque
  entero).
- **cargando** (*charging*): el device conectado a la corriente (cargador, USB o inalámbrica), esté o no la batería
  llena. Evitar *enchufado* en los textos de requisitos.
- **lectura pasiva** (*passive reading*): lectura de ubicación que Android obtiene para otra app y entrega también al
  locator sin que la pida. Evitar *proveedor pasivo* en los textos.
- **notificación del servicio** (*service notification*): la única notificación del locator, silenciosa, visible
  mientras el servicio de ubicación funciona y que vuelve si se descarta. Evitar *aviso*, *alerta*.
- **fix one-shot** (*one-shot fix*): petición de un único fix al locator, con tiempo límite; produce un reporte.
  Evitar *fix puntual*, *locate*. No es el rastreo continuo.
- **tiempo límite** (*time limit*): lo que dura como máximo un fix one-shot, alternativa incluida: 30 s, medidos con el
  reloj. Evitar *timeout* en los textos, *plazo*.
- **fuente de alta precisión** (*high-accuracy source*): la parte de la fuente de ubicación que da un fix fresco y fino.
  Evitar *GPS* a secas.
- **alternativa** (*fallback*): lo que usa el fix one-shot cuando la fuente de alta precisión no responde a tiempo: la
  última posición conocida de hasta 2 minutos o, si no, la ubicación por red.
- **última posición conocida** (*last known location*): la posición que Android ya tiene guardada en el device, sin
  pedir una nueva. No es la **última posición** del mapa ni la caché del último fix.
- **ubicación por red** (*network location*): posición obtenida de WiFi/celdas, con `prov` `network`.
- **reporte** (*report*): resultado de un fix one-shot: como mucho un fix y siempre una muestra. No es una muestra.
- **caché del último fix** (*last-fix cache*): el fichero `last.json` en el almacenamiento privado del locator, con el
  último fix (`lat`, `lon`, `acc`, `ts`, `prov`) o `{ "error": "no_fix" }`; el agente lo lee con root. Evitar
  *last fix* a secas.
- **reloj** (*clock*): de donde el locator toma la hora; sustituible en los tests para no esperar tiempo real.
- **atalaya-agent** (*agente*, *agent*): proceso root (módulo Magisk). Ejecutor privilegiado (`pm`, `dumpsys`
  root, systemize), persistencia (mantiene vivo el locator) y escucha del botón lateral (SOS).
- **atalaya-server** (*server*): servidor Rust (Axum) + SQLite. Recibe telemetría, persiste, sirve el
  mapa y gestiona la cola de comandos y el fan-out del SOS.

## Datos
- **fix**: una lectura de ubicación. Campos: `lat`, `lon`, `acc`, `ts`, `prov`.
- **acc**: precisión horizontal estimada en metros (radio al 68 % de confianza).
- **prov**: proveedor del fix (`gps` / `fused` / `network`).
- **telemetría** (*telemetry*): estado del device (batería, red/cobertura, uso/inventario de apps, integridad,
  pantalla). **Estado, no contenido privado.**
- **muestra** (*sample*): lectura de estado del device en un instante (batería y red), con su ID de cliente y su
  `ts`. Evitar: *lectura de telemetría*, *reporte*.
- **ID de cliente** (*client ID*, campo `id`): identificador que el device genera para cada fix y cada muestra; el
  server lo usa para no guardar dos veces un reenvío. Evitar: *ID de mensaje*, *clave de idempotencia*.
- **lote** (*batch*): cuerpo de un `POST /telemetry/{device}` con varios fixes y muestras. Evitar: *paquete*,
  *bulk*.
- **retención** (*retention*): tiempo que el server conserva un fix o una muestra, contado desde su `ts`; por defecto
  168 horas (7 días). Evitar: *caducidad*, *TTL*, *expiración*.
- **purga** (*purge*): borrado, por el server, de los fixes y las muestras que superan la retención y, desde #157, de
  las ráfagas que superan la retención de las ráfagas, con sus archivos. Evitar: *limpieza*, *cleanup*, *GC*.
- **retención de las ráfagas** (*burst retention*): tiempo que el server conserva una ráfaga y sus archivos, contado
  desde el `ts` de la ráfaga; fijo, 30 días, independiente de `ATALAYA_RETENTION_HOURS`. Evitar *caducidad de
  capturas*, *TTL*.
- **track / traza**: secuencia ordenada de fixes que dibuja el recorrido.
- **estado del device** (*device status*): último contacto y última muestra (batería y red) de un device, como los
  muestra el panel junto al mapa. El último contacto se guarda aparte de los fixes. Evitar *salud*, *health*,
  *heartbeat* (que es una señal del device, no lo que muestra el panel).
- **última vez visto**: `últimoContacto`, cuándo se supo por última vez del device.
- **última posición**: el fix con el `ts` más alto del día seleccionado en el mapa. No es el último
  contacto. Evitar *posición actual*, *último fix* a secas.
- **parada** (*stop*, del mapa): secuencia de fixes consecutivos de un día a 100 m o menos del **fix de partida** (su
  primer fix) que abarca más de 10 min; el mapa la marca «parado de HH:MM a HH:MM». La calcula el server. No es el
  punto de parada del locator ni el estado quieto. Evitar *estancia*, *visita*.
- **día** (del mapa): día del calendario en la zona horaria del navegador, de 00:00 a 00:00 local.
  Evitar *fecha UTC*, *jornada*.

## Panel
- **panel**: listener del server para la interfaz web, tras login interactivo en el edge. Evitar
  *dashboard*, *admin*.
- **persona del panel**: quien usa el panel en un navegador. Evitar *usuario*, *admin*.
- **mapa** (*map*): página del panel de un device con su última posición y su traza del día
  seleccionado. Evitar *vista*, *dashboard*.
- **consulta periódica** (*periodic poll*): petición que el mapa hace sola cada 30 s, con hoy seleccionado y la
  pestaña visible, de los fixes posteriores a la última posición mostrada. Evitar *refresco* (eso es forzar
  actualización), *polling*, *auto-refresh*.
- **listado de devices** (*device list*): página raíz del panel con los devices dados de alta; cada uno abre su
  mapa. Evitar *inicio*, *home*, *dashboard*.

## Identidad y acceso
- **operador** (*operator*): la persona que administra el server y despliega el device. Evitar
  *admin*, *usuario*.
- **huella** (*fingerprint*): SHA-256 del certificado de cliente del device, 64 caracteres hex en
  minúsculas; identifica al device (ADR 0003). No es un secreto. Evitar *token*, *clave*, *hash*.
- **alta** (*enrolment*): registro manual de un device en el server con id, nombre y huella, por línea
  de comandos. Evitar *registro*, *signup*, *provisioning*.
- **id del device** (*device id*): identificador del device en el alta y en las rutas del device API (`{device}`); el
  locator lo genera una vez como `<uuid>-<nombre del aparato normalizado>`. No es la huella ni el nombre del alta.
  Evitar *device name*, *serial*.
- **revocar** (*revoke*): dejar un device sin huella; sus peticiones se rechazan hasta asignarle otra.
- **momento del alta** (*enrolled at*): hora del server en que `device add` creó el device. Evitar *fecha de registro*.
- **suprimir** / **supresión** (*delete device*): borrar desde el panel un device y todos sus datos (alta, huella, fixes,
  muestras, comandos); su huella se rechaza después como la de un device sin alta. No es revocar (que conserva el
  alta) ni la purga (que solo borra fixes y muestras antiguos). Evitar *eliminar*, *dar de baja*, *borrar* a secas.
- **suprimible** (*deletable*): device cuyo último contacto o, si nunca contactó, momento del alta tiene más de 7 días.
  Evitar *inactivo*, *caducado*.
- **marcación fija** (*FDN*, *Fixed Dialing Numbers*): función de la SIM que limita las llamadas y los SMS salientes a
  una lista de números guardada en ella; se activa a mano en el device con el PIN2 y Atalaya no la gestiona. Evitar
  *lista blanca*, *whitelist*, *bloqueo de llamadas*.
- **device API**: listener del server para el device, tras mTLS en el edge; el único donde se confía
  en la cabecera de huella.
- **panel**: listener del server para la interfaz web, tras login interactivo. Evitar *dashboard*,
  *admin*.

## Protocolo
- **comando** (*command*): orden del server al device (p. ej. `REQUEST_LOCATION`, `pm disable-user`).
- **ack**: confirmación del device de que recibió o completó un comando.
- **estado del comando** (*command status*): `pending` (pendiente, aún no entregado), `sent` (enviado
  al device, sin ack), `ok` o `error` (según el ack). Evitar *queued*, *delivered*, *entregado*,
  *done*, *failed*.
- **forzar actualización** (*refresh*): petición desde el panel de un fix fresco; crea un comando
  `REQUEST_LOCATION` pendiente, o devuelve el que ya lo está. Evitar *refresco*, *ping*, *locate*.
- **cola offline**: fixes y muestras de los reportes, guardados de forma persistente en el locator hasta que el server
  confirma el lote que los lleva (store-and-forward, con IDs de cliente para no duplicar). Evitar *buffer*, *outbox*.
- **confirmación del lote** (*batch confirmation*): respuesta `200` del server a un lote, con los ID de cliente
  recibidos; el locator borra de la cola solo lo que incluye. **Confirmación perdida**: el server guardó el lote pero
  la respuesta no llegó al locator. Evitar *ack* (eso es de los comandos).
- **descarte** (*drop*): el locator quita de su cola offline, sin enviarlo, lo que supera 7 días o el tamaño máximo,
  lo más antiguo primero. Evitar *purga* (eso es del server).
- **elemento** (de la cola offline): un fix o una muestra; el tamaño máximo de la cola se cuenta en elementos. Evitar
  *entrada*, *mensaje*.
- **heartbeat**: señal ligera periódica para saber que el device sigue vivo.
- **conexión de comandos** (*command connection*): WebSocket que el device abre en `/ws/{device}` del
  device API; por él recibe sus comandos y puede enviar acks. Un device conectado es uno con esta
  conexión abierta. Evitar *socket*, *canal push*, *sesión*.
- **franja de bloqueo** (*lock schedule*, `LockSchedule`): periodo semanal (días en que empieza, inicio, fin,
  habilitada) en que el device debe estar bloqueado; puede cruzar la medianoche. Las de un device se sustituyen en
  bloque. Evitar *horario*, *regla*, *ventana*.
- **estado de bloqueo** (*lock state*, `LockState`): `NORMAL` o `LOCKED` de un device según el último ack `ok` de un
  `LOCK`/`UNLOCK`, con su origen (`SCHEDULE` o `MANUAL`) y desde cuándo. Es lo confirmado por el device, no lo que el
  server querría. Evitar *estado deseado* para esto, *modo bloqueo*.
- **bloqueo manual** (*manual lock*): `LOCK`/`UNLOCK` con `reason: manual`, pedido por la persona del panel; su
  **orden manual** queda **en vigor** y manda sobre las franjas hasta el siguiente cambio de franja o `PUT` de franjas.
  Evitar *bloqueo forzado*, *override*.
- **estado deseado** (*desired lock state*, campo `desired`): `NORMAL` o `LOCKED` que el server quiere ahora para un
  device: el de la orden manual en vigor o, si no la hay, `LOCKED` si una franja habilitada cubre el instante. El server
  crea un `LOCK`/`UNLOCK` cuando cambia. No es el estado de bloqueo. Evitar *estado objetivo*, *target*.
- **cambio de franja** (*schedule boundary*): instante en que empieza o acaba una franja habilitada de un device.
  Evitar *transición*, *borde*, *cambio de horario* (eso es el horario de verano).
- **zona de las franjas** (*lock time zone*, `ATALAYA_TIMEZONE`): zona horaria IANA del server, igual para todos los
  devices (`Europe/Madrid` por defecto), en la que se leen `start` y `end`. Evitar *zona del device*.
- **kiosko de reloj** (*clock kiosk*): pantalla completa del locator, solo con hora, fecha y batería, visible mientras
  el **estado del kiosko** (`LOCKED`/`NORMAL`, lo que decide el locator) es `LOCKED`. No es el estado de bloqueo del
  server. Evitar *pantalla de bloqueo* (esa es la de Android), *lockscreen*, *modo kiosko* a secas.
- **refuerzo del kiosko** (*kiosk hardening*): lo que el agente aplica con root mientras el estado del kiosko es
  `LOCKED` (kiosko como pantalla de inicio, barra de estado y ajustes rápidos desactivados, apps suspendidas salvo la
  **lista mínima**, kiosko de vuelta al frente) y deshace por completo al pasar a `NORMAL`. Evitar *modo kiosko*,
  *pinning*, *bloqueo del agente*.
- **lista mínima** (*minimal allow list*): paquetes que el refuerzo del kiosko nunca suspende: marcador de emergencia,
  reloj, app de teléfono y locator. No es la lista blanca de llamadas. Evitar *whitelist*.
- **pantalla de llamada** (*call screen*): pantalla de la app de teléfono de una llamada entrante o en curso; la única
  de esa app permitida al frente con el refuerzo del kiosko (no el marcador normal). Evitar *in-call UI*, *marcador*.
- **franjas guardadas** (*saved lock schedules*): copia en el locator del último conjunto de franjas obtenido del
  server; las aplica sin red en la hora local del device (ADR 0007). Evitar *caché de franjas*.
- **orden en vigor** (en el locator): el último `LOCK`/`UNLOCK` recibido, sea cual sea su `reason`, que manda sobre las
  franjas guardadas hasta el siguiente cambio de franja local o hasta que cambian las franjas. Evitar *override*.
- **último comando de bloqueo** (*last lock command*, campo `last_command`): el `LOCK`/`UNLOCK` más reciente de un
  device (por `created_at` y `id`), con su estado y, si tiene ack, `acked_at`. Evitar *último ack*, *último comando* a
  secas.
- **estado de la política** (*policy status*): en la página «Bloqueo», «aplicada» si el estado de bloqueo es el
  deseado, «no aplicada» si no lo es y el último comando de bloqueo tiene ack `error`, «pendiente» en otro caso. Evitar
  *sincronizado*, *en curso*.
- **anular** (un comando): quitar un `LOCK`/`UNLOCK` en `pending` al crearse uno del tipo contrario; deja de existir y
  no se entrega nunca. Evitar *cancelar*, *sustituir*.
- **fix nuevo**: en el mapa, un fix que el server recibe después de pulsar «Actualizar ahora».
  Evitar *último fix*.

## SOS
- **SOS**: flujo de alarma disparado por el botón físico del device, que reporta la ubicación y avisa
  al grupo configurado.
- **activación**: patrón del botón que lanza el SOS (por defecto 3 pulsaciones rápidas en ~2 s).
- **fan-out**: reparto del aviso de SOS desde el server (Telegram, llamada, email…).
- **cascada**: llamada telefónica secuencial a los contactos (1 → si no contesta, 2 → …).
- **captura del entorno**: foto(s) silenciosas (trasera + frontal) y audio opcional al disparar el SOS.

## Modo antirrobo
- **modo antirrobo**: estado temporal de un device, activado ante un robo o un peligro, con rastreo
  de alta frecuencia (un punto del rastreo cada 30 s) y ráfagas de captura. Dura como máximo 1 hora por activación
  o renovación. Evitar *modo pánico*, *modo espía*.
- **rastreo de alta frecuencia** (*high-frequency tracking*): modo del rastreo continuo mientras el locator conoce
  una activación vigente del modo antirrobo (estado `active` `true` y `ends_at` posterior a su reloj) y la batería no
  está por debajo del 5 % sin cargar: un punto del rastreo de alta precisión cada 30 s, quieto o en movimiento;
  termina al saberse inactivo o al llegar `ends_at`. No cambia la notificación del servicio. No es la alta precisión en
  movimiento. Evitar *modo GPS*, *boost*, *modo antirrobo* a secas (eso es el estado del server).
- **estado conocido del modo antirrobo** (*known anti-theft state*): la última respuesta `200` válida de
  `GET /anti-theft-status/{device}` (`active`, `ends_at`) que el locator guarda de forma persistente y usa también sin
  red y tras un reinicio. Evitar *caché del modo*, *estado guardado* a secas.
- **`ANTI_THEFT_CHANGED`**: comando que avisa al device de que su estado del modo antirrobo cambió (al activar, renovar
  o desactivar; nunca al expirar); no lleva el estado, el device lo consulta. Evitar *push del modo*.
- **ráfaga**: una captura puntual del modo antirrobo: foto frontal, foto trasera y 30 s de audio. Se
  repite cada intervalo configurado del device (por defecto 5 min).
- **ID de la ráfaga** (*burst ID*, campo `id`): identificador que el device genera para cada ráfaga; con él la
  registra y le sube los archivos, y repetir una petición no duplica nada. Evitar *ID de captura*.
- **archivo de la ráfaga** (*burst file*): cada uno de los tres de una ráfaga, `front_photo` (foto frontal),
  `back_photo` (foto trasera) y `audio`; llegan después del registro de la ráfaga, cada uno en su petición. Evitar
  *adjunto*, *media*.
- **página de capturas** (*captures page*): página del panel de un device (`/anti-theft-captures/{device}`, título
  «Capturas») con todas sus ráfagas registradas, de la más reciente a la más antigua, con fecha, hora, ubicación, fotos
  y audio (#156). No es el historial del modo (por activación, con selección y descarga). Evitar *galería*, *media*.
- **renovación**: acción explícita que da al modo antirrobo otra hora desde ese momento; sin límite
  de renovaciones, cada una registrada y avisada.
- **activación del modo antirrobo** (*anti-theft activation*): periodo del modo antirrobo de un device, desde que se
  activa hasta que se cierra por desactivación o expiración; siempre tiene fin. No es la **activación** del SOS (el
  patrón del botón). Evitar *sesión*, *alarma*.
- **fin** (de una activación del modo antirrobo, *end*, campo `ends_at`): instante en que expira si no se renueva, 1
  hora después de la activación o de la última renovación. Evitar *caducidad*, *timeout*, *TTL*.
- **vigente** (*active*): activación del modo antirrobo no cerrada cuyo fin aún no ha llegado; como mucho una por
  device. Evitar *abierta*, *en curso*.
- **desactivación** (*deactivation*): cierre de una activación vigente pedido desde el panel (`DEACTIVATED`); el
  device no desactiva hasta #140. No es la expiración. Evitar *cancelar*, *parar*.
- **botón del modo antirrobo** (*anti-theft button*): botón de la pantalla de estado del locator que activa el modo
  antirrobo del device (#150); sus eventos son de `device`. No desactiva. Evitar *botón de pánico* (eso es el SOS),
  *interruptor*.
- **expiración** (*expiry*): cierre automático por el server de una activación al llegar su fin sin renovar
  (`EXPIRED`). Evitar *caducidad*, *timeout*, *desactivación automática* en el código.
- **evento del modo** (*anti-theft event*): paso registrado de una activación (`ACTIVATED`, `RENEWED`, `DEACTIVATED`,
  `EXPIRED`) con quién (`panel`, `device` solo en `ACTIVATED` desde #150, o `server`) y cuándo. Evitar *log*, *auditoría*.
- **números de aviso** (*alert numbers*): hasta 5 teléfonos españoles o franceses por device, cada uno con nombre,
  guardados en E.164 y en orden, que la persona del panel configura en la página del modo antirrobo; reciben un SMS con
  la ubicación y una llamada en cada evento del modo. El locator guarda una copia para avisar sin datos. Evitar
  *contactos de emergencia*, *destinatarios* (eso es de un evento).
- **aviso del modo antirrobo** (*anti-theft alert*): el SMS con la última ubicación a todos los números de aviso y,
  después, la ronda de llamadas, que el locator hace por cada evento del modo (también `EXPIRED`); no se puede
  suprimir (ADR 0008). No es la notificación del servicio. Evitar *alerta*, *notificación*.
- **destinatarios** (de un evento del modo, *recipients*): los números de aviso guardados en el server cuando registra
  el evento; un evento con la lista vacía no tiene destinatarios. Evitar *números de aviso* para esto.
- **ronda de llamadas** (*call round*): las llamadas de un aviso del modo antirrobo, una por número en el orden de la
  lista, contesten o no, cada una colgada a los 30 s desde que empieza a marcar. No es la cascada del SOS.
- **resultado del aviso** (*alert result*): por destinatario, el estado del SMS (`pending`, `sent` = la red lo aceptó,
  `failed` con motivo, `not_sent_offline`) y de la llamada (`pending`, `done` = el device llamó, `failed`,
  `not_sent_offline`). Evitar *entregado*, *contestada*.
- **sin datos** (del device, *offline*): el locator no puede hablar con el server; al volver avisa solo el evento más
  reciente que se perdió y marca los demás «no enviado: móvil sin datos». Evitar *desconectado* (eso es la conexión de
  comandos).
- **página del modo antirrobo**: página del panel de un device (`/anti-theft-mode/{device}`) con activar, renovar y
  desactivar, el estado y el fin, los números de aviso y el resultado de los avisos de la activación más reciente.
  Evitar *panel antirrobo*, *ajustes de aviso*.
- **`RELOAD_ANTI_THEFT`**: comando que avisa al device de que cambiaron sus números de aviso o sus avisos pendientes;
  no lleva datos, el device consulta. No es `ANTI_THEFT_CHANGED`, que mueve el rastreo de alta frecuencia (#146). Evitar *push de avisos*.
- **alarma** (del modo antirrobo, *alarm*): la sirena a todo volumen que la persona del panel hace sonar en el device
  con una activación vigente, y cada petición que crea una orden nueva; dura 15 min desde que empieza a sonar. No es el
  SOS ni la activación del modo. Evitar *sirena* en el código, *alerta*, *aviso* (eso es el SMS y la llamada).
- **estado de la alarma** (*alarm status*): `pending` (pendiente, sin confirmar por el device), `ringing` (sonando,
  ack `ok`), `stopped` (parada, con motivo) o `error` (ack `error` al hacerla sonar). Es lo que confirma el device, no
  lo que el server supone. No es el estado del comando.
- **motivo de parada** (*stop reason*): `panel`, `timeout` (a los 15 min), `pin`, `mode_ended` (fin del modo) o
  `expired_undelivered` (caducada sin entregar). Evitar *causa*, *resultado*.
- **caducidad de la orden** (de la alarma): una `SOUND_ALARM` no entregada a los 15 min de pedirla ya no se entrega y la
  alarma queda caducada sin entregar. No es la expiración del modo ni la retención. Evitar *timeout*, *TTL*.
- **`SOUND_ALARM`** / **`STOP_ALARM`**: comandos de hacer sonar y parar la alarma, con su `alarm_id`. Evitar *ring*,
  *siren*.
- **información del device** (*device info*): batería, red, operador, SIM (insertada, ICCID, número) e IMEI que el
  device da al responder una petición de información; cada dato que no da es «no disponible». No es el estado del
  device (último contacto y muestra) ni una muestra. Evitar *ficha*, *lectura* (eso es de la fuente de ubicación),
  *telemetría* a secas.
- **petición de información** (*device info request*): orden del server al device de que le dé su información, creada
  al activarse el modo antirrobo (`server`) o con «Pedir información» (`panel`); `pending` hasta que el device responde
  (`answered`) o confirma su comando con ack `error` (`error`); nunca caduca y no se duplica mientras hay una
  pendiente. No es el estado del comando. Evitar *solicitud*, *consulta*.
- **respuesta de información** (*device info reply*): lo que el device envía al responder una petición de información,
  guardado con la hora en que el server lo recibe y la activación vigente en ese momento, o ninguna (historial general
  del device). Evitar *lectura*, *informe* (eso es de la alarma).
- **`REQUEST_DEVICE_INFO`**: comando de la petición de información, con su `request_id`. Evitar *GET_INFO*.
- **historial general** (del device): las respuestas de información recibidas sin activación vigente del modo
  antirrobo (`activation_id` `null`). No es el historial del modo.
- **historial del modo**: registro en el panel de cada activación (quién, cuándo, cuánto duró y qué
  se capturó), del que se seleccionan capturas para descargarlas en un fichero (p. ej. para una denuncia).

## Políticas de uso
- **número E.164** (*E.164 number*): `+` y de 2 a 15 dígitos, el primero distinto de `0`, sin espacios ni signos
  (p. ej. `+15555550101`). Evitar *teléfono normalizado*, *MSISDN*.
- **foto de la agenda** (*contact snapshot*): la lista de contactos del device (solo nombre y número E.164 de cada
  uno) que el server guarda; cada envío la reemplaza entera. Evitar *copia de la agenda*, *backup de contactos*,
  *libreta*.
- **agenda** (*contacts*): los contactos de Android del device, de todas sus cuentas. No es la foto de la agenda (lo
  que guarda el server). Evitar *libreta*, *directorio*.
- **sincronización de la agenda** (*contact sync*): envío de la foto de la agenda por el locator con
  `POST /contacts/{device}/sync`, al arrancar, tras un cambio de la agenda y cada 24 horas. Evitar *backup*, *subida
  de contactos*, *exportar*.
- **entrada** (de la foto de la agenda): un par nombre y número E.164; un contacto con varios números da una entrada por
  número. No es un elemento de la cola offline.
- **política de llamadas** (*call policy*): qué números puede llamar o le pueden llamar un device; tiene un modo,
  unos números permitidos y una región por defecto. La fija la persona del panel; la aplica el device. Evitar
  *bloqueo de llamadas*, *filtro*, *lista blanca*.
- **modo** (de la política de llamadas): `OFF` (sin restricción), `ALL_CONTACTS` (solo la agenda, que el locator lee en el device:
  la agenda del device, de la que la foto de la agenda es la copia en el server) o
  `EXPLICIT_LIST` (solo los números permitidos). No es el modo antirrobo ni el rastreo reducido.
- **números permitidos** (*allowed numbers*, campo `allowed_numbers`): lista de números E.164 de la política de
  llamadas que cuenta en el modo `EXPLICIT_LIST`. Evitar *lista blanca*, *whitelist*.
- **región por defecto** (*default region*, campo `default_region`): código de país de dos letras (por defecto `ES`)
  con el que el device normaliza a E.164 los números sin prefijo. Evitar *país*, *locale*.
- **política por defecto**: la de un device sin política guardada: `OFF`, sin números permitidos, región `ES`.
- **política guardada** (*saved call policy*): copia en el locator de la última política de llamadas obtenida del
  server con `200`; con ella decide las llamadas sin red. Sin ella, la política por defecto. Evitar *caché de política*.
- **agenda del device** (*device contacts*): los contactos de Android en el device, con todos sus números; en
  `ALL_CONTACTS` el locator decide con ella, no con la foto de la agenda del server. Evitar *libreta*, *contactos* a
  secas.
- **número permitido** (en el locator): número de una llamada que, normalizado a E.164 con la región por defecto,
  coincide con uno de los números permitidos (`EXPLICIT_LIST`) o de la agenda del device (`ALL_CONTACTS`).
- **número oculto** (*hidden number*): llamada entrante sin número de llamante (oculto, privado, desconocido,
  restringido); se rechaza con la restricción activa (modo distinto de `OFF`). Evitar *anónimo*.
- **número de emergencia**: el que Android reconoce como de emergencia para la SIM y el país (p. ej. `112`); la
  política de llamadas nunca lo corta. Evitar *número de urgencias*.
- **ventana de devolución de emergencia** (*emergency return window*): las 2 horas desde que se marca una llamada
  saliente a un número de emergencia, en las que el locator no rechaza ninguna entrante; otra llamada de emergencia la
  reinicia y se conserva tras reiniciar guardando solo su hora de fin. Evitar *periodo de gracia*, *callback window*.
- **rol de filtrado de llamadas** (*call-screening role*): el rol de Android `android.app.role.CALL_SCREENING` del
  usuario `0`, que una sola app tiene a la vez; sin él el locator no corta ni rechaza llamadas, y el agente se lo
  vuelve a asignar. Evitar *permiso de llamadas*, *rol de llamadas* a secas.
- **`UPDATE_CALL_POLICY`**: comando que avisa al device de que su política de llamadas cambió; no lleva la
  política, el device la consulta. Evitar *push de política*.
- **estado de aplicación** (de la política de llamadas, campo `state`): según el `UPDATE_CALL_POLICY` más reciente del
  device, `APPLIED` (aplicada, en `ok`), `PENDING` (pendiente, en `pending` o `sent`), `ERROR` (error al aplicar) o
  `NONE` (sin cambios enviados, ningún `UPDATE_CALL_POLICY`). No es el estado de bloqueo. Evitar *sincronizada*,
  *estado de la política* a secas.
- **último ack de la política** (campo `last_ack`): resultado (`ok`/`error`) y hora del server del ack más reciente de
  un `UPDATE_CALL_POLICY` del device. Evitar *última confirmación*.
- **última sincronización de la agenda** (campo `synced_at`): hora del server del último envío aceptado de la foto de
  la agenda. No es el último contacto. Evitar *último backup*, *última copia*.
- **página de la política de llamadas**: página del panel de un device, enlazada desde su mapa, donde la persona del
  panel elige el modo, marca contactos o escribe números permitidos y fija la región por defecto. Marcar un contacto
  permite su número, no cambia la agenda. Evitar *whitelist*, *ajustes de llamadas*.

## Factoría
- **task**: tipo reutilizable de trabajo de la factoría (p. ej. revisión o implementación).
- **trigger**: evento que inicia un run.
- **run**: una ejecución de una task en un runner desechable.
- **runner**: máquina desechable que ejecuta un run.
- **ticket tracker**: GitHub Issues, la interfaz humana de la factoría.
- **git host**: GitHub, donde viven ramas, pull requests y revisiones.
- **orchestrator**: GitHub Actions, que recibe los triggers e inicia los runs.
