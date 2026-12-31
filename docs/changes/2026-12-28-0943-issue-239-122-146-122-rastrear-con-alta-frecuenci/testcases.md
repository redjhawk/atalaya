# Casos de prueba: rastreo de alta frecuencia en modo antirrobo (#146), parte `locator` (#239)

Parte del componente `locator` de `docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/testcases.md`
(se conservan sus IDs `TC-`, `FR-` y `UC-`), más los tests de contrato derivados de
`docs/specifications/locator-anti-theft-tracking/contract.md` (TC-074 a TC-082, cada uno dice «contrato»).
Los casos del server (TC-001 a TC-026, TC-073) y del panel quedan fuera: los prueba el componente `server`.

Todos son tests de JVM (`apps/locator/app/src/test/`): fakes de fuente de ubicación con y sin Google Play services,
reconocimiento de actividad, batería, reloj, almacenamiento persistente, notificaciones, logger y MockWebServer
HTTP/WebSocket; sin device ni emulador y sin tiempo real. Todos los valores (ids, huellas, coordenadas, horas) son
ficticios (FR-ATTRACK-020).

Salvo que se diga otra cosa, el servicio corre con Google Play services, batería 80 % sin cargar, actividad `MOVING`
y MockWebServer como server (con WebSocket de comandos).

## Entrar, consultar y avisar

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

## Puntos de alta frecuencia

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-035 | FR-ATTRACK-009, FR-ATTRACK-010, FR-ATTRACK-012, FR-ATTRACK-019.2; UC-ATTRACK-002 | Integración JVM | Given activación conocida, actividad `STILL`, lecturas cada 30 s en el mismo sitio (misma coordenada ficticia), red y server `200`. When el reloj avanza 10 min. Then hay al menos 19 puntos en el MockWebServer (cada uno con ID de cliente distinto), la petición sigue abierta, no se abrió ninguna petición de punto de parada y la petición no cambió. | Quieto; mismo sitio (< 50 m); duplicados de ID: ninguno. |
| TC-036 | FR-ATTRACK-009; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia. When el reconocimiento de actividad da `STILL`, luego `WALKING`, luego `IN_VEHICLE`, y pasan 10 min sin movimiento. Then la petición es siempre la misma (una apertura, ningún cierre), sin punto de parada ni contador de falta de movimiento. | Cambios de actividad; 10 min sin moverse. |
| TC-037 | FR-ATTRACK-010, FR-ATTRACK-011; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia con un último punto en P. When llega una lectura pasiva a 20 m de P. Then no se guarda. When llega otra a 60 m. Then se guarda como punto. En ambos casos la petición del rastreo no cambia. When una lectura de la petición llega a 5 m de P. Then se guarda igualmente. | Umbral de 50 m: 49 m no, 50 m sí; lectura de la petición con < 50 m. |
| TC-038 | FR-ATTRACK-012; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia y sin red. When se guardan 5 puntos y luego vuelve la red. Then se envían los 5, sin duplicados, en lotes, y la cola queda vacía tras la confirmación `200`; con el server respondiendo `500` el reintento no duplica ni pierde. | Sin red; reenvío tras ack perdido. |
| TC-039 | FR-ATTRACK-012; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia. When se guarda un punto. Then el elemento de la cola es un fix sin muestra y con ID de cliente propio; el lote lleva el fix y ninguna muestra para él. | Fix sin muestra. |
| TC-040 | FR-ATTRACK-016, FR-ATTRACK-019.8; UC-ATTRACK-002 | Integración JVM | Given alta frecuencia. When el panel envía `REQUEST_LOCATION`, la persona pulsa «Actualizar ahora» y llega la orden del shell root. Then se hace el fix one-shot de siempre, su fix no se guarda además como punto del rastreo, el modo no cambia y la petición del rastreo sigue abierta (la misma) durante y después. | Tres orígenes; one-shot sin lectura (tiempo límite). |

