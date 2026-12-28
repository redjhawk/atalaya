# Locator: rastreo de alta frecuencia en modo antirrobo

Origen: issue #146 (padre #122), con las respuestas del propietario del 2026-12-28. Se apoya en el ciclo del modo
antirrobo del server (`docs/specifications/anti-theft-mode/functional.md`, `FR-ANTITHEFT`, #145), que da al device su
estado en `GET /anti-theft-status/{device}` (FR-ANTITHEFT-017, FR-ANTITHEFT-018) y, desde este cambio, le avisa con el
comando `ANTI_THEFT_CHANGED` (FR-ANTITHEFT-032 a FR-ANTITHEFT-038); en el rastreo continuo (`FR-TRACKING`), la alta
precisión en movimiento (`FR-HIACC`), el rastreo reducido (`FR-LOWBATT`), el estado del rastreo (`FR-TRKSTATUS`, que
gana el valor `anti_theft`, FR-TRKSTATUS-022 a FR-TRKSTATUS-026) y la cola offline (`FR-OFFQUEUE`). Decisiones: ADR
0005 y ADR 0006. Cambio sensible (modo antirrobo, adyacente al SOS): requiere revisión humana.

Mientras dura el rastreo de alta frecuencia no se aplican FR-TRACKING-004 a FR-TRACKING-009, FR-TRACKING-025,
FR-TRACKING-026, FR-HIACC-001 a FR-HIACC-006 ni FR-LOWBATT-008 a FR-LOWBATT-015, salvo lo que diga esta especificación.
Corrige FR-HIACC-009 (sin Google Play services, el proveedor `gps` se usa en rastreo de alta frecuencia,
FR-ATTRACK-029) y FR-LOWBATT-007 en lo que toca a la entrada en rastreo reducido durante una activación conocida
(FR-ATTRACK-022).

## Propósito

Ante un robo o un peligro, la persona del panel activa el modo antirrobo y, mientras la activación es vigente, ve en el
mapa por dónde va el device con un punto preciso cada 30 s, esté quieto o en movimiento. Al desactivarse o expirar, el
locator vuelve solo al rastreo de siempre. Quien lleve el device no ve ningún cambio en la notificación del servicio.

## Actores

- **Persona del panel**: activa, renueva y desactiva el modo antirrobo (`FR-ANTITHEFT`) y ve los puntos y el estado del
  rastreo en el mapa.
- **Server**: guarda las activaciones, avisa al device con `ANTI_THEFT_CHANGED` y le da su estado (`active`,
  `ends_at`).
- **Locator**: obtiene y guarda el estado del modo antirrobo, cambia a rastreo de alta frecuencia mientras hay una
  activación conocida y vuelve al rastreo normal o reducido al terminar.
- **Persona del device**: sigue viendo la notificación del servicio, sin cambios.

## Alcance

- Consulta del estado del modo antirrobo al recibir `ANTI_THEFT_CHANGED`, al arrancar el servicio y al abrir la conexión
  de comandos, con su ack.
- Estado conocido guardado de forma persistente, también tras un reinicio o la muerte del proceso.
- Entrada, renovación y salida del rastreo de alta frecuencia según el estado conocido, su fin y la batería.
- Petición de ubicación del rastreo de alta frecuencia (con y sin Google Play services) y guardado de sus puntos.
- Envío de los puntos por la cola offline y su aparición en el mapa del panel.
- Estado del rastreo `anti_theft` en las muestras del locator.
- Tests de JVM y documentación en `apps/locator/README.md`.

## Exclusiones

- Ráfagas, capturas de foto o audio, avisos por SMS o llamada: otras issues de #122.
- Activación o desactivación desde el móvil: llega con #229 y #230.
- Consulta periódica del estado del modo antirrobo: solo se consulta en los momentos de FR-ATTRACK-025.
- Cambios en el ciclo del modo antirrobo del server (activar, renovar, desactivar, expirar, duración de 1 hora), salvo
  el comando de aviso de `FR-ANTITHEFT`.
- Cambios en el lote, el mapa o la consulta de fixes: los puntos del rastreo de alta frecuencia son fixes normales
  (`FR-TELEMETRY-BATCH`, `FR-MAP`, `FR-LIVEMAP`).
- Ajustar los 30 s o el umbral del 5 % desde un ajuste, una orden o el server.
- Cambios en el fix one-shot, «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root (`FR-ONESHOT`).
- Pantalla de estado del locator: no muestra el modo antirrobo.

## Definiciones

- **Estado conocido del modo antirrobo**: la última respuesta `200` válida de `GET /anti-theft-status/{device}` que
  obtuvo el locator (`active` y `ends_at`, hora del server en milisegundos desde la época Unix), guardada de forma
  persistente. Sin ninguna respuesta así, no hay estado conocido (equivale a `active` `false`).
- **Activación conocida**: estado conocido con `active` `true` cuyo `ends_at` es posterior a la hora del reloj del
  locator.
- **Rastreo de alta frecuencia**: modo del rastreo continuo mientras hay una activación conocida y la batería no está
  por debajo del 5 % sin cargar: un punto del rastreo de alta precisión cada 30 s, quieto o en movimiento.
- **Modo de batería**: rastreo normal o rastreo reducido según `FR-LOWBATT` (entra con menos de 15 % sin cargar, sale
  al cargar o con 20 % o más), evaluado siempre, también durante una activación conocida.
- **Alta precisión**: con Google Play services, `PRIORITY_HIGH_ACCURACY` (como en `FR-HIACC`).

## Entrada y salida

- **FR-ATTRACK-001**: Mientras el locator tiene una activación conocida y la batería no está por debajo del 5 % sin
  cargar (FR-ATTRACK-022), el rastreo continuo está en rastreo de alta frecuencia. Pasa a él en cuanto obtiene un
  estado con `active` `true` y un `ends_at` posterior a su reloj, sin esperar a ninguna lectura de ubicación ni a
  ningún cambio de actividad.
- **FR-ATTRACK-002**: Al llegar el reloj del locator al `ends_at` de la activación conocida sin haber obtenido otro
  estado, el locator sale del rastreo de alta frecuencia por sí solo, sin red y sin ninguna petición al server. En el
  instante exacto de `ends_at` ya no está en rastreo de alta frecuencia.
- **FR-ATTRACK-003**: Al obtener un estado con `active` `false`, el locator sale del rastreo de alta frecuencia en ese
  momento.
- **FR-ATTRACK-004**: Al obtener, con una activación conocida, un estado con `active` `true` y otro `ends_at`
  (renovación), el locator sigue en rastreo de alta frecuencia hasta el nuevo `ends_at`, sin interrumpir la petición:
  no la termina ni abre otra, y no se pierde ningún punto. Obtener el mismo `ends_at` otra vez tampoco la interrumpe.
- **FR-ATTRACK-005**: Un estado con `active` `true` y un `ends_at` igual o anterior al reloj del locator no hace entrar
  en rastreo de alta frecuencia (y, si estaba, sale).
- **FR-ATTRACK-006**: Si la consulta del estado falla (sin red, error de red, respuesta distinta de `200` o cuerpo que
  no tiene `active` booleano y `ends_at` entero o `null`), el estado conocido no cambia: el locator sigue en el modo en
  que estaba, y FR-ATTRACK-002 sigue aplicándose con el `ends_at` conocido.
- **FR-ATTRACK-007**: Al salir del rastreo de alta frecuencia, por FR-ATTRACK-002, FR-ATTRACK-003, FR-ATTRACK-005 o
  FR-ATTRACK-022, el rastreo sigue como al arrancar el servicio (FR-TRACKING-002): en movimiento, con la petición del
  modo de batería en que esté en ese momento (rastreo normal, FR-HIACC-001, o rastreo reducido, FR-LOWBATT-008) y la
  cuenta de la falta de movimiento empezando en ese momento. Nunca quedan dos peticiones activas del rastreo a la vez.

## Cómo se entera el locator

- **FR-ATTRACK-025**: El locator pide `GET /anti-theft-status/{device}` en estos momentos, y solo en ellos:
  1. al recibir un comando `ANTI_THEFT_CHANGED`, por la conexión de comandos o entre los pendientes de
     `GET /commands/{device}`, sin esperar;
  2. al arrancar el servicio de ubicación (orden del shell, arranque del device o reanudación tras morir el proceso);
  3. cada vez que abre la conexión de comandos, también al reconectar tras perder la red.
  No hay consulta periódica. Una consulta que falla no se reintenta por sí sola: la siguiente es la del próximo de esos
  momentos.
- **FR-ATTRACK-026**: Tras la consulta de un `ANTI_THEFT_CHANGED`, el locator responde con un ack del `id` del comando:
  `ok` si obtuvo un estado válido con `200` (y ya lo aplicó), `error` si la consulta falló (FR-ATTRACK-006). El ack va
  por la conexión de comandos o, si no está abierta, por HTTP, como los demás comandos. Un `ANTI_THEFT_CHANGED`
  recibido otra vez con el mismo `id` no se consulta de nuevo: se responde con el mismo ack.
- **FR-ATTRACK-027**: Con el device conectado, red, el server respondiendo y la fuente de ubicación dando una lectura
  en cuanto se abre la petición, el primer punto del rastreo de alta frecuencia llega al server como mucho 60 s después
  de que la persona del panel active el modo antirrobo, según el reloj. Para ello el locator intenta enviar la cola en
  el momento de guardar cada punto del rastreo de alta frecuencia (FR-TRACKING-014).
- **FR-ATTRACK-028**: El estado conocido sobrevive a la muerte del proceso y al reinicio del device. Al arrancar el
  servicio de ubicación con una activación conocida guardada (su `ends_at` posterior al reloj), el rastreo empieza en
  rastreo de alta frecuencia (o en rastreo reducido si se cumple FR-ATTRACK-022) sin esperar la respuesta del server y
  también sin red; sigue hasta ese `ends_at` (FR-ATTRACK-002) o hasta obtener otro estado, y entonces se ajusta a él
  (FR-ATTRACK-003, FR-ATTRACK-004). Con un estado guardado vencido o `active` `false`, arranca como siempre
  (FR-TRACKING-002, FR-LOWBATT-004).

## Batería

- **FR-ATTRACK-022**: Con una activación conocida, si el nivel de batería es menor que 5 % y el device está sin
  cargar, el rastreo está en rastreo reducido (FR-LOWBATT-008 a FR-LOWBATT-015), no en rastreo de alta frecuencia. Con
  5 % o más, o cargando (con cualquier nivel), está en rastreo de alta frecuencia. Si el locator no puede leer el
  nivel o la carga, está en rastreo de alta frecuencia. Ejemplos con una activación conocida: 4 % sin cargar →
  reducido; 4 % cargando → alta frecuencia; 5 % sin cargar → alta frecuencia; 10 % sin cargar → alta frecuencia.
- **FR-ATTRACK-023**: El locator aplica FR-ATTRACK-022 cada vez que Android informa de un cambio del nivel de batería o
  de la carga, sin esperar a ninguna lectura de ubicación: la petición cambia como mucho 1 min después, según el reloj.
  Al volver a rastreo de alta frecuencia por la batería, la petición pasa a la de FR-ATTRACK-008; nunca quedan dos
  peticiones activas del rastreo a la vez.
- **FR-ATTRACK-024**: El modo de batería se sigue evaluando durante la activación conocida con las reglas de
  `FR-LOWBATT` (15 % y 20 %), y es el que decide el rastreo al salir del rastreo de alta frecuencia (FR-ATTRACK-007)
  y el texto de la notificación (FR-ATTRACK-015). Ejemplo: activación conocida con 12 % sin cargar → rastreo de alta
  frecuencia; al llegar `ends_at` con 12 % sin cargar → rastreo reducido.

## Petición y puntos

- **FR-ATTRACK-008**: En rastreo de alta frecuencia, con Google Play services, el locator mantiene una única petición de
  ubicación activa del rastreo, de alta precisión, con un intervalo de 30 s, sin distancia mínima (0 m) y sin esperar
  una ubicación precisa (`waitForAccurateLocation` desactivado). Sustituye a cualquier otra petición del rastreo: al
  entrar, la petición en movimiento o la del punto de parada termina antes o al abrir esta.
- **FR-ATTRACK-029**: En rastreo de alta frecuencia, sin Google Play services, la única petición de ubicación activa
  del rastreo va al proveedor `gps` de la plataforma (`LocationManager` con `GPS_PROVIDER`), con un intervalo de 30 s y
  distancia mínima 0 m, y cumple FR-ATTRACK-009 a FR-ATTRACK-011 igual que la de FR-ATTRACK-008. Es el único caso en
  que el rastreo usa el proveedor `gps`: fuera del rastreo de alta frecuencia (también en rastreo reducido por
  FR-ATTRACK-022) sigue FR-HIACC-009 y FR-LOWBATT-009. Al salir, la petición `gps` termina antes o al abrir la del modo
  siguiente.
- **FR-ATTRACK-009**: La petición del rastreo de alta frecuencia se mantiene esté el device quieto o en movimiento: un
  `STILL` del reconocimiento de actividad o 10 min sin moverse no la terminan, no se pide punto de parada y la falta de
  movimiento no se aplica. Un cambio de actividad tampoco la cambia.
- **FR-ATTRACK-010**: Cada lectura de esa petición se guarda como punto del rastreo (con las reglas de FR-TRACKING-012),
  aunque esté a menos de 50 m del punto anterior o en el mismo sitio. Con la fuente de ubicación dando lecturas cada
  30 s, 10 min en rastreo de alta frecuencia dejan al menos 19 puntos, también con el device quieto.
- **FR-ATTRACK-011**: Las lecturas pasivas siguen como en FR-TRACKING-011: se guardan si están a 50 m o más del último
  punto del rastreo. En rastreo de alta frecuencia una lectura pasiva no cambia la petición.
- **FR-ATTRACK-012**: Cada punto del rastreo de alta frecuencia entra en la cola offline como un fix sin muestra, con su
  ID de cliente (FR-TRACKING-013). Con red y el server confirmando con `200`, llega al server como mucho 1 min después de
  obtener su lectura (FR-TRACKING-014). Sin red, espera en la cola y se envía al volver la red, sin duplicados
  (FR-TRACKING-015), también los guardados tras un reinicio por FR-ATTRACK-028.
- **FR-ATTRACK-013**: En el panel, los puntos del rastreo de alta frecuencia aparecen en la traza del día del mapa, en
  la consulta de fixes por rango y en la consulta periódica del mapa de hoy, como cualquier otro fix (`FR-MAP`,
  `FR-LIVEMAP`), sin cambios en esas rutas.

## Estado del rastreo

- **FR-ATTRACK-030**: En rastreo de alta frecuencia, las muestras del locator traen el estado del rastreo `anti_theft`
  con la prioridad de FR-TRKSTATUS-010 (corregida por FR-TRKSTATUS-024): `no_permission` > `anti_theft` > `reduced` >
  `still`/`moving`. En rastreo reducido por FR-ATTRACK-022 traen `reduced`. Al entrar en rastreo de alta frecuencia y
  al salir de él (por cualquier motivo, también por la batería) el locator produce una muestra con el estado nuevo como
  mucho 1 min después (FR-TRKSTATUS-012), y al arrancar el servicio en rastreo de alta frecuencia (FR-ATTRACK-028) la
  muestra de FR-TRKSTATUS-013 trae `anti_theft`.

## Sin interruptor y sin delatar

- **FR-ATTRACK-014**: Solo el estado del modo antirrobo que da el server (y guarda el locator), su `ends_at` y la
  batería (FR-ATTRACK-022) deciden el rastreo de alta frecuencia: ninguna orden del shell, intent, ajuste, botón de la
  notificación ni acción de la pantalla de estado lo activa, lo desactiva ni lo fuerza. Ni el rastreo de alta
  frecuencia ni su salida apagan o pausan el rastreo continuo (ADR 0006).
- **FR-ATTRACK-015**: Durante el rastreo de alta frecuencia el servicio de ubicación sigue con su única notificación
  visible, silenciosa y que vuelve si se descarta (ADR 0005, FR-FGSERVICE-012 a FR-FGSERVICE-015): no hay modo oculto
  ni segunda notificación. La notificación no revela el modo antirrobo: su texto es siempre el del modo de batería
  (FR-ATTRACK-024): «Rastreo activo» en rastreo normal, «Rastreo reducido: batería baja» en rastreo reducido, y
  «Obteniendo la ubicación» durante un fix one-shot (FR-LOWBATT-016). Entrar o salir del rastreo de alta frecuencia no
  cambia nada de la notificación: ni el texto, ni el icono, ni el canal, ni sus acciones, y no la vuelve a publicar con
  sonido ni vibración.

## One-shot

- **FR-ATTRACK-016**: En rastreo de alta frecuencia, «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root
  hacen el mismo fix one-shot de siempre (`FR-ONESHOT`, FR-TRACKING-016). El fix del one-shot no se guarda además como
  punto del rastreo, el one-shot no cambia el modo y, durante y después de él, la petición del rastreo de alta
  frecuencia sigue.

## Logs y permisos

- **FR-ATTRACK-017**: Ningún log del locator contiene coordenadas (FR-TRACKING-018). Un log de la entrada o la salida
  del rastreo de alta frecuencia puede nombrar el modo, el motivo (activo, inactivo, fin alcanzado, batería) y el
  `ends_at`.
- **FR-ATTRACK-018**: El manifiesto no declara ningún permiso nuevo (FR-TRACKING-019).

## Tests de JVM

- **FR-ATTRACK-019**: Con fakes de la fuente de ubicación (con y sin Google Play services), del reconocimiento de
  actividad, de la batería, del reloj y del almacenamiento persistente del locator, y el servidor HTTP/WebSocket de
  prueba local respondiendo el estado del modo antirrobo y entregando comandos, sin device ni emulador y sin esperar
  tiempo real, los tests de JVM comprueban:
  1. con `active` `true` y un `ends_at` futuro, la petición del rastreo pasa a alta precisión con intervalo de 30 s,
     distancia mínima 0 y sin esperar una ubicación precisa, sin que llegue ninguna lectura (FR-ATTRACK-001,
     FR-ATTRACK-008);
  2. con el reconocimiento de actividad en `STILL` y lecturas cada 30 s en el mismo sitio, al avanzar el reloj 10 min
     hay al menos 19 puntos, cada uno entra en la cola y se envía con red, y la petición sigue abierta sin punto de
     parada (FR-ATTRACK-009, FR-ATTRACK-010, FR-ATTRACK-012);
  3. al avanzar el reloj hasta `ends_at` sin red, el rastreo vuelve a en movimiento con la petición de rastreo normal y
     no antes (FR-ATTRACK-002, FR-ATTRACK-007);
  4. con `active` `false`, el rastreo vuelve en ese momento (FR-ATTRACK-003);
  5. un nuevo `ends_at` posterior mantiene la misma petición sin cerrarla ni abrir otra y aplaza la salida
     (FR-ATTRACK-004);
  6. un `ends_at` ya pasado, un `401`, un error de red y un cuerpo inválido no hacen entrar ni cambian el modo
     (FR-ATTRACK-005, FR-ATTRACK-006);
  7. en ninguna entrada o salida quedan dos peticiones activas del rastreo (FR-ATTRACK-007, FR-ATTRACK-008,
     FR-ATTRACK-023, FR-ATTRACK-029);
  8. un one-shot en rastreo de alta frecuencia no se guarda como punto y la petición sigue después (FR-ATTRACK-016);
  9. los puntos guardados no dejan coordenadas en los logs y el manifiesto no declara permisos nuevos
     (FR-ATTRACK-017, FR-ATTRACK-018);
  10. un `ANTI_THEFT_CHANGED` por la conexión de comandos y otro entre los pendientes de HTTP provocan cada uno una
      consulta del estado y un ack `ok`; con la consulta fallando, ack `error` y el modo no cambia; el mismo `id` otra
      vez no hace otra consulta (FR-ATTRACK-025, FR-ATTRACK-026);
  11. el arranque del servicio y cada apertura de la conexión de comandos hacen una consulta; sin ninguno de esos
      momentos, avanzar el reloj 1 hora no hace ninguna (FR-ATTRACK-025);
  12. con el server creando el comando y la fuente dando la lectura al abrirse la petición, el primer punto llega al
      servidor de prueba como mucho 60 s de reloj después (FR-ATTRACK-027);
  13. con una activación conocida guardada y un servicio nuevo arrancado sin red, el rastreo empieza en rastreo de alta
      frecuencia y sale al llegar `ends_at`; con red, se ajusta a la respuesta del server; con un estado guardado
      vencido arranca en rastreo normal (FR-ATTRACK-028);
  14. con una activación conocida: 4 % sin cargar → petición del rastreo reducido; 4 % cargando y 5 % sin cargar →
      petición de alta frecuencia; sin poder leer la batería → alta frecuencia; el cambio ocurre sin lectura de
      ubicación; con 12 % sin cargar, al llegar `ends_at` → rastreo reducido (FR-ATTRACK-022 a FR-ATTRACK-024);
  15. sin Google Play services, en rastreo de alta frecuencia la petición va al proveedor `gps` cada 30 s con 0 m, y
      fuera de él (también al 4 % sin cargar con activación) nunca al proveedor `gps` (FR-ATTRACK-029);
  16. al entrar y al salir del rastreo de alta frecuencia sale una muestra con `anti_theft` y con el estado siguiente,
      respectivamente; al 4 % sin cargar con activación la muestra trae `reduced`; sin permiso de ubicación,
      `no_permission` (FR-ATTRACK-030);
  17. la notificación no cambia al entrar ni al salir: «Rastreo activo» con batería normal, «Rastreo reducido: batería
      baja» con 12 % sin cargar (también durante el rastreo de alta frecuencia) (FR-ATTRACK-015).
- **FR-ATTRACK-020**: Las coordenadas, ids y horas de los tests y ejemplos son ficticias.

## Documentación

- **FR-ATTRACK-021**: `apps/locator/README.md` describe el rastreo de alta frecuencia: cómo se entera el locator
  (`ANTI_THEFT_CHANGED`, arranque del servicio, apertura de la conexión de comandos, sin consulta periódica), el estado
  conocido guardado y su uso sin red, cuándo entra y sale (estado del modo antirrobo, su `ends_at`, el 5 % de batería),
  la petición de alta precisión cada 30 s quieto o en movimiento (proveedor `gps` sin Google Play services), que cada
  lectura es un punto, el estado `anti_theft`, que la notificación no cambia, la vuelta al rastreo de siempre y que no
  tiene interruptor. Su lista de comprobación manual añade, en el device de referencia: activar el modo antirrobo desde
  el panel con el device sobre la mesa; en como mucho 60 s aparece un punto nuevo en el mapa de hoy y después uno cada
  30 s aproximadamente; el mapa muestra «Rastreo: antirrobo»; la notificación sigue diciendo «Rastreo activo»;
  `dumpsys location` muestra una petición de alta precisión del locator con intervalo de 30 s; desactivar desde el
  panel y, tras el punto de parada, `dumpsys location` vuelve a no mostrar peticiones activas del locator.

## Flujos

- **Activación con el device quieto**: la persona del panel activa el modo antirrobo; el server crea
  `ANTI_THEFT_CHANGED`, que llega por la conexión de comandos; el locator consulta el estado, obtiene `active` `true`,
  responde con ack `ok`, abre la petición de alta precisión cada 30 s y envía una muestra con `anti_theft`; cada
  lectura es un punto que llega al server y aparece en el mapa de hoy, el primero en como mucho 60 s.
- **Renovación**: la persona del panel renueva; el locator recibe el aviso, obtiene el nuevo `ends_at` y sigue sin
  cortes.
- **Desactivación**: la persona del panel desactiva; el locator recibe el aviso, obtiene `active` `false`, vuelve al
  rastreo de siempre, en movimiento, y envía una muestra con el estado nuevo.
- **Expiración sin red**: el device pierde la red; al llegar `ends_at` en su reloj, el locator vuelve solo al rastreo
  de siempre; los puntos de alta frecuencia y las muestras se envían al volver la red.
- **Reinicio durante una activación sin red**: el device se reinicia; el servicio arranca, encuentra la activación
  conocida guardada y sigue en rastreo de alta frecuencia hasta `ends_at`; al volver la red envía los puntos, consulta
  el estado al abrir la conexión de comandos y se ajusta a él.
- **Batería agotándose**: con una activación conocida, la batería baja al 4 % sin cargar; el rastreo pasa a rastreo
  reducido y la muestra trae `reduced`; al enchufar, vuelve el rastreo de alta frecuencia.

No hay pantallas, estados de carga ni mensajes de error nuevos en el locator; en el panel, el mapa muestra más puntos
mientras dura la activación y la línea «Rastreo: antirrobo» (FR-TRKSTATUS-025).

## Criterios de aceptación

1. Con una activación vigente conocida, el locator guarda y envía un punto de alta precisión cada 30 s aunque el
   reconocimiento de actividad diga `STILL` (FR-ATTRACK-001, FR-ATTRACK-008 a FR-ATTRACK-010, FR-ATTRACK-012).
2. Con el device conectado, el primer punto llega como mucho 60 s después de activar en el panel (FR-ATTRACK-025 a
   FR-ATTRACK-027).
3. Al desactivarse, o al llegar `ends_at` sin renovar (también sin red), vuelve la cadencia normal, en movimiento y
   con una sola petición activa (FR-ATTRACK-002, FR-ATTRACK-003, FR-ATTRACK-007).
4. Una renovación prolonga el rastreo de alta frecuencia sin cortar la petición (FR-ATTRACK-004).
5. Tras un reinicio o la muerte del proceso durante una activación, sin red, el rastreo de alta frecuencia sigue hasta
   `ends_at` (FR-ATTRACK-028).
6. Por debajo del 5 % sin cargar hay rastreo reducido; cargando o con 5 % o más, rastreo de alta frecuencia
   (FR-ATTRACK-022 a FR-ATTRACK-024).
7. Sin Google Play services, el rastreo de alta frecuencia usa el proveedor `gps` cada 30 s, y solo él
   (FR-ATTRACK-029).
8. Los puntos aparecen en el histórico y el mapa del panel, y el panel muestra «Rastreo: antirrobo» (FR-ATTRACK-013,
   FR-ATTRACK-030).
9. Nada en el device activa o desactiva el rastreo de alta frecuencia, y la notificación sigue visible y sin cambios
   (FR-ATTRACK-014, FR-ATTRACK-015).
10. Los tests de JVM de FR-ATTRACK-019 pasan sin device ni emulador, y el README describe el rastreo de alta frecuencia
    y su comprobación manual (FR-ATTRACK-021).
