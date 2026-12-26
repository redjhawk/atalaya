# Locator: rastreo de alta frecuencia en modo antirrobo

Origen: issue #146 (padre #122). Se apoya en el ciclo del modo antirrobo del server
(`docs/specifications/anti-theft-mode/functional.md`, `FR-ANTITHEFT`, #145), que ya da al device su estado en
`GET /anti-theft-status/{device}` (FR-ANTITHEFT-017, FR-ANTITHEFT-018), en el rastreo continuo (`FR-TRACKING`), la alta
precisión en movimiento (`FR-HIACC`), el rastreo reducido (`FR-LOWBATT`) y la cola offline (`FR-OFFQUEUE`). Decisiones:
ADR 0005 y ADR 0006. Cambio sensible (modo antirrobo, adyacente al SOS): requiere revisión humana.

Mientras dura el rastreo de alta frecuencia no se aplican FR-TRACKING-004 a FR-TRACKING-009, FR-TRACKING-025,
FR-TRACKING-026, FR-HIACC-001 a FR-HIACC-006 ni FR-LOWBATT-008 a FR-LOWBATT-015, salvo lo que diga esta especificación.

**Pendiente**: las preguntas de `docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/questions.md`
(cómo y con qué rapidez se entera el locator del estado, batería baja, notificación, estado del rastreo en el panel,
reinicio sin red y device sin Google Play services). Los requisitos de abajo no dependen de ellas.

## Propósito

Ante un robo o un peligro, la persona del panel activa el modo antirrobo y, mientras la activación es vigente, ve en el
mapa por dónde va el device con un punto preciso cada 30 s, esté quieto o en movimiento. Al desactivarse o expirar, el
locator vuelve solo al rastreo de siempre.

## Actores

- **Persona del panel**: activa, renueva y desactiva el modo antirrobo (`FR-ANTITHEFT`) y ve los puntos en el mapa.
- **Server**: guarda las activaciones y da al device su estado (`active`, `ends_at`).
- **Locator**: obtiene el estado del modo antirrobo, cambia a rastreo de alta frecuencia mientras hay una activación
  vigente y vuelve al rastreo normal o reducido al terminar.
- **Persona del device**: sigue viendo la notificación del servicio.

## Alcance

- Entrada, renovación y salida del rastreo de alta frecuencia según el estado del modo antirrobo y su fin.
- Petición de ubicación del rastreo de alta frecuencia y guardado de sus puntos.
- Envío de los puntos por la cola offline y su aparición en el mapa del panel.
- Tests de JVM y documentación en `apps/locator/README.md`.

## Exclusiones

- Ráfagas, capturas de foto o audio, avisos por SMS o llamada y activación desde el móvil: otras issues de #122.
- Cambios en el ciclo del modo antirrobo del server (activar, renovar, desactivar, expirar, duración de 1 hora).
- Cambios en el lote, el mapa o la consulta de fixes: los puntos del rastreo de alta frecuencia son fixes normales
  (`FR-TELEMETRY-BATCH`, `FR-MAP`, `FR-LIVEMAP`).
- Ajustar los 30 s desde un ajuste, una orden o el server.
- Cambios en el fix one-shot, «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root (`FR-ONESHOT`).
- Pantalla de estado del locator: no muestra el modo antirrobo.

## Definiciones

- **Estado conocido del modo antirrobo**: la última respuesta `200` de `GET /anti-theft-status/{device}` que obtuvo el
  locator (`active` y `ends_at`, hora del server en milisegundos desde la época Unix).
- **Activación conocida**: estado conocido con `active` `true` cuyo `ends_at` es posterior a la hora del reloj del
  locator.
- **Rastreo de alta frecuencia**: modo del rastreo continuo mientras hay una activación conocida: un punto del rastreo
  de alta precisión cada 30 s, quieto o en movimiento.
- **Alta precisión**: con Google Play services, `PRIORITY_HIGH_ACCURACY` (como en `FR-HIACC`).

## Entrada y salida

- **FR-ATTRACK-001**: Mientras el locator tiene una activación conocida, el rastreo continuo está en rastreo de alta
  frecuencia. Pasa a él en cuanto obtiene un estado con `active` `true` y un `ends_at` posterior a su reloj, sin esperar
  a ninguna lectura de ubicación ni a ningún cambio de actividad.
- **FR-ATTRACK-002**: Al llegar el reloj del locator al `ends_at` de la activación conocida sin haber obtenido otro
  estado, el locator sale del rastreo de alta frecuencia por sí solo, sin red y sin ninguna petición al server. En el
  instante exacto de `ends_at` ya no está en rastreo de alta frecuencia.
- **FR-ATTRACK-003**: Al obtener un estado con `active` `false`, el locator sale del rastreo de alta frecuencia en ese
  momento.
- **FR-ATTRACK-004**: Al obtener, con una activación conocida, un estado con `active` `true` y otro `ends_at`
  (renovación), el locator sigue en rastreo de alta frecuencia hasta el nuevo `ends_at`, sin interrumpir la petición:
  no la termina ni abre otra, y no se pierde ningún punto.
- **FR-ATTRACK-005**: Un estado con `active` `true` y un `ends_at` igual o anterior al reloj del locator no hace entrar
  en rastreo de alta frecuencia (y, si estaba, sale).
- **FR-ATTRACK-006**: Si la consulta del estado falla (sin red, error de red, respuesta distinta de `200` o cuerpo que
  no tiene `active` booleano y `ends_at` entero o `null`), el estado conocido no cambia: el locator sigue en el modo en
  que estaba, y FR-ATTRACK-002 sigue aplicándose con el `ends_at` conocido.
- **FR-ATTRACK-007**: Al salir del rastreo de alta frecuencia, por FR-ATTRACK-002, FR-ATTRACK-003 o FR-ATTRACK-005, el
  rastreo sigue como al arrancar el servicio (FR-TRACKING-002): en movimiento, con la petición del modo en que esté
  (rastreo normal, FR-HIACC-001, o rastreo reducido, FR-LOWBATT-008) y la cuenta de la falta de movimiento empezando en
  ese momento. Nunca quedan dos peticiones activas del rastreo a la vez.

## Petición y puntos

- **FR-ATTRACK-008**: En rastreo de alta frecuencia, con Google Play services, el locator mantiene una única petición de
  ubicación activa del rastreo, de alta precisión, con un intervalo de 30 s, sin distancia mínima (0 m) y sin esperar
  una ubicación precisa (`waitForAccurateLocation` desactivado). Sustituye a cualquier otra petición del rastreo: al
  entrar, la petición en movimiento o la del punto de parada termina antes o al abrir esta.
- **FR-ATTRACK-009**: La petición de FR-ATTRACK-008 se mantiene esté el device quieto o en movimiento: un `STILL` del
  reconocimiento de actividad o 10 min sin moverse no la terminan, no se pide punto de parada y la falta de movimiento
  no se aplica. Un cambio de actividad tampoco la cambia.
- **FR-ATTRACK-010**: Cada lectura de esa petición se guarda como punto del rastreo (con las reglas de FR-TRACKING-012),
  aunque esté a menos de 50 m del punto anterior o en el mismo sitio. Con la fuente de ubicación dando lecturas cada
  30 s, 10 min en rastreo de alta frecuencia dejan al menos 19 puntos, también con el device quieto.
- **FR-ATTRACK-011**: Las lecturas pasivas siguen como en FR-TRACKING-011: se guardan si están a 50 m o más del último
  punto del rastreo. En rastreo de alta frecuencia una lectura pasiva no cambia la petición.
- **FR-ATTRACK-012**: Cada punto del rastreo de alta frecuencia entra en la cola offline como un fix sin muestra, con su
  ID de cliente (FR-TRACKING-013). Con red y el server confirmando con `200`, llega al server como mucho 1 min después de
  obtener su lectura (FR-TRACKING-014). Sin red, espera en la cola y se envía al volver la red, sin duplicados
  (FR-TRACKING-015).
- **FR-ATTRACK-013**: En el panel, los puntos del rastreo de alta frecuencia aparecen en la traza del día del mapa, en
  la consulta de fixes por rango y en la consulta periódica del mapa de hoy, como cualquier otro fix (`FR-MAP`,
  `FR-LIVEMAP`), sin cambios en el server.

## Sin interruptor y visible

- **FR-ATTRACK-014**: Solo el estado del modo antirrobo que da el server y su `ends_at` deciden el rastreo de alta
  frecuencia: ninguna orden del shell, intent, ajuste, botón de la notificación ni acción de la pantalla de estado lo
  activa, lo desactiva ni lo fuerza. Ni el rastreo de alta frecuencia ni su salida apagan o pausan el rastreo continuo
  (ADR 0006).
- **FR-ATTRACK-015**: Durante el rastreo de alta frecuencia el servicio de ubicación sigue con su única notificación
  visible, silenciosa y que vuelve si se descarta (ADR 0005, FR-FGSERVICE-012 a FR-FGSERVICE-015): no hay modo oculto
  ni segunda notificación.

## One-shot

- **FR-ATTRACK-016**: En rastreo de alta frecuencia, «Actualizar ahora», `REQUEST_LOCATION` y la orden del shell root
  hacen el mismo fix one-shot de siempre (`FR-ONESHOT`, FR-TRACKING-016). El fix del one-shot no se guarda además como
  punto del rastreo, el one-shot no cambia el modo y, durante y después de él, la petición de FR-ATTRACK-008 sigue.

## Logs y permisos

- **FR-ATTRACK-017**: Ningún log del locator contiene coordenadas (FR-TRACKING-018). Un log de la entrada o la salida
  del rastreo de alta frecuencia puede nombrar el modo, el motivo (activo, inactivo, fin alcanzado) y el `ends_at`.
- **FR-ATTRACK-018**: El manifiesto no declara ningún permiso nuevo (FR-TRACKING-019).

## Tests de JVM

- **FR-ATTRACK-019**: Con fakes de la fuente de ubicación, del reconocimiento de actividad, de la batería y del reloj, y
  el servidor HTTP/WebSocket de prueba local respondiendo el estado del modo antirrobo, sin device ni emulador y sin
  esperar tiempo real, los tests de JVM comprueban:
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
  7. en ninguna entrada o salida quedan dos peticiones activas del rastreo (FR-ATTRACK-007, FR-ATTRACK-008);
  8. un one-shot en rastreo de alta frecuencia no se guarda como punto y la petición sigue después (FR-ATTRACK-016);
  9. los puntos guardados no dejan coordenadas en los logs y el manifiesto no declara permisos nuevos
     (FR-ATTRACK-017, FR-ATTRACK-018).
- **FR-ATTRACK-020**: Las coordenadas, ids y horas de los tests y ejemplos son ficticias.

## Documentación

- **FR-ATTRACK-021**: `apps/locator/README.md` describe el rastreo de alta frecuencia: cuándo entra y sale (estado del
  modo antirrobo y su `ends_at`, también sin red), la petición de alta precisión cada 30 s quieto o en movimiento, que
  cada lectura es un punto, la vuelta al rastreo de siempre y que no tiene interruptor. Su lista de comprobación manual
  añade, en el device de referencia: activar el modo antirrobo desde el panel con el device sobre la mesa; en el mapa
  de hoy aparece un punto nuevo cada 30 s aproximadamente; `dumpsys location` muestra una petición de alta precisión
  del locator con intervalo de 30 s; desactivar desde el panel y, tras el punto de parada, `dumpsys location` vuelve a
  no mostrar peticiones activas del locator.

## Flujos

- **Activación con el device quieto**: la persona del panel activa el modo antirrobo; el locator obtiene `active`
  `true`; abre la petición de alta precisión cada 30 s; cada lectura es un punto que llega al server y aparece en el
  mapa de hoy.
- **Renovación**: la persona del panel renueva; el locator obtiene el nuevo `ends_at` y sigue sin cortes.
- **Desactivación**: la persona del panel desactiva; el locator obtiene `active` `false` y vuelve al rastreo de
  siempre, en movimiento.
- **Expiración sin red**: el device pierde la red; al llegar `ends_at` en su reloj, el locator vuelve solo al rastreo
  de siempre; los puntos de alta frecuencia se envían al volver la red.

No hay pantallas, estados de carga ni mensajes de error nuevos en el panel; el mapa muestra más puntos mientras dura
la activación.

## Criterios de aceptación

1. Con una activación vigente conocida, el locator guarda y envía un punto de alta precisión cada 30 s aunque el
   reconocimiento de actividad diga `STILL` (FR-ATTRACK-001, FR-ATTRACK-008 a FR-ATTRACK-010, FR-ATTRACK-012).
2. Al desactivarse, o al llegar `ends_at` sin renovar (también sin red), vuelve la cadencia normal, en movimiento y
   con una sola petición activa (FR-ATTRACK-002, FR-ATTRACK-003, FR-ATTRACK-007).
3. Una renovación prolonga el rastreo de alta frecuencia sin cortar la petición (FR-ATTRACK-004).
4. Los puntos aparecen en el histórico y el mapa del panel (FR-ATTRACK-013).
5. Nada en el device activa o desactiva el rastreo de alta frecuencia, y la notificación sigue visible
   (FR-ATTRACK-014, FR-ATTRACK-015).
6. Los tests de JVM de FR-ATTRACK-019 pasan sin device ni emulador, y el README describe el rastreo de alta frecuencia
   y su comprobación manual (FR-ATTRACK-021).