## Salida y renovación

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-041 | FR-ATTRACK-002, FR-ATTRACK-007, FR-ATTRACK-019.3; UC-ATTRACK-004 | Integración JVM | Given alta frecuencia con `ends_at` = T0+1 h, sin red, batería 80 %. When el reloj llega a `ends_at` − 1 ms. Then sigue en alta frecuencia. When llega a `ends_at` exacto. Then ya no lo está: una sola petición, la del rastreo normal en movimiento (alta precisión de FR-HIACC-001), cuenta de falta de movimiento desde ese instante, y ninguna petición HTTP al server. | Límite exacto de `ends_at`; sin red; sin petición al server. |
| TC-042 | FR-ATTRACK-007; UC-ATTRACK-004 | Integración JVM | Given tras la salida del TC-041. When pasan 10 min sin movimiento desde la salida. Then el rastreo pasa a quieto con su punto de parada (no antes de los 10 min). | Cuenta de falta de movimiento. |
| TC-043 | FR-ATTRACK-003, FR-ATTRACK-007, FR-ATTRACK-019.4; UC-ATTRACK-004 | Integración JVM | Given alta frecuencia. When la consulta devuelve `{"active": false, "ends_at": null}`. Then en ese momento (sin avanzar el reloj) sale: una sola petición, la del rastreo normal en movimiento. | Salida inmediata. |
| TC-044 | FR-ATTRACK-004, FR-ATTRACK-019.5; UC-ATTRACK-003 | Integración JVM | Given alta frecuencia con `ends_at` E1. When la consulta devuelve `active` `true` con E2 > E1. Then la petición es la misma (el fake registra cero cierres y cero aperturas nuevas), no se pierde ninguna lectura que llegue entre ambas, y al llegar E1 sigue en alta frecuencia; al llegar E2 sale. When la consulta devuelve E2 otra vez. Then tampoco hay cierre ni apertura. | Renovación; mismo `ends_at` repetido. |
| TC-045 | FR-ATTRACK-005, FR-ATTRACK-019.6; UC-ATTRACK-005 | Integración JVM | Given rastreo normal. When la consulta devuelve `active` `true` con `ends_at` igual a la hora del reloj; en otra ejecución anterior en 1 ms. Then no entra en alta frecuencia y no abre la petición de 30 s. Given alta frecuencia. When llega un `active` `true` con `ends_at` ya pasado. Then sale. | `ends_at` igual y anterior al reloj. |
| TC-046 | FR-ATTRACK-007, FR-ATTRACK-019.7; UC-ATTRACK-004 | Integración JVM | Given secuencia entrar, renovar, salir, entrar, salir por batería, entrar. When se recorre. Then en cada paso el fake de la fuente muestra como máximo una petición activa del rastreo. | Invariante de una petición. |

## Estado conocido guardado

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-047 | FR-ATTRACK-028, FR-ATTRACK-019.13; UC-ATTRACK-006 | Integración JVM | Given estado guardado `active` `true` con `ends_at` = reloj + 30 min (hecho por una consulta `200` de un servicio anterior que se descarta, como la muerte del proceso), sin red. When arranca un servicio nuevo. Then, sin esperar respuesta, está en alta frecuencia con la petición de 30 s; los puntos se guardan; al llegar `ends_at` sale. | Reinicio sin red; proceso muerto. |
| TC-048 | FR-ATTRACK-028, FR-ATTRACK-012, FR-ATTRACK-019.13; UC-ATTRACK-006 | Integración JVM | Given el escenario del TC-047 con 3 puntos guardados sin red. When vuelve la red y se abre la conexión. Then se envían los 3 puntos, se hace una consulta de estado y el modo se ajusta: con `active` `false` sale; con otro `ends_at` mayor sigue sin cortar la petición. | Ajuste tras volver la red. |
| TC-049 | FR-ATTRACK-028, FR-ATTRACK-019.13; UC-ATTRACK-006 | Integración JVM | Given estado guardado vencido (`ends_at` < reloj), o `active` `false`, o ninguno. When arranca el servicio sin red. Then rastreo normal en movimiento (FR-TRACKING-002) o reducido si la batería lo pide (FR-LOWBATT-004), sin petición de 30 s. | Vencido por 1 ms; sin estado. |
| TC-050 | FR-ATTRACK-028, FR-ATTRACK-006; UC-ATTRACK-006 | Integración JVM | Given estado guardado válido y la consulta posterior falla (`500`, cuerpo inválido). When pasa el tiempo. Then el estado guardado no se sobrescribe y sigue FR-ATTRACK-002 con el `ends_at` guardado. | Respuesta inválida no borra el estado. |

