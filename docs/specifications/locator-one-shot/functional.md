# Locator: fix one-shot con tiempo límite, alternativa y caché del último fix

Origen: issue #26 (padre #1, sobre #25). Descripción hecha suya por el owner en los comentarios de la issue. Formato de
la caché: `README-telemetria-ubicacion.md` §2.1 («Comportamiento del fix», «Robustez del fix», «Formato de salida
(`last.json`)»). Conversión de una lectura en un fix: FR-LOCSTATUS-012.

Hay preguntas abiertas en `docs/changes/2026-12-01-0003-issue-26-1-locator-fix-one-shot-con-tiempo-limit/questions.md`
(qué dispara el one-shot en esta issue, valor del tiempo límite, orden de la alternativa, `ts` de una posición de la
alternativa). Esta especificación solo contiene requisitos que no dependen de ellas.

## Propósito

Cuando se pide un **fix one-shot**, el locator devuelve siempre un **reporte** en un tiempo acotado, aunque la fuente de
alta precisión no responda (interior, arranque en frío): con el mejor fix que tenga, o sin ubicación, pero siempre con
batería y red. El último resultado queda en la **caché del último fix**, que el agente puede leer con root.

## Actores

- **Locator**: pide el fix, produce el reporte y escribe la caché.
- **Agente** (o el operador con un shell root): lee la caché del último fix.

## Alcance

- Petición de un fix one-shot con tiempo límite a la fuente de alta precisión.
- Alternativa: última posición conocida o ubicación por red.
- Reporte sin ubicación cuando no hay ninguna posición.
- Muestra (batería y red) en cada reporte.
- Caché del último fix (`last.json`) con el formato del README.
- Tests de JVM de los tres casos con fuente de ubicación simulada y reloj inyectado.

## Exclusiones

- Enviar el reporte al server, la cola offline y el ID de cliente de fixes y muestras: otras issues.
- Recibir `REQUEST_LOCATION` por la conexión de comandos o por la cola de comandos.
- Rastreo continuo.
- Pedir permisos de ubicación: si no están concedidos, la fuente no da posiciones y se aplica FR-ONESHOT-005.
- La pantalla de estado no cambia: «Último fix» sigue mostrando «sin datos» (FR-LOCSTATUS-006).
- Server y agente.

## Reporte

- **FR-ONESHOT-001**: Cada petición de fix one-shot produce exactamente un reporte. Un reporte contiene como mucho un
  fix y siempre una muestra.
- **FR-ONESHOT-002**: Cuando la fuente de alta precisión da una lectura antes del tiempo límite, el reporte lleva un
  fix con los cinco campos del glosario: `lat`, `lon`, `acc` y `prov` iguales a los de la lectura, sin cambiarlos, y
  `ts` igual a la hora del reloj en milisegundos desde la época Unix (FR-LOCSTATUS-012). No se consulta la alternativa.
- **FR-ONESHOT-003**: Cuando la fuente de alta precisión no da una lectura antes del tiempo límite, el locator deja de
  esperarla y usa la alternativa: la última posición conocida o la ubicación por red. Que la fuente de alta precisión
  responda sin posición o con un error antes del tiempo límite cuenta igual que no responder, y la alternativa se usa
  en ese momento, sin esperar al tiempo límite.
- **FR-ONESHOT-004**: Un fix obtenido de la alternativa lleva `lat`, `lon`, `acc` y `prov` iguales a los de la
  posición usada, sin cambiarlos; su `prov` es el de esa posición (`gps`, `fused` o `network`), de modo que el reporte
  indica de dónde salió.
- **FR-ONESHOT-005**: Cuando no hay lectura de alta precisión a tiempo ni ninguna posición en la alternativa, el
  reporte sale sin fix y con su muestra. No es un error: el locator no reintenta ni avisa a la persona del device.
