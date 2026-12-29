# Casos de prueba: rastreo de alta frecuencia en modo antirrobo, componente `server` (#238, parte de #146)

Parte del `server` de `docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/testcases.md`
(se conservan sus IDs `TC-`, `FR-` y `UC-`) más los tests de contrato derivados de
`docs/specifications/locator-anti-theft-tracking/contract.md` (TC-074 a TC-088, cada uno dice «contrato»). Los casos
del locator (TC-027 a TC-072) no son de este componente.

Niveles: integración = `server/tests/`, routers en proceso (listener de device y listener del panel), SQLite
temporal, reloj controlado; E2E = panel en Chrome headless; unit = comprobación de documento. Todos los valores (ids,
huellas, coordenadas, horas, nombres de device) son ficticios. La huella del device va en la cabecera que reenvía el
edge, solo en el listener del device (ADR 0003).

## Aviso `ANTI_THEFT_CHANGED`

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-001 | FR-ANTITHEFT-044, FR-ANTITHEFT-048; UC-ANTITHEFT-010 | Integración | Given device sin activación ni comandos. When el panel activa (`201`). Then `GET /commands/{device}` con su huella devuelve un único comando de tipo `ANTI_THEFT_CHANGED` con exactamente `id`, `type`, `status` (`sent`), `created_at`. | Cuatro campos y ninguno más; el cuerpo no lleva `active` ni `ends_at`. |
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
| TC-012 | FR-ANTITHEFT-048; UC-ANTITHEFT-011 | Integración | Given device sin conexión y un `ANTI_THEFT_CHANGED` `pending`. When abre la conexión WebSocket. Then lo recibe al abrir y pasa a `sent`. When en otro caso consulta `GET /commands/{device}`. Then lo ve en `sent`. Un ack `ok` por HTTP lo deja en `ok`; un ack `error` lo deja en `error`. | Entrega por conexión y por HTTP; acks `ok` y `error`. |
| TC-013 | FR-ANTITHEFT-050; UC-ANTITHEFT-010 | Integración | Given `ANTI_THEFT_CHANGED` `pending` y sin `REQUEST_LOCATION`. When el panel pide «Actualizar ahora». Then se crea un `REQUEST_LOCATION` (no se considera ya pendiente). When hay un `REQUEST_LOCATION` o `UPDATE_CALL_POLICY` pendiente y el panel activa. Then se crea igualmente el `ANTI_THEFT_CHANGED`. Un `ANTI_THEFT_CHANGED` pendiente tampoco bloquea el comando de FR-CALLPOLICY-010. | Interacción entre tipos de comando. |
| TC-014 | FR-ANTITHEFT-050; UC-ANTITHEFT-010 | Integración | Given dos devices A y B. When el panel activa en A. Then B no tiene ningún comando. When se suprime A (device sin contacto reciente). Then no quedan sus comandos `ANTI_THEFT_CHANGED`. | Aislamiento entre devices; supresión. |
| TC-015 | FR-ANTITHEFT-051; UC-ANTITHEFT-010 | Unit (comprobación de documento) | Given `server/README.md`. When un test lee el fichero. Then menciona `ANTI_THEFT_CHANGED`, que lo crean activar, renovar y desactivar, que la expiración no lo crea, que no se duplica mientras hay uno `pending` y que el device consulta después su estado. | |
| TC-073 | FR-ANTITHEFT-044, FR-ANTITHEFT-048; UC-ANTITHEFT-010 | Integración | Given device sin activación, con la conexión de comandos abierta. When el device activa con `POST /anti-theft-status/{device}/activate` (`201`). Then recibe un único `ANTI_THEFT_CHANGED` en menos de 1 s. When activa otra vez (`200`). Then no se crea ningún comando. | Activación desde el móvil (#150). |

## Estado `anti_theft` del rastreo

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
| TC-021 | FR-TRKSTATUS-025, FR-TRKSTATUS-023, FR-TRKSTATUS-026; UC-TRKSTATUS-007 | E2E | Given la última muestra del device con `anti_theft`. When la persona abre el mapa. Then el bloque de estado muestra la línea «Rastreo: antirrobo». When llega otra muestra `moving`. Then, tras la consulta periódica, la línea pasa a «Rastreo: en movimiento» (texto existente de FR-TRKSTATUS-007) y ya no dice antirrobo. | Cambio de estado en vivo; muestra posterior sin `tracking`: sin línea. |
| TC-022 | FR-ATTRACK-013, FR-ATTRACK-010; UC-ATTRACK-002 | E2E | Given 4 fixes de hoy en el mismo sitio, `ts` separados 30 s, enviados por un lote. When la persona abre el mapa de hoy. Then la traza muestra los 4 puntos (no se funden por estar en el mismo sitio). When llega un fix nuevo con el mapa abierto. Then aparece tras la consulta periódica sin recargar. | Puntos coincidentes; mapa en vivo; otro día seleccionado. |
| TC-023 | FR-ATTRACK-013; UC-ATTRACK-002 | Integración | Given los 4 fixes del TC-022. When el panel pide `GET /locations/{device}?from&to` del rango de hoy. Then devuelve los 4 fixes en orden creciente de `ts`, con los `ts` y `acc` enviados, sin cambios de contrato. | Orden; rango vacío de otro día devuelve lista vacía. |

## Recorrido completo (feature path del server)

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-024 | FR-ANTITHEFT-044, FR-ANTITHEFT-048, FR-ANTITHEFT-017, FR-TRKSTATUS-022, FR-TRKSTATUS-023, FR-ATTRACK-013, FR-ATTRACK-025, FR-ATTRACK-026; UC-ATTRACK-001, UC-ATTRACK-002, UC-TRKSTATUS-007 | Integración | Given device de prueba; el device vacía sus comandos (lista vacía). When el panel activa; el device consulta comandos; pide `GET /anti-theft-status/{device}`; envía ack `ok`; envía un lote con 4 fixes (`ts` +30 s) y 1 muestra `anti_theft`; el panel consulta fixes y estado. Then comandos: un `ANTI_THEFT_CHANGED` en `sent`; estado `active: true` con `ends_at` = `started_at` + 1 h (literal de la prueba); comando en `ok`; confirmación del lote con 5 IDs; 4 fixes en orden; última muestra `anti_theft`. | Cuatro fixes en el mismo sitio. |
| TC-025 | FR-ANTITHEFT-045, FR-ANTITHEFT-018; UC-ATTRACK-003 | Integración | Given activación del TC-024. When el panel renueva. Then evento `RENEWED`, `ends_at` posterior (+1 h desde la renovación, literal), un `ANTI_THEFT_CHANGED` nuevo con otro `id`; el device ve el nuevo `ends_at` y confirma `ok`. | |
| TC-026 | FR-ANTITHEFT-046, FR-ANTITHEFT-018, FR-TRKSTATUS-023; UC-ATTRACK-004 | Integración | Given activación del TC-025. When el panel desactiva. Then `end_reason` `DEACTIVATED`, nuevo `ANTI_THEFT_CHANGED`, estado `{"active": false, "ends_at": null}`; el device confirma `ok` y envía una muestra `moving`; el estado del panel da `moving`; los 4 fixes siguen en el mismo rango (nada se borra). | Desactivar no borra fixes. |

## Contratos (provider)

Cada caso usa literalmente los ejemplos de `contract.md` (ids, tiempos y coordenadas de ejemplo) y compara contra el
texto del contrato, no contra valores calculados por el código. Todos son de nivel integración, listener del device
salvo que se diga otro.

| TC | Cubre | Nivel | Given / When / Then | Casos límite |
|---|---|---|---|---|
| TC-074 | FR-ANTITHEFT-017, FR-ANTITHEFT-018; UC-ATTRACK-001 | Integración, contrato §1 | Given activación vigente con `ends_at` 1800003600000 (reloj del server fijado antes). When el device con su huella pide `GET /anti-theft-status/{device}`. Then `200`, `Content-Type: application/json` y cuerpo con exactamente las claves `active` = `true` y `ends_at` = `1800003600000`. | Sin otras claves. |
| TC-075 | FR-ANTITHEFT-017; UC-ATTRACK-001 | Integración, contrato §1 | Given device sin activación; después, activación cuyo `ends_at` ya pasó según el reloj. When el device consulta el estado. Then ambas veces `200` con el cuerpo `{"active": false, "ends_at": null}` y la clave `ends_at` presente. | `ends_at` presente y `null`; vencida sin barrido. |
| TC-076 | FR-ANTITHEFT-017; UC-ATTRACK-005 | Integración, contrato §1 | Given device enrolado. When la consulta llega con huella desconocida, sin cabecera de huella, y con huella válida pero `{device}` de otro device. Then las tres dan `401` con cuerpo exacto `unauthorized\n`. When la base falla con identidad válida. Then `503` con cuerpo `database unavailable\n`. | Tres fallos de identidad; `503`. |
| TC-077 | FR-ANTITHEFT-017, FR-ANTITHEFT-047; UC-ATTRACK-005 | Integración, contrato §1 | Given device con último contacto conocido L y sin comandos. When el device consulta el estado tres veces (activación vigente, sin activación, y repetida). Then las respuestas repetidas son idénticas, el último contacto sigue siendo L y no hay ningún comando nuevo. | Idempotencia; sin efecto lateral. |
| TC-078 | FR-ANTITHEFT-048; UC-ATTRACK-001 | Integración, contrato §2 | Given conexión `/ws/{device}` abierta y reloj fijado en 1800000000000. When el panel activa. Then llega un mensaje de texto cuyo JSON tiene exactamente las claves `id`, `type`, `status`, `created_at` en ese orden, con `type` `"ANTI_THEFT_CHANGED"`, `status` `"sent"`, `created_at` 1800000000000 e `id` ≥ 1. | Orden de campos (se compara el texto); sin `reason`, `active`, `ends_at`. |
| TC-079 | FR-ANTITHEFT-048; UC-ATTRACK-001 | Integración, contrato §2 | Given conexión cerrada y reloj en 1800000100000. When el panel activa y luego el device pide `GET /commands/{device}`. Then el cuerpo es `{"commands": [{"id": N, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000100000}]}` con N igual al id del comando guardado. | Un solo elemento; `pending` nunca visible. |
| TC-080 | FR-ANTITHEFT-044, FR-ANTITHEFT-045, FR-ANTITHEFT-046; UC-ANTITHEFT-010 | Integración, contrato §2 | Given device. When el panel activa (`201`), el device activa de nuevo (`200`), el panel renueva (`200`), desactiva (`200`), renueva (`409`), activa un device inexistente (`404`), y la base falla en una activación (`503`); tras cada paso el device confirma el aviso `ok`. Then solo los pasos `201`, renovar `200` y desactivar `200` crean un comando nuevo; los demás no. | Cada código de respuesta; confirmar entre pasos para aislar la regla de un solo `pending`. |
| TC-081 | FR-ANTITHEFT-049, FR-ANTITHEFT-050; UC-ANTITHEFT-010 | Integración, contrato §2/§6 | Given un `ANTI_THEFT_CHANGED` en `sent` (no confirmado). When el panel renueva. Then se crea otro con `id` distinto (`sent` no cuenta como `pending`). When otro cambio con el anterior ya `ok` y otro `error`. Then también se crea uno nuevo cada vez. | `sent`, `ok` y `error` no bloquean. |
| TC-082 | FR-ANTITHEFT-048; UC-ANTITHEFT-010 | Integración, contrato §6 | Given activación hecha y consulta del device tras recibir el aviso. When el panel renueva y el device consulta justo después de recibir el aviso. Then el `ends_at` de la consulta es el de la renovación ya confirmada (el cambio y su comando se confirman juntos antes de empujar el comando). | Orden comando antes que estado. |
| TC-083 | FR-ANTITHEFT-048; UC-ANTITHEFT-005 | Integración, contrato §3 | Given un `ANTI_THEFT_CHANGED` `sent` con id 7 (literal del ejemplo si el id coincide, si no su id real). When el device envía `{"id": 7, "status": "ok"}` por la conexión y por `POST /commands/{device}/ack`. Then queda `ok`; repetir `ok` se acepta sin cambio; enviar `error` después da `409`; un id inexistente da `404`. | Ack repetido; estado final contrario; id desconocido. |
| TC-084 | FR-ANTITHEFT-048; UC-ATTRACK-005 | Integración, contrato §3 | Given un `ANTI_THEFT_CHANGED` `pending` que nunca se entregó. When el device envía el ack `ok` de su id por HTTP. Then se rechaza (solo un `sent` toma ack) y el comando sigue `pending`. | Ack de un `pending`. |
| TC-085 | FR-TRKSTATUS-022; UC-TRKSTATUS-007 | Integración, contrato §4 | Given device. When llega el lote de ejemplo del contrato (fix `fx-0001` lat 10.0, lon 20.0, acc 5.0, ts 1800000030000, prov `fused`; muestra `sm-0001`, batería 80 sin carga, red wifi −60, `tracking` `anti_theft`). Then `200` con el cuerpo exacto `{"fixes": ["fx-0001"], "samples": ["sm-0001"]}`; el fix y la muestra quedan guardados. | Ejemplo literal. |
| TC-086 | FR-TRKSTATUS-022; UC-TRKSTATUS-007 | Integración, contrato §4 | Given el lote del TC-085 con `"tracking": {"state": "anti_theft", "since": 1800000000000}`. When llega. Then `400` y no se guarda nada (ni el fix `fx-0001` ni la muestra `sm-0001`). | Lote entero inválido. |
| TC-087 | FR-TRKSTATUS-023; UC-TRKSTATUS-007 | Integración, contrato §4 (panel) | Given el lote del TC-085 guardado y el contacto del device a 1800000031000. When el panel (listener del panel) pide `GET /status/{device}`. Then `last_contact` es 1800000031000 y `sample.tracking` es exactamente `{"state": "anti_theft"}` sin `since`; la misma ruta no existe en el listener del device y las rutas del device no existen en el del panel. | Ruta solo en su listener. |
| TC-088 | FR-ATTRACK-013; UC-ATTRACK-002 | Integración, contrato §5 | Given un lote con 4 fixes sin muestra, mismas coordenadas ficticias, ids propios, enviados en orden desordenado. When el panel pide `GET /locations/{device}?from&to`. Then los 4 vuelven ordenados por `ts` creciente y no se funden. | Fixes sin muestra; orden. |

## Trazabilidad

| Requisito | Casos |
|---|---|
| FR-ANTITHEFT-017 | TC-024, TC-074, TC-075, TC-076, TC-077 |
| FR-ANTITHEFT-018 | TC-025, TC-026, TC-074 |
| FR-ANTITHEFT-044 | TC-001, TC-002, TC-005, TC-024, TC-073, TC-080 |
| FR-ANTITHEFT-045 | TC-003, TC-005, TC-025, TC-080 |
| FR-ANTITHEFT-046 | TC-004, TC-005, TC-026, TC-080 |
| FR-ANTITHEFT-047 | TC-008, TC-009, TC-010, TC-077 |
| FR-ANTITHEFT-048 | TC-001, TC-011, TC-012, TC-024, TC-073, TC-078, TC-079, TC-082, TC-083, TC-084 |
| FR-ANTITHEFT-049 | TC-005, TC-006, TC-007, TC-081 |
| FR-ANTITHEFT-050 | TC-013, TC-014, TC-081 |
| FR-ANTITHEFT-051 | TC-015 |
| FR-ATTRACK-010 | TC-022 |
| FR-ATTRACK-013 | TC-022, TC-023, TC-024, TC-088 |
| FR-ATTRACK-025, FR-ATTRACK-026 | TC-024 (lado server del aviso y del estado) |
| FR-TRKSTATUS-022 | TC-016, TC-017, TC-018, TC-085, TC-086 |
| FR-TRKSTATUS-023 | TC-019, TC-021, TC-026, TC-087 |
| FR-TRKSTATUS-025 | TC-021 |
| FR-TRKSTATUS-026 | TC-016, TC-017, TC-019, TC-020, TC-021 |

Casos de uso: UC-ANTITHEFT-010 (TC-001 a TC-007, TC-013 a TC-015, TC-073, TC-080 a TC-082), UC-ANTITHEFT-011 (TC-008 a
TC-012), UC-ATTRACK-001 (TC-024, TC-074, TC-078, TC-079), UC-ATTRACK-002 (TC-022, TC-023, TC-088), UC-ATTRACK-003
(TC-025), UC-ATTRACK-004 (TC-026), UC-ATTRACK-005 (TC-076, TC-077, TC-084), UC-TRKSTATUS-007 (TC-016 a TC-021,
TC-085 a TC-087).

El recorrido completo con el locator no puede verificarse en este componente: el locator corre en su propio pipeline
y los contratos de arriba son lo que las dos partes comparten.