## Batería

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-051 | FR-ATTRACK-022, FR-ATTRACK-023, FR-ATTRACK-019.14; UC-ATTRACK-007 | Integración JVM | Given activación conocida. When el fake de batería informa: 4 % sin cargar; luego 4 % cargando; luego 4 % sin cargar; luego 5 % sin cargar; 10 % sin cargar. Then petición de rastreo reducido; alta frecuencia; reducido; alta frecuencia; alta frecuencia. El cambio ocurre sin lectura de ubicación, con el reloj avanzado como mucho 1 min, y siempre con una sola petición activa. | Literales 4 % / 5 % / 10 %; cargando con cualquier nivel (1 %). |
| TC-052 | FR-ATTRACK-022, FR-ATTRACK-019.14; UC-ATTRACK-007 | Integración JVM | Given activación conocida y el fake de batería sin poder leer nivel ni carga. When arranca el servicio. Then alta frecuencia. | Batería ilegible. |
| TC-053 | FR-ATTRACK-023; UC-ATTRACK-007 | Integración JVM | Given reducido por 4 % sin cargar. When se enchufa. Then la petición pasa a la de FR-ATTRACK-008 (alta precisión, 30 s, 0 m) cerrando la reducida; nunca dos activas. | Vuelta a alta frecuencia. |
| TC-054 | FR-ATTRACK-024, FR-ATTRACK-007, FR-ATTRACK-019.14; UC-ATTRACK-007 | Integración JVM | Given activación conocida con 12 % sin cargar. Then alta frecuencia. When el reloj llega a `ends_at` con 12 % sin cargar. Then rastreo reducido (petición de FR-LOWBATT-008), no normal. Con 12 % → sube a 20 % antes del fin: al salir, normal. | Histéresis 15 %/20 % evaluada durante la activación. |
| TC-055 | FR-ATTRACK-024; UC-ATTRACK-007 | Integración JVM | Given activación conocida con 14 % sin cargar y luego 19 %, 20 %. When cambian las lecturas. Then el modo de batería pasa a reducido con 14 % (< 15 %, en segundo plano de la alta frecuencia) y no vuelve a normal con 19 %, sí con 20 %; la notificación lo refleja (TC-066). | Límites 15/19/20. |
| TC-056 | FR-ATTRACK-022; UC-ATTRACK-007 | Integración JVM | Given 4 % sin cargar sin activación conocida. When llega una activación. Then rastreo reducido (no alta frecuencia). | Entrada con batería baja. |

## Proveedor `gps` sin Google Play services

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-057 | FR-ATTRACK-029, FR-ATTRACK-009, FR-ATTRACK-010, FR-ATTRACK-019.15; UC-ATTRACK-008 | Integración JVM | Given sin Google Play services (fake de `LocationManager`), actividad `STILL`. When llega una activación conocida. Then una única petición al proveedor `gps` con intervalo 30 000 ms y distancia 0 m; cada lectura es un punto aunque esté en el mismo sitio; la petición sigue quieto o en movimiento. | Quieto; lecturas pasivas (50 m). |
| TC-058 | FR-ATTRACK-029, FR-ATTRACK-007, FR-ATTRACK-019.15; UC-ATTRACK-008 | Integración JVM | Given alta frecuencia sin Google Play services. When sale (desactivación, `ends_at` o batería 4 % sin cargar). Then la petición `gps` se cierra antes o al abrir la del modo siguiente, y ese modo (HIACC-009 / LOWBATT-009) no usa nunca el proveedor `gps`. | Salida por tres motivos; ninguna petición `gps` fuera del modo (el fake falla si se pide). |
| TC-059 | FR-ATTRACK-029, FR-ATTRACK-019.15; UC-ATTRACK-008 | Integración JVM | Given sin Google Play services en rastreo normal y en rastreo reducido sin activación. Then nunca se pide el proveedor `gps` (el fake lo afirma). Con activación y 4 % sin cargar: tampoco. | Reducido con activación. |

