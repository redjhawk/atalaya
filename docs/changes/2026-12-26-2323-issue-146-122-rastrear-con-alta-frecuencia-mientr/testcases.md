# Casos de prueba: rastreo de alta frecuencia en modo antirrobo (#146)

Tres grupos. **S** = tests de integración del server (`server/tests/`, routers en proceso, SQLite temporal, reloj
controlado). **P** = tests del panel en el navegador (Chrome headless). **L** = tests de JVM del locator
(`apps/locator/app/src/test/`, fakes de fuente de ubicación con y sin Google Play services, reconocimiento de
actividad, batería, reloj, almacenamiento persistente, notificaciones y MockWebServer HTTP/WebSocket; sin tiempo real).
Todos los valores (ids, huellas, coordenadas, horas) son ficticios (FR-ATTRACK-020).

## Server: aviso `ANTI_THEFT_CHANGED` (componente `server`)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-001 | FR-ANTITHEFT-044, FR-ANTITHEFT-048; UC-ANTITHEFT-010 | Integración | Given device sin activación ni comandos. When el panel activa (`201`). Then `GET /commands/{device}` con su huella devuelve un único comando de tipo `ANTI_THEFT_CHANGED` con exactamente `id`, `type`, `status` (`sent`), `created_at`. | Cuatro campos y ninguno más; el cuerpo del comando no lleva `active` ni `ends_at`. |
| TC-002 | FR-ANTITHEFT-044; UC-ANTITHEFT-010 | Integración | Given activación vigente y su `ANTI_THEFT_CHANGED` ya confirmado. When el panel activa otra vez (`200`). Then la lista de comandos no gana ninguno (sigue 1). | Repetición; `200` no crea comando. |
| TC-003 | FR-ANTITHEFT-045; UC-ANTITHEFT-010 | Integración | Given activación vigente y el aviso confirmado `ok`. When el panel renueva (`200`). Then aparece un `ANTI_THEFT_CHANGED` nuevo con otro `id` y el estado del device da el nuevo `ends_at`. | Varias renovaciones seguidas. |
| TC-004 | FR-ANTITHEFT-046; UC-ANTITHEFT-010 | Integración | Given activación vigente y aviso confirmado. When el panel desactiva (`200`). Then aparece un `ANTI_THEFT_CHANGED` nuevo y `GET /anti-theft-status/{device}` da `{"active": false, "ends_at": null}`. | |
| TC-005 | FR-ANTITHEFT-044, FR-ANTITHEFT-045, FR-ANTITHEFT-046, FR-ANTITHEFT-049; UC-ANTITHEFT-010 | Integración | Given device sin conexión que no consulta comandos. When el panel activa, renueva y desactiva encadenados. Then hay exactamente 1 `ANTI_THEFT_CHANGED` en `pending`. When el device lo confirma y el panel renueva otra vez. Then hay uno nuevo en `pending`. | No se duplica mientras hay uno `pending`; confirmado, sí se crea otro. |
| TC-006 | FR-ANTITHEFT-049; UC-ANTITHEFT-010 | Integración | Given device. When 10 activaciones simultáneas + 5 renovaciones simultáneas (tareas concurrentes). Then como mucho 1 `ANTI_THEFT_CHANGED` en `pending`, una activación vigente y un `ACTIVATED`. | Concurrencia. |
| TC-007 | FR-ANTITHEFT-049; UC-ANTITHEFT-010 | Integración | Given base de datos que falla al insertar el comando (tabla de comandos inutilizada en el test). When el panel activa. Then responde `503`, no existe activación ni evento `ACTIVATED` y no hay comando; igual al renovar y desactivar (ni evento sin comando ni comando sin evento). | Error de base de datos; atomicidad. |
| TC-008 | FR-ANTITHEFT-047; UC-ANTITHEFT-010, UC-ANTITHEFT-011 | Integración | Given device sin activación. When el panel renueva (`409`), desactiva (`409`), activa un device inexistente (`404`) y consulta `GET /anti-theft/{device}` y `/history`. Then no hay ningún comando para el device. When la base falla y activa (`503`). Then tampoco. | Códigos `404`, `409`, `503`; consultas del panel. |
| TC-009 | FR-ANTITHEFT-047; UC-ANTITHEFT-011 | Integración | Given activación vigente, aviso confirmado, reloj del server controlado. When el reloj pasa de `ends_at` y el barrido expira la activación (`EXPIRED`). Then no hay comando nuevo, y el device consulta `GET /anti-theft-status/{device}` sin crear ninguno. | Expiración sin comando; consulta del device sin comando. |
| TC-010 | FR-ANTITHEFT-047; UC-ANTITHEFT-004, UC-ANTITHEFT-011 | Integración | Given activación vigente cuyo `ends_at` queda en el pasado y el server se reinicia (nuevo router sobre la misma base). When el arranque registra la expiración. Then no se crea ningún `ANTI_THEFT_CHANGED` nuevo. | Reinicio que cruza el fin. |
| TC-011 | FR-ANTITHEFT-048; UC-ANTITHEFT-011 | Integración | Given el device con la conexión WebSocket de comandos abierta. When el panel activa. Then el device recibe por la conexión un mensaje con el comando `ANTI_THEFT_CHANGED` en menos de 1 s y el comando pasa a `sent`; un ack `ok` por la conexión lo deja en `ok`. | Entrega en < 1 s. |
| TC-012 | FR-ANTITHEFT-048; UC-ANTITHEFT-011 | Integración | Given device sin conexión y un `ANTI_THEFT_CHANGED` `pending`. When abre la conexión WebSocket. Then lo recibe al abrir y pasa a `sent`. When en otro caso consulta `GET /commands/{device}`. Then lo ve en `sent`. Un ack `ok` por HTTP lo deja en `ok`; un ack `error` lo deja en `error`. | Entrega por conexión, por HTTP; acks `ok` y `error`. |
| TC-013 | FR-ANTITHEFT-050; UC-ANTITHEFT-010 | Integración | Given `ANTI_THEFT_CHANGED` `pending` y sin `REQUEST_LOCATION`. When el panel pide «Actualizar ahora». Then se crea un `REQUEST_LOCATION` (no se considera ya pendiente). When hay un `REQUEST_LOCATION` o `UPDATE_CALL_POLICY` pendiente y el panel activa. Then se crea igualmente el `ANTI_THEFT_CHANGED`. Un `ANTI_THEFT_CHANGED` pendiente tampoco bloquea el comando de FR-CALLPOLICY-010. | Interacción entre tipos de comando. |
| TC-014 | FR-ANTITHEFT-050; UC-ANTITHEFT-010 | Integración | Given dos devices A y B. When el panel activa en A. Then B no tiene ningún comando. When se suprime A (device sin contacto reciente). Then no quedan sus comandos `ANTI_THEFT_CHANGED`. | Aislamiento entre devices; supresión. |
| TC-015 | FR-ANTITHEFT-051; UC-ANTITHEFT-010 | Unit (comprobación de documento) | Given `server/README.md`. When un test lee el fichero. Then menciona `ANTI_THEFT_CHANGED`, que lo crean activar, renovar y desactivar, que la expiración no lo crea, que no se duplica mientras hay uno `pending` y que el device consulta después su estado. | |
| TC-073 | FR-ANTITHEFT-044, FR-ANTITHEFT-048; UC-ANTITHEFT-010 | Integración | Given device sin activación, con la conexión de comandos abierta. When el device activa con `POST /anti-theft-status/{device}/activate` (`201`). Then recibe un único `ANTI_THEFT_CHANGED` en menos de 1 s. When activa otra vez (`200`). Then no se crea ningún comando. | Activación desde el móvil (#150). |

## Server: estado `anti_theft` del rastreo

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-016 | FR-TRKSTATUS-022; UC-TRKSTATUS-007 | Integración | Given device. When `POST /telemetry/{device}` con un lote con una muestra `tracking: {"state": "anti_theft"}`. Then `200` con su ID de cliente confirmado y la muestra guardada. | |
| TC-017 | FR-TRKSTATUS-022; UC-TRKSTATUS-007 | Integración | Given device. When llega un lote con `anti_theft` y `since`; otro con `state` `"stealth"`; otro con `state` `"ANTI_THEFT"`. Then los tres reciben `400` y no se guarda nada del lote (ni fixes ni muestras). | `since` no permitido; valor fuera de los cinco; mayúsculas. |
| TC-018 | FR-TRKSTATUS-022; UC-TRKSTATUS-007 | Integración | Given lote de reenvío con la misma muestra `anti_theft` y mismo ID de cliente. When se envía dos veces. Then ambas `200` y una sola muestra guardada. | Repetición sin duplicar. |
| TC-019 | FR-TRKSTATUS-023; UC-TRKSTATUS-007 | Integración | Given una muestra `moving` y después otra `anti_theft` (más reciente). When el panel pide `GET /status/{device}`. Then `sample.tracking` es `{"state": "anti_theft"}` y no lleva `since`. When llega una muestra posterior sin `tracking`. Then `sample.tracking` está ausente (regla de FR-TRKSTATUS-005/006). | Última muestra sin `tracking`; orden. |
| TC-020 | FR-TRKSTATUS-026; UC-TRKSTATUS-007 | Unit (comprobación de documento) | Given `server/README.md`. When un test lo lee. Then los valores documentados de `tracking` incluyen `anti_theft`. | |

## Panel (navegador)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-021 | FR-TRKSTATUS-025, FR-TRKSTATUS-023; UC-TRKSTATUS-007 | E2E | Given la última muestra del device con `anti_theft`. When la persona abre el mapa. Then el bloque de estado muestra la línea «Rastreo: antirrobo». When llega otra muestra `moving`. Then, tras la consulta periódica, la línea pasa a «Rastreo: en movimiento» (texto existente de FR-TRKSTATUS-007) y ya no dice antirrobo. | Cambio de estado en vivo; muestra posterior sin `tracking`: sin línea. |
| TC-022 | FR-ATTRACK-013, FR-ATTRACK-010; UC-ATTRACK-002 | E2E | Given 4 fixes de hoy en el mismo sitio, `ts` separados 30 s, enviados por un lote. When la persona abre el mapa de hoy. Then la traza muestra los 4 puntos (no se funden por estar en el mismo sitio). When llega un fix nuevo con el mapa abierto. Then aparece tras la consulta periódica sin recargar. | Puntos coincidentes; mapa en vivo; otro día seleccionado. |
| TC-023 | FR-ATTRACK-013; UC-ATTRACK-002 | Integración | Given los 4 fixes del TC-022. When el panel pide `GET /locations/{device}?from&to` del rango de hoy. Then devuelve los 4 fixes en orden creciente de `ts`, con los `ts` y `acc` enviados, sin cambios de contrato. | Orden; rango vacío de otro día devuelve lista vacía. |

## Server: recorrido completo (feature path)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-024 | FR-ANTITHEFT-044, FR-ANTITHEFT-048, FR-ANTITHEFT-017, FR-TRKSTATUS-022, FR-TRKSTATUS-023, FR-ATTRACK-013, FR-ATTRACK-025, FR-ATTRACK-026; UC-ATTRACK-001, UC-ATTRACK-002, UC-TRKSTATUS-007 | Integración | Given device de prueba; el device vacía sus comandos (lista vacía). When el panel activa; el device consulta comandos; pide `GET /anti-theft-status/{device}`; envía ack `ok`; envía un lote con 4 fixes (`ts` +30 s) y 1 muestra `anti_theft`; el panel consulta fixes y estado. Then comandos: un `ANTI_THEFT_CHANGED` en `sent`; estado `active: true` con `ends_at` = `started_at` + 1 h (literal de la prueba); comando en `ok`; confirmación del lote con 5 IDs; 4 fixes en orden; última muestra `anti_theft`. | Cuatro fixes en el mismo sitio. |
| TC-025 | FR-ANTITHEFT-045, FR-ANTITHEFT-018; UC-ATTRACK-003 | Integración | Given activación del TC-024. When el panel renueva. Then evento `RENEWED`, `ends_at` posterior (+1 h desde la renovación, literal), un `ANTI_THEFT_CHANGED` nuevo con otro `id`; el device ve el nuevo `ends_at` y confirma `ok`. | |
| TC-026 | FR-ANTITHEFT-046, FR-ANTITHEFT-018, FR-TRKSTATUS-023; UC-ATTRACK-004 | Integración | Given activación del TC-025. When el panel desactiva. Then `end_reason` `DEACTIVATED`, nuevo `ANTI_THEFT_CHANGED`, estado `{"active": false, "ends_at": null}`; el device confirma `ok` y envía una muestra `moving`; el estado del panel da `moving`; los 4 fixes siguen en el mismo rango (nada se borra). | Desactivar no borra fixes. |

## Locator: entrar, consultar y avisar (JVM)

Salvo que se diga otra cosa, el servicio corre con Google Play services, batería 80 % sin cargar, actividad `MOVING`
y MockWebServer como server (con WebSocket de comandos).

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-027 | FR-ATTRACK-001, FR-ATTRACK-008, FR-ATTRACK-019.1; UC-ATTRACK-001 | Integración JVM | Given servicio arrancado en rastreo normal. When el server responde `{"active": true, "ends_at": T+1h}` a la consulta. Then, sin que llegue ninguna lectura ni cambio de actividad, hay una única petición activa: alta precisión, intervalo 30 000 ms, distancia mínima 0 m, `waitForAccurateLocation` falso, y la petición anterior está cerrada. | Sin lectura previa; petición única. |
| TC-028 | FR-ATTRACK-025, FR-ATTRACK-026, FR-ATTRACK-019.10; UC-ATTRACK-001 | Integración JVM | Given conexión de comandos abierta. When el server envía `ANTI_THEFT_CHANGED` con `id` 7. Then el locator hace exactamente un `GET /anti-theft-status/{device}` inmediatamente (sin avanzar el reloj) y envía por la conexión un ack `ok` del id 7. | Ack por conexión. |
| TC-029 | FR-ATTRACK-025, FR-ATTRACK-026, FR-ATTRACK-019.10; UC-ATTRACK-001 | Integración JVM | Given conexión no abierta (WebSocket rechazada) y `GET /commands/{device}` devolviendo un `ANTI_THEFT_CHANGED` `sent` con `id` 8. When el locator lo recibe entre los pendientes. Then hace una consulta de estado y envía el ack `ok` por HTTP. | Entrega por HTTP; ack por HTTP. |
| TC-030 | FR-ATTRACK-026, FR-ATTRACK-019.10; UC-ATTRACK-005 | Integración JVM | Given un `ANTI_THEFT_CHANGED` `id` 9 ya procesado. When llega otra vez con el mismo `id`. Then no hay otra consulta de estado y se responde el mismo ack `ok`. Repetido con el primer ack `error`: el mismo ack `error`. | Mismo id, mismo ack. |
| TC-031 | FR-ATTRACK-006, FR-ATTRACK-026, FR-ATTRACK-019.6, FR-ATTRACK-019.10; UC-ATTRACK-005 | Integración JVM | Given servicio en alta frecuencia con `ends_at` conocido y un `ANTI_THEFT_CHANGED` `id` 10. When la consulta responde `401`; en otra ejecución `500`; error de red (servidor cerrado); `200` con cuerpo `{}`; `{"active":"yes","ends_at":1}`; `{"active":true,"ends_at":"x"}`; JSON roto. Then en cada caso ack `error` del id 10, el estado conocido guardado no cambia y el rastreo sigue en el mismo modo (con y sin activación previa). | Siete respuestas inválidas; sin reintento automático. |
| TC-032 | FR-ATTRACK-025, FR-ATTRACK-019.11; UC-ATTRACK-001, UC-ATTRACK-005 | Integración JVM | Given servicio recién arrancado. Then hay exactamente una consulta de estado al arrancar (también con la conexión sin abrir). When se abre la conexión de comandos. Then una consulta más. When la red cae y la conexión se reabre. Then una consulta más. When se avanza el reloj 1 hora sin ninguno de esos momentos. Then ninguna consulta nueva. | Sin consulta periódica; consulta fallida sin reintento propio. |
| TC-033 | FR-ATTRACK-025; UC-ATTRACK-005 | Integración JVM | Given la consulta del arranque falla (`500`). When se avanza el reloj 1 h. Then no hay reintento; la próxima consulta ocurre solo al abrir la conexión o llegar un aviso. | Consulta fallida. |
| TC-034 | FR-ATTRACK-027, FR-ATTRACK-012, FR-ATTRACK-019.12; UC-ATTRACK-001 | Integración JVM | Given red, el server crea el comando al activar en el instante T (reloj), la fuente da una lectura en cuanto se abre la petición. When el server entrega el aviso y el reloj avanza. Then el primer punto llega al MockWebServer (`POST /telemetry/{device}` con `200`) como mucho en T+60 s, el envío ocurre al guardar el punto sin esperar al ciclo periódico. | Límite: llegada exacta a T+60 s pasa, T+61 s falla. |

## Locator: puntos de alta frecuencia (JVM)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-035 | FR-ATTRACK-009, FR-ATTRACK-010, FR-ATTRACK-012, FR-ATTRACK-019.2; UC-ATTRACK-002 | Integración JVM | Given activación conocida, actividad `STILL`, lecturas cada 30 s en el mismo sitio (misma coordenada ficticia), red y server `200`. When el reloj avanza 10 min. Then hay al menos 19 puntos en el MockWebServer (cada uno con ID de cliente distinto), la petición sigue abierta, no se abrió ninguna petición de punto de parada y la petición no cambió. | Quieto; mismo sitio (< 50 m); duplicados de ID: ninguno. |
| TC-036 | FR-ATTRACK-009; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia. When el reconocimiento de actividad da `STILL`, luego `WALKING`, luego `IN_VEHICLE`, y pasan 10 min sin movimiento. Then la petición es siempre la misma (una apertura, ningún cierre), sin punto de parada ni contador de falta de movimiento. | Cambios de actividad; 10 min sin moverse. |
| TC-037 | FR-ATTRACK-010, FR-ATTRACK-011; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia con un último punto en P. When llega una lectura pasiva a 20 m de P. Then no se guarda. When llega otra a 60 m. Then se guarda como punto. En ambos casos la petición del rastreo no cambia. When una lectura de la petición llega a 5 m de P. Then se guarda igualmente. | Umbral de 50 m: 49 m no, 50 m sí; lectura de la petición con < 50 m. |
| TC-038 | FR-ATTRACK-012; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia y sin red. When se guardan 5 puntos y luego vuelve la red. Then se envían los 5, sin duplicados, en lotes, y la cola queda vacía tras la confirmación `200`; con el server respondiendo `500` el reintento no duplica ni pierde. | Sin red; reenvío tras ack perdido. |
| TC-039 | FR-ATTRACK-012; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia. When se guarda un punto. Then el elemento de la cola es un fix sin muestra y con ID de cliente propio; el lote lleva el fix y ninguna muestra para él. | Fix sin muestra. |
| TC-040 | FR-ATTRACK-016, FR-ATTRACK-019.8; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia. When el panel envía `REQUEST_LOCATION`, la persona pulsa «Actualizar ahora» y llega la orden del shell root. Then se hace el fix one-shot de siempre, su fix no se guarda además como punto del rastreo, el modo no cambia y la petición del rastreo sigue abierta (la misma) durante y después. | Tres orígenes; one-shot sin lectura (tiempo límite). |

## Locator: salida y renovación (JVM)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-041 | FR-ATTRACK-002, FR-ATTRACK-007, FR-ATTRACK-019.3; UC-ATTRACK-004 | Integración JVM | Given alta frecuencia con `ends_at` = T0+1 h, sin red, batería 80 %. When el reloj llega a `ends_at` − 1 ms. Then sigue en alta frecuencia. When llega a `ends_at` exacto. Then ya no lo está: una sola petición, la del rastreo normal en movimiento (alta precisión de FR-HIACC-001), cuenta de falta de movimiento desde ese instante, y ninguna petición HTTP al server. | Límite exacto de `ends_at`; sin red; sin petición al server. |
| TC-042 | FR-ATTRACK-007; UC-ATTRACK-004 | Integración JVM | Given tras la salida del TC-041. When pasan 10 min sin movimiento desde la salida. Then el rastreo pasa a quieto con su punto de parada (no antes de los 10 min). | Cuenta de falta de movimiento. |
| TC-043 | FR-ATTRACK-003, FR-ATTRACK-007, FR-ATTRACK-019.4; UC-ATTRACK-004 | Integración JVM | Given alta frecuencia. When la consulta devuelve `{"active": false, "ends_at": null}`. Then en ese momento (sin avanzar el reloj) sale: una sola petición, la del rastreo normal en movimiento. | Salida inmediata. |
| TC-044 | FR-ATTRACK-004, FR-ATTRACK-019.5; UC-ATTRACK-003 | Integración JVM | Given alta frecuencia con `ends_at` E1. When la consulta devuelve `active` `true` con E2 > E1. Then la petición es la misma (el fake registra cero cierres y cero aperturas nuevas), no se pierde ninguna lectura que llegue entre ambas, y al llegar E1 sigue en alta frecuencia; al llegar E2 sale. When la consulta devuelve E2 otra vez. Then tampoco hay cierre ni apertura. | Renovación; mismo `ends_at` repetido. |
| TC-045 | FR-ATTRACK-005, FR-ATTRACK-019.6; UC-ATTRACK-005 | Integración JVM | Given rastreo normal. When la consulta devuelve `active` `true` con `ends_at` igual a la hora del reloj; en otra ejecución anterior en 1 ms. Then no entra en alta frecuencia y no abre la petición de 30 s. Given alta frecuencia. When llega un `active` `true` con `ends_at` ya pasado. Then sale. | `ends_at` igual y anterior al reloj. |
| TC-046 | FR-ATTRACK-007, FR-ATTRACK-019.7; UC-ATTRACK-004 | Integración JVM | Given secuencia entrar, renovar, salir, entrar, salir por batería, entrar. When se recorre. Then en cada paso el fake de la fuente muestra como máximo una petición activa del rastreo. | Invariante de una petición. |

## Locator: estado conocido guardado (JVM)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-047 | FR-ATTRACK-028, FR-ATTRACK-019.13; UC-ATTRACK-006 | Integración JVM | Given estado guardado `active` `true` con `ends_at` = reloj + 30 min (hecho por una consulta `200` de un servicio anterior que se descarta, como la muerte del proceso), sin red. When arranca un servicio nuevo. Then, sin esperar respuesta, está en alta frecuencia con la petición de 30 s; los puntos se guardan; al llegar `ends_at` sale. | Reinicio sin red; proceso muerto. |
| TC-048 | FR-ATTRACK-028, FR-ATTRACK-012, FR-ATTRACK-019.13; UC-ATTRACK-006 | Integración JVM | Given el escenario del TC-047 con 3 puntos guardados sin red. When vuelve la red y se abre la conexión. Then se envían los 3 puntos, se hace una consulta de estado y el modo se ajusta: con `active` `false` sale; con otro `ends_at` mayor sigue sin cortar la petición. | Ajuste tras volver la red. |
| TC-049 | FR-ATTRACK-028, FR-ATTRACK-019.13; UC-ATTRACK-006 | Integración JVM | Given estado guardado vencido (`ends_at` < reloj), o `active` `false`, o ninguno. When arranca el servicio sin red. Then rastreo normal en movimiento (FR-TRACKING-002) o reducido si la batería lo pide (FR-LOWBATT-004), sin petición de 30 s. | Vencido por 1 ms; sin estado. |
| TC-050 | FR-ATTRACK-028, FR-ATTRACK-006; UC-ATTRACK-006 | Integración JVM | Given estado guardado válido y la consulta posterior falla (`500`, cuerpo inválido). When pasa el tiempo. Then el estado guardado no se sobrescribe y sigue FR-ATTRACK-002 con el `ends_at` guardado. | Respuesta inválida no borra el estado. |

## Locator: batería (JVM)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-051 | FR-ATTRACK-022, FR-ATTRACK-023, FR-ATTRACK-019.14; UC-ATTRACK-007 | Integración JVM | Given activación conocida. When el fake de batería informa: 4 % sin cargar; luego 4 % cargando; luego 4 % sin cargar; luego 5 % sin cargar; 10 % sin cargar. Then petición de rastreo reducido; alta frecuencia; reducido; alta frecuencia; alta frecuencia. El cambio ocurre sin lectura de ubicación, con el reloj avanzado como mucho 1 min, y siempre con una sola petición activa. | Literales 4 % / 5 % / 10 %; cargando con cualquier nivel (1 %). |
| TC-052 | FR-ATTRACK-022, FR-ATTRACK-019.14; UC-ATTRACK-007 | Integración JVM | Given activación conocida y el fake de batería sin poder leer nivel ni carga. When arranca el servicio. Then alta frecuencia. | Batería ilegible. |
| TC-053 | FR-ATTRACK-023; UC-ATTRACK-007 | Integración JVM | Given reducido por 4 % sin cargar. When se enchufa. Then la petición pasa a la de FR-ATTRACK-008 (alta precisión, 30 s, 0 m) cerrando la reducida; nunca dos activas. | Vuelta a alta frecuencia. |
| TC-054 | FR-ATTRACK-024, FR-ATTRACK-007, FR-ATTRACK-019.14; UC-ATTRACK-007 | Integración JVM | Given activación conocida con 12 % sin cargar. Then alta frecuencia. When el reloj llega a `ends_at` con 12 % sin cargar. Then rastreo reducido (petición de FR-LOWBATT-008), no normal. Con 12 % → sube a 20 % antes del fin: al salir, normal. | Histéresis 15 %/20 % evaluada durante la activación. |
| TC-055 | FR-ATTRACK-024; UC-ATTRACK-007 | Integración JVM | Given activación conocida con 14 % sin cargar y luego 19 %, 20 %. When cambian las lecturas. Then el modo de batería pasa a reducido con 14 % (< 15 %, en segundo plano de la alta frecuencia) y no vuelve a normal con 19 %, sí con 20 %; la notificación lo refleja (TC-066). | Límites 15/19/20. |
| TC-056 | FR-ATTRACK-022; UC-ATTRACK-007 | Integración JVM | Given 4 % sin cargar sin activación conocida. When llega una activación. Then rastreo reducido (no alta frecuencia). | Entrada con batería baja. |

## Locator: proveedor `gps` sin Google Play services (JVM)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-057 | FR-ATTRACK-029, FR-ATTRACK-009, FR-ATTRACK-010, FR-ATTRACK-019.15; UC-ATTRACK-008 | Integración JVM | Given sin Google Play services (fake de `LocationManager`), actividad `STILL`. When llega una activación conocida. Then una única petición al proveedor `gps` con intervalo 30 000 ms y distancia 0 m; cada lectura es un punto aunque esté en el mismo sitio; la petición sigue quieto o en movimiento. | Quieto; lecturas pasivas (50 m). |
| TC-058 | FR-ATTRACK-029, FR-ATTRACK-007, FR-ATTRACK-019.15; UC-ATTRACK-008 | Integración JVM | Given alta frecuencia sin Google Play services. When sale (desactivación, `ends_at` o batería 4 % sin cargar). Then la petición `gps` se cierra antes o al abrir la del modo siguiente, y ese modo (HIACC-009 / LOWBATT-009) no usa nunca el proveedor `gps`. | Salida por tres motivos; ninguna petición `gps` fuera del modo (el fake falla si se pide). |
| TC-059 | FR-ATTRACK-029, FR-ATTRACK-019.15; UC-ATTRACK-008 | Integración JVM | Given sin Google Play services en rastreo normal y en rastreo reducido sin activación. Then nunca se pide el proveedor `gps` (el fake lo afirma). Con activación y 4 % sin cargar: tampoco. | Reducido con activación. |

## Locator: estado del rastreo `anti_theft` (JVM)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-060 | FR-ATTRACK-030, FR-TRKSTATUS-024, FR-ATTRACK-019.16; UC-ATTRACK-001, UC-TRKSTATUS-007 | Integración JVM | Given rastreo normal con muestra `moving`. When entra en alta frecuencia. Then como mucho 1 min después (reloj) hay una muestra con `tracking {"state":"anti_theft"}` (sin `since`) con su ID de cliente, en la cola y enviada al MockWebServer. When sale por desactivación. Then una muestra `moving` como mucho 1 min después. | Entrada y salida; el lote no recibe `400`. |
| TC-061 | FR-ATTRACK-030, FR-TRKSTATUS-024, FR-ATTRACK-019.16; UC-TRKSTATUS-007 | Integración JVM | Given alta frecuencia. When la batería baja a 4 % sin cargar. Then muestra `reduced`. When se enchufa. Then `anti_theft`. Entrar y salir por la batería también produce muestra. | Salida por batería; no duplicar muestras si el estado no cambia. |
| TC-062 | FR-ATTRACK-030, FR-TRKSTATUS-024, FR-ATTRACK-019.16; UC-TRKSTATUS-007 | Integración JVM | Given activación conocida y permiso de ubicación revocado. Then las muestras traen `no_permission` (prioridad sobre `anti_theft`). Con permiso, `anti_theft` > `reduced` > `still`/`moving`. | Prioridad completa. |
| TC-063 | FR-ATTRACK-030, FR-ATTRACK-028, FR-TRKSTATUS-024; UC-ATTRACK-006 | Integración JVM | Given estado guardado vigente. When arranca el servicio. Then la muestra de arranque (FR-TRKSTATUS-013) trae `anti_theft`; con 4 % sin cargar, `reduced`. | Arranque en alta frecuencia. |
| TC-064 | FR-TRKSTATUS-024; UC-TRKSTATUS-007 | Integración JVM | Given alta frecuencia y actividad `STILL` durante 10 min. Then no se produce ninguna muestra `still`: el estado sigue `anti_theft`. | `still` no se muestra en alta frecuencia. |

## Locator: sin interruptor y notificación sin cambios (JVM)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-065 | FR-ATTRACK-014; UC-ATTRACK-009 | Integración JVM | Given rastreo normal. When llegan la orden del shell root con cada extra posible, un intent explícito al servicio con extras `anti_theft`/`high_frequency`, un cambio de ajuste, un botón de la notificación, y las acciones de la pantalla de estado. Then el modo no cambia ni abre la petición de 30 s. Given alta frecuencia: ninguna de ellas la cierra; solo el estado del server la cierra. | Intent con extras inventados; el rastreo continuo no se apaga ni se pausa al entrar o salir (la petición del siguiente modo está abierta). |
| TC-066 | FR-ATTRACK-015, FR-ATTRACK-024, FR-ATTRACK-019.17; UC-ATTRACK-009 | Integración JVM | Given fake de notificaciones. When el servicio arranca, entra en alta frecuencia, sale y vuelve a entrar, con batería normal. Then la notificación es siempre la misma: texto «Rastreo activo», mismo icono, canal y acciones, sin segunda notificación y sin publicarse otra vez con sonido ni vibración. Con 12 % sin cargar: «Rastreo reducido: batería baja» también durante la alta frecuencia. Durante un one-shot: «Obteniendo la ubicación». | Descartar la notificación: vuelve con el mismo texto y la misma regla; un one-shot en alta frecuencia. |
| TC-067 | FR-ATTRACK-015, FR-ATTRACK-014; UC-ATTRACK-009 | Integración JVM | Given alta frecuencia. When se busca la cadena `antirrobo`, `anti_theft`, `alta frecuencia` en todos los textos, títulos, canales y acciones publicados. Then no aparece ninguna. | Delatar por otro medio. |
| TC-068 | FR-ATTRACK-017, FR-ATTRACK-019.9; UC-ATTRACK-010 | Integración JVM | Given logger fake y coordenadas ficticias de los puntos guardados. When se recorre entrar, renovar, salir. Then ningún log contiene ninguna coordenada ni su representación; un log puede nombrar modo, motivo y `ends_at`. | Coordenada con distintos formatos. |
| TC-069 | FR-ATTRACK-018, FR-ATTRACK-019.9; UC-ATTRACK-010 | Unit | Given `AndroidManifest.xml`. When se leen los `uses-permission`. Then son los mismos que antes de este cambio (lista literal de la prueba). | Ningún permiso nuevo. |

## Datos y documentación

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-070 | FR-ATTRACK-019; UC-ATTRACK-010 | Unit (suite) | Given los TC de JVM anteriores. When se ejecuta `testDebugUnitTest`. Then pasan sin device ni emulador y sin esperar tiempo real (reloj fake); ningún test usa `Thread.sleep` ni reloj del sistema. | |
| TC-071 | FR-ATTRACK-020; UC-ATTRACK-010 | Unit | Given los ficheros de test y los ejemplos nuevos. When se buscan huellas, hostnames y coordenadas. Then solo hay valores evidentemente ficticios. | |
| TC-072 | FR-ATTRACK-021; UC-ATTRACK-010 | Unit (comprobación de documento) | Given `apps/locator/README.md`. When un test lo lee. Then describe `ANTI_THEFT_CHANGED`, el arranque del servicio, la apertura de la conexión, la ausencia de consulta periódica, el estado guardado y su uso sin red, el 5 %, los 30 s, el proveedor `gps`, que cada lectura es un punto, `anti_theft`, que la notificación no cambia, la vuelta al rastreo normal y que no hay interruptor; y su lista manual incluye los pasos: activar desde el panel; punto nuevo en ≤ 60 s y luego cada 30 s; «Rastreo: antirrobo» en el mapa; notificación «Rastreo activo»; `dumpsys location` con 30 s; desactivar y, tras el punto de parada, sin peticiones. | |

## Trazabilidad

| Requisito | Casos |
|---|---|
| FR-ANTITHEFT-044 | TC-001, TC-002, TC-005, TC-024, TC-073 |
| FR-ANTITHEFT-045 | TC-003, TC-005, TC-025 |
| FR-ANTITHEFT-046 | TC-004, TC-005, TC-026 |
| FR-ANTITHEFT-047 | TC-008, TC-009, TC-010 |
| FR-ANTITHEFT-048 | TC-001, TC-011, TC-012, TC-024, TC-073 |
| FR-ANTITHEFT-049 | TC-005, TC-006, TC-007 |
| FR-ANTITHEFT-050 | TC-013, TC-014 |
| FR-ANTITHEFT-051 | TC-015 |
| FR-ATTRACK-001 | TC-027, TC-060 |
| FR-ATTRACK-002 | TC-041 |
| FR-ATTRACK-003 | TC-043 |
| FR-ATTRACK-004 | TC-044 |
| FR-ATTRACK-005 | TC-045 |
| FR-ATTRACK-006 | TC-031, TC-050 |
| FR-ATTRACK-007 | TC-041, TC-042, TC-043, TC-046, TC-054, TC-058 |
| FR-ATTRACK-008 | TC-027, TC-053 |
| FR-ATTRACK-009 | TC-035, TC-036, TC-057 |
| FR-ATTRACK-010 | TC-022, TC-035, TC-037, TC-057 |
| FR-ATTRACK-011 | TC-037 |
| FR-ATTRACK-012 | TC-034, TC-035, TC-038, TC-039, TC-048 |
| FR-ATTRACK-013 | TC-022, TC-023, TC-024 |
| FR-ATTRACK-014 | TC-065, TC-067 |
| FR-ATTRACK-015 | TC-066, TC-067 |
| FR-ATTRACK-016 | TC-040 |
| FR-ATTRACK-017 | TC-068 |
| FR-ATTRACK-018 | TC-069 |
| FR-ATTRACK-019 | TC-027 a TC-070 (puntos 1 a 17: 1→TC-027; 2→TC-035; 3→TC-041; 4→TC-043; 5→TC-044; 6→TC-031, TC-045; 7→TC-046; 8→TC-040; 9→TC-068, TC-069; 10→TC-028 a TC-031; 11→TC-032; 12→TC-034; 13→TC-047 a TC-049; 14→TC-051, TC-052, TC-054; 15→TC-057 a TC-059; 16→TC-060 a TC-062; 17→TC-066) |
| FR-ATTRACK-020 | TC-071 |
| FR-ATTRACK-021 | TC-072 |
| FR-ATTRACK-022 | TC-051, TC-052, TC-056 |
| FR-ATTRACK-023 | TC-051, TC-053 |
| FR-ATTRACK-024 | TC-054, TC-055, TC-066 |
| FR-ATTRACK-025 | TC-028, TC-029, TC-032, TC-033 |
| FR-ATTRACK-026 | TC-028, TC-029, TC-030, TC-031 |
| FR-ATTRACK-027 | TC-034 |
| FR-ATTRACK-028 | TC-047, TC-048, TC-049, TC-050, TC-063 |
| FR-ATTRACK-029 | TC-057, TC-058, TC-059 |
| FR-ATTRACK-030 | TC-060, TC-061, TC-062, TC-063 |
| FR-TRKSTATUS-022 | TC-016, TC-017, TC-018 |
| FR-TRKSTATUS-023 | TC-019, TC-021 |
| FR-TRKSTATUS-024 | TC-060, TC-061, TC-062, TC-063, TC-064 |
| FR-TRKSTATUS-025 | TC-021 |
| FR-TRKSTATUS-026 | TC-016, TC-017, TC-019, TC-020, TC-021 |

Casos de uso: UC-ANTITHEFT-010 (TC-001 a TC-007, TC-013 a TC-015, TC-073), UC-ANTITHEFT-011 (TC-008 a TC-012), UC-ATTRACK-001
(TC-024, TC-027 a TC-029, TC-032, TC-034, TC-060), UC-ATTRACK-002 (TC-022, TC-023, TC-035 a TC-040), UC-ATTRACK-003
(TC-025, TC-044), UC-ATTRACK-004 (TC-026, TC-041 a TC-043, TC-046), UC-ATTRACK-005 (TC-030 a TC-033, TC-045),
UC-ATTRACK-006 (TC-047 a TC-050, TC-063), UC-ATTRACK-007 (TC-051 a TC-056), UC-ATTRACK-008 (TC-057 a TC-059),
UC-ATTRACK-009 (TC-065 a TC-067), UC-ATTRACK-010 (TC-068 a TC-072), UC-TRKSTATUS-007 (TC-016 a TC-021, TC-060 a TC-064).

Con una activación, la alta frecuencia no puede verificarse en el sistema vivo: el locator no tiene verify stage, y
lo que no cubren los tests (cadencia real, `dumpsys location`) queda en la lista de comprobación manual de TC-072.