- **FR-ONESHOT-006**: La muestra del reporte tiene `ts` igual a la hora del reloj al producir el reporte, batería
  (`level` entero de 0 a 100, `charging` booleano) y red (`type` `wifi`, `mobile` o `none`; `signal` entero de -150 a 0
  en dBm, opcional con `wifi` y `mobile` y ausente con `none`), con las mismas reglas que una muestra del lote
  (`docs/specifications/telemetry-batch/functional.md`). La muestra está en el reporte en los tres casos: fix a tiempo,
  fix de la alternativa y sin fix.
- **FR-ONESHOT-007**: El reporte nunca contiene el nombre de la red WiFi (SSID) ni otro identificador de red.

## Caché del último fix

- **FR-ONESHOT-008**: Tras cada reporte con fix, el locator escribe la caché del último fix: el fichero `last.json` en
  el almacenamiento privado de la app (`files/last.json`), con un objeto JSON de exactamente cinco campos, `lat`,
  `lon`, `acc`, `ts` y `prov`, con los valores del fix. Ejemplo con valores ficticios:
  `{ "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }`.
- **FR-ONESHOT-009**: Tras cada reporte sin fix, la caché del último fix contiene exactamente `{ "error": "no_fix" }`,
  como dice el README, y ya no contiene el fix anterior.
- **FR-ONESHOT-010**: Cada escritura sustituye entera a la anterior. Quien lee la caché en cualquier momento obtiene el
  contenido completo de la escritura anterior o el de la nueva, nunca un fichero a medias ni vacío.
- **FR-ONESHOT-011**: La caché queda en el almacenamiento privado de la app: otras apps sin root no pueden leerla.
- **FR-ONESHOT-012**: Si la caché no se puede escribir, el reporte se produce igual, con su fix o sin él.

## Tests de JVM

- **FR-ONESHOT-013**: Los tres casos (fix a tiempo, fix de la alternativa, sin fix) se prueban en la JVM con una fuente
  de ubicación simulada, un reloj inyectado y una batería y red simuladas, sin device ni emulador. Cada test comprueba
  los campos del fix (o su ausencia) y la muestra del reporte.
- **FR-ONESHOT-014**: El caso de una fuente de alta precisión que nunca responde termina sin esperar tiempo real: el
  paso del tiempo límite es simulado.
- **FR-ONESHOT-015**: Los tests comprueban el contenido de la caché del último fix tras un reporte con fix
  (FR-ONESHOT-008) y tras uno sin fix (FR-ONESHOT-009).
- **FR-ONESHOT-016**: Las coordenadas, niveles de batería y señales de los tests son ficticios.

## Documentación

- **FR-ONESHOT-017**: `apps/locator/README.md` describe el fix one-shot (tiempo límite, alternativa, reporte sin
  ubicación) y la ruta y el formato de la caché del último fix, con y sin fix.

## Flujos

- **Fix a tiempo**: se pide un fix; la fuente de alta precisión responde dentro del tiempo límite; el reporte lleva ese
  fix y la muestra; `last.json` contiene ese fix.
- **Alternativa**: la fuente de alta precisión no responde a tiempo; el reporte lleva el fix de la alternativa, con su
  `prov`, y la muestra; `last.json` contiene ese fix.
- **Sin ubicación**: ni alta precisión a tiempo ni alternativa; el reporte lleva solo la muestra; `last.json` contiene
  `{ "error": "no_fix" }`.

No hay pantalla ni estados de carga: el one-shot no es visible para la persona del device.

## Criterios de aceptación

1. Con un fix a tiempo, el reporte lleva `lat`, `lon`, `acc`, `ts` y `prov`, y la muestra con batería y red.
2. Sin fix a tiempo, el reporte usa la última posición conocida o la de red, con su `prov`, y la muestra.
3. Sin ninguna posición, el reporte sale sin fix, con batería y red.
4. `last.json` contiene el último fix con exactamente los cinco campos, o `{ "error": "no_fix" }` sin fix.
5. Los tests de JVM cubren los tres casos y la caché sin esperar tiempo real.
6. `apps/locator/README.md` describe el one-shot y la caché.
7. Los tests y ejemplos no contienen coordenadas reales, huellas, hostnames ni credenciales.