## Estado del rastreo `anti_theft`

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-060 | FR-ATTRACK-030, FR-TRKSTATUS-024, FR-ATTRACK-001, FR-ATTRACK-019.16; UC-ATTRACK-001, UC-TRKSTATUS-007 | Integración JVM | Given rastreo normal con muestra `moving`. When entra en alta frecuencia. Then como mucho 1 min después (reloj) hay una muestra con `tracking {"state":"anti_theft"}` (sin `since`) con su ID de cliente, en la cola y enviada al MockWebServer. When sale por desactivación. Then una muestra `moving` como mucho 1 min después. | Entrada y salida; el lote no recibe `400`. |
| TC-061 | FR-ATTRACK-030, FR-TRKSTATUS-024, FR-ATTRACK-019.16; UC-TRKSTATUS-007 | Integración JVM | Given alta frecuencia. When la batería baja a 4 % sin cargar. Then muestra `reduced`. When se enchufa. Then `anti_theft`. Entrar y salir por la batería también produce muestra. | Salida por batería; no duplicar muestras si el estado no cambia. |
| TC-062 | FR-ATTRACK-030, FR-TRKSTATUS-024, FR-ATTRACK-019.16; UC-ATTRACK-001, UC-TRKSTATUS-007 | Integración JVM | Given activación conocida y permiso de ubicación revocado. Then las muestras traen `no_permission` (prioridad sobre `anti_theft`). Con permiso, `anti_theft` > `reduced` > `still`/`moving`. | Prioridad completa. |
| TC-063 | FR-ATTRACK-030, FR-ATTRACK-028, FR-TRKSTATUS-024; UC-ATTRACK-006 | Integración JVM | Given estado guardado vigente. When arranca el servicio. Then la muestra de arranque (FR-TRKSTATUS-013) trae `anti_theft`; con 4 % sin cargar, `reduced`. | Arranque en alta frecuencia. |
| TC-064 | FR-TRKSTATUS-024; UC-TRKSTATUS-007 | Integración JVM | Given alta frecuencia y actividad `STILL` durante 10 min. Then no se produce ninguna muestra `still`: el estado sigue `anti_theft`. | `still` no se muestra en alta frecuencia. |

## Sin interruptor y notificación sin cambios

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
| TC-070 | FR-ATTRACK-019; UC-ATTRACK-010 | Unit (suite) | Given los TC de JVM de este fichero. When se ejecuta `testDebugUnitTest`. Then pasan sin device ni emulador y sin esperar tiempo real (reloj fake); ningún test usa `Thread.sleep` ni reloj del sistema. | |
| TC-071 | FR-ATTRACK-020; UC-ATTRACK-010 | Unit | Given los ficheros de test y los ejemplos nuevos. When se buscan huellas, hostnames y coordenadas. Then solo hay valores evidentemente ficticios. | |
| TC-072 | FR-ATTRACK-021; UC-ATTRACK-010 | Unit (comprobación de documento) | Given `apps/locator/README.md`. When un test lo lee. Then describe `ANTI_THEFT_CHANGED`, el arranque del servicio, la apertura de la conexión, la ausencia de consulta periódica, el estado guardado y su uso sin red, el 5 %, los 30 s, el proveedor `gps`, que cada lectura es un punto, `anti_theft`, que la notificación no cambia, la vuelta al rastreo normal y que no hay interruptor; y su lista manual incluye los pasos: activar desde el panel; punto nuevo en ≤ 60 s y luego cada 30 s; «Rastreo: antirrobo» en el mapa; notificación «Rastreo activo»; `dumpsys location` con 30 s; desactivar y, tras el punto de parada, sin peticiones. | |

## Contrato (el locator como consumidor y productor)

Derivados de los ejemplos de `contract.md`; usan los literales del contrato como valores esperados.

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-074 | FR-ATTRACK-025, FR-ATTRACK-001, FR-ATTRACK-026; UC-ATTRACK-001 | Contrato, integración JVM | Given MockWebServer que responde `GET /anti-theft-status/{device}` con `200`, `Content-Type: application/json` y `{"active": true, "ends_at": 1800003600000}` (ejemplo 1 del contrato, sección 1). When el locator consulta. Then la petición es `GET` sin cuerpo ni query, a la ruta del device del servicio, por el cliente con la identidad del device, y el locator entra en alta frecuencia con `ends_at` 1800003600000 (reloj fake en 1800000000000). | Ruta con el nombre del device exacto; sin parámetros. |
| TC-075 | FR-ATTRACK-003, FR-ATTRACK-026; UC-ATTRACK-004 | Contrato, integración JVM | Given el server responde `{"active": false, "ends_at": null}` (ejemplo 2, sección 1) con el locator en alta frecuencia. When consulta. Then sale a rastreo normal y el ack es `ok`; `ends_at` `null` con `active` `false` es válido. | `null` explícito aceptado. |
| TC-076 | FR-ATTRACK-006, FR-ATTRACK-026; UC-ATTRACK-005 | Contrato, integración JVM | Given respuestas fuera del contrato (sección 1, «valid only when»): `200` sin clave `ends_at`; `200` con `active` `"true"` (cadena); `ends_at` `1.5` o `"x"`; `200` con cuerpo no objeto (`[]`, `null`); `204`; `503` con cuerpo `database unavailable\n`; `401` con cuerpo `unauthorized\n`. When el locator consulta tras un `ANTI_THEFT_CHANGED` `id` 7. Then cada una es consulta fallida: ack `{"id": 7, "status": "error"}` y el estado conocido no cambia. | Ocho respuestas; claves extra en el objeto no invalidan si `active` y `ends_at` son válidos (un caso con campo `extra` sigue siendo `ok`). |
| TC-077 | FR-ATTRACK-025, FR-ATTRACK-026; UC-ATTRACK-001 | Contrato, integración JVM | Given mensaje de la conexión `{"id": 7, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000000000}` (sección 2). When llega al locator. Then lo reconoce por `type`, no infiere ningún estado del mensaje (consulta de la sección 1) y confirma con el texto exacto `{"id": 7, "status": "ok"}` (sección 3) por la conexión. | El mensaje no lleva `active` ni `ends_at`; mensaje con `type` desconocido no dispara consulta. |
| TC-078 | FR-ATTRACK-025, FR-ATTRACK-026; UC-ATTRACK-001 | Contrato, integración JVM | Given `GET /commands/{device}` devuelve `{"commands": [{"id": 8, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000100000}]}` (sección 2) y la conexión no está abierta. When el locator lo lee. Then consulta el estado y envía `POST /commands/{device}/ack` con cuerpo `{"id": 8, "status": "ok"}`. | Lista con otros comandos mezclados: cada uno se trata por su tipo; el ack se envía una sola vez por `id` (segunda lectura de la lista sin ack nuevo ni consulta). |
| TC-079 | FR-ATTRACK-026; UC-ATTRACK-005 | Contrato, integración JVM | Given el server responde al ack con `409` (otro estado final) o `404` (id desconocido) o repite `200` (mismo estado). When el locator recibe esas respuestas. Then no reenvía un ack distinto ni consulta de nuevo; ante un nuevo mensaje con el mismo `id` repite su primer ack, sin consulta. | Reglas de ack del servidor sin cambios (sección 3). |
| TC-080 | FR-ATTRACK-030, FR-TRKSTATUS-024, FR-ATTRACK-012; UC-TRKSTATUS-007 | Contrato, integración JVM | Given alta frecuencia con batería `{"level": 80, "charging": false}` y red wifi. When el locator envía el lote. Then `POST /telemetry/{device}` lleva `samples[].tracking` exactamente `{"state": "anti_theft"}` (sin `since`, sección 4), el fix con `id`, `lat`, `lon`, `acc`, `ts`, `prov` como en el ejemplo, y ninguna muestra para el fix; con la respuesta `{"fixes": ["fx-0001"], "samples": ["sm-0001"]}` los dos ids salen de la cola. | `state` en minúsculas; ninguna muestra `still` con `since` durante la alta frecuencia; la muestra `still` fuera de ella sigue llevando `since`. |
| TC-081 | FR-ATTRACK-030, FR-TRKSTATUS-024; UC-TRKSTATUS-007 | Contrato, integración JVM | Given server que responde `400` a un lote con `anti_theft` y `since`. When el locator produce muestras en alta frecuencia de cualquier camino (entrada, arranque con estado guardado, vuelta de batería). Then ningún lote enviado trae `since` junto a `anti_theft`, ni un `state` fuera de `moving`, `still`, `reduced`, `no_permission`, `anti_theft`; el MockWebServer valida cada cuerpo contra esas reglas. | Todos los caminos que crean muestras. |
| TC-082 | FR-ATTRACK-010, FR-ATTRACK-012; UC-ATTRACK-002 | Contrato, integración JVM | Given alta frecuencia con 4 lecturas en el mismo sitio, `ts` separados 30 s, sin red al principio. When vuelve la red. Then el lote (sección 5) lleva 4 fixes `fixes[]`, cada uno con `id` propio, `ts` en orden creciente y 30 000 ms de diferencia, sin muestra asociada; los 4 se confirman y salen de la cola. | Puntos coincidentes no se funden en el locator; orden de `ts`. |

## Trazabilidad

| Requisito | Casos |
|---|---|
| FR-ATTRACK-001 | TC-027, TC-060, TC-074 |
| FR-ATTRACK-002 | TC-041, TC-050 |
| FR-ATTRACK-003 | TC-043, TC-075 |
| FR-ATTRACK-004 | TC-044 |
| FR-ATTRACK-005 | TC-045 |
| FR-ATTRACK-006 | TC-031, TC-050, TC-076 |
| FR-ATTRACK-007 | TC-041, TC-042, TC-043, TC-046, TC-054, TC-058 |
| FR-ATTRACK-008 | TC-027, TC-053 |
| FR-ATTRACK-009 | TC-035, TC-036, TC-057 |
| FR-ATTRACK-010 | TC-035, TC-037, TC-057, TC-082 |
| FR-ATTRACK-011 | TC-037 |
| FR-ATTRACK-012 | TC-034, TC-035, TC-038, TC-039, TC-048, TC-080, TC-082 |
| FR-ATTRACK-014 | TC-065, TC-067 |
| FR-ATTRACK-015 | TC-066, TC-067 |
| FR-ATTRACK-016 | TC-040 |
| FR-ATTRACK-017 | TC-068 |
| FR-ATTRACK-018 | TC-069 |
| FR-ATTRACK-019 | TC-027 a TC-070 (1→TC-027; 2→TC-035; 3→TC-041; 4→TC-043; 5→TC-044; 6→TC-031, TC-045; 7→TC-046; 8→TC-040; 9→TC-068, TC-069; 10→TC-028 a TC-031; 11→TC-032; 12→TC-034; 13→TC-047 a TC-049; 14→TC-051, TC-052, TC-054; 15→TC-057 a TC-059; 16→TC-060 a TC-062; 17→TC-066) |
| FR-ATTRACK-020 | TC-071 |
| FR-ATTRACK-021 | TC-072 |
| FR-ATTRACK-022 | TC-051, TC-052, TC-056 |
| FR-ATTRACK-023 | TC-051, TC-053 |
| FR-ATTRACK-024 | TC-054, TC-055, TC-066 |
| FR-ATTRACK-025 | TC-028, TC-029, TC-032, TC-033, TC-074, TC-077, TC-078 |
| FR-ATTRACK-026 | TC-028, TC-029, TC-030, TC-031, TC-074 a TC-079 |
| FR-ATTRACK-027 | TC-034 |
| FR-ATTRACK-028 | TC-047, TC-048, TC-049, TC-050, TC-063 |
| FR-ATTRACK-029 | TC-057, TC-058, TC-059 |
| FR-ATTRACK-030 | TC-060, TC-061, TC-062, TC-063, TC-080, TC-081 |
| FR-TRKSTATUS-024 | TC-060, TC-061, TC-062, TC-063, TC-064, TC-080, TC-081 |

Fuera de este componente: FR-ATTRACK-013 (server y panel: TC-022 a TC-024; el locator solo manda fixes normales, TC-082),
FR-ANTITHEFT-044 a FR-ANTITHEFT-051, FR-TRKSTATUS-022, -023, -025, -026.

Casos de uso: UC-ATTRACK-001 (TC-027 a TC-029, TC-032, TC-034, TC-060, TC-062, TC-074, TC-077, TC-078), UC-ATTRACK-002
(TC-035 a TC-040, TC-082), UC-ATTRACK-003 (TC-044), UC-ATTRACK-004 (TC-041 a TC-043, TC-046, TC-075), UC-ATTRACK-005
(TC-030 a TC-033, TC-045, TC-076, TC-079), UC-ATTRACK-006 (TC-047 a TC-050, TC-063), UC-ATTRACK-007 (TC-051 a TC-056),
UC-ATTRACK-008 (TC-057 a TC-059), UC-ATTRACK-009 (TC-065 a TC-067), UC-ATTRACK-010 (TC-068 a TC-072),
UC-TRKSTATUS-007 (TC-060 a TC-064, TC-080, TC-081).

El locator no tiene verify stage: lo que no cubren los tests (cadencia real, `dumpsys location`) queda en la lista de
comprobación manual de TC-072.
