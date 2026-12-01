# Locator: fix one-shot con tiempo límite, alternativa y caché del último fix

Origen: issue #26 (padre #1, sobre #25). Descripción hecha suya por el owner y respuestas a las preguntas en los
comentarios de la issue. Formato de la caché y disparo por shell: `README-telemetria-ubicacion.md` §2.1 («Comportamiento
del fix», «Robustez del fix», «Formato de salida (`last.json`)») y §2.2 («Disparo de ubicación»). Conversión de una
lectura en un fix: FR-LOCSTATUS-012, corregido por esta issue.

## Propósito

Cuando se pide un **fix one-shot**, el locator devuelve siempre un **reporte** en un tiempo acotado, aunque la fuente de
alta precisión no responda (interior, arranque en frío): con el mejor fix que tenga, o sin ubicación, pero siempre con
batería y red. El último resultado queda en la **caché del último fix**, que el agente puede leer con root. En el
device, el one-shot se pide arrancando el **servicio de ubicación** del locator desde un shell root.

## Actores

- **Locator**: pide el fix, produce el reporte y escribe la caché.
- **Agente** (o el operador con un shell root): arranca el servicio de ubicación y lee la caché del último fix.
- **Persona del device**: ve la notificación del servicio, que dice «Obteniendo la ubicación» mientras dura el
  one-shot.

## Alcance

- Servicio de ubicación que se arranca con `am start-foreground-service -n com.jorge.locator/.LocationService`, hace
  un fix one-shot y escribe la caché.
- Petición de un fix one-shot con un tiempo límite total de 30 s.
- Alternativa: última posición conocida reciente o ubicación por red.
- Reporte sin ubicación cuando no hay ninguna posición.
- Muestra (batería y red) en cada reporte.
- Caché del último fix (`last.json`) con el formato del README.
- `ts` de un fix igual a la hora de la propia lectura (corrección de FR-LOCSTATUS-012).
- Tests de JVM de los tres casos con fuente de ubicación simulada y reloj inyectado.

## Exclusiones

- Enviar el reporte al server, la cola offline y el ID de cliente de fixes y muestras: otras issues.
- Recibir `REQUEST_LOCATION` por la conexión de comandos o por la cola de comandos.
- Rastreo continuo; el servicio no sigue pidiendo fixes después del one-shot.
- Pedir permisos de ubicación o de notificaciones: si la ubicación no está concedida, la fuente no da posiciones y se
  aplica FR-ONESHOT-005.
- La pantalla de estado no cambia: «Último fix» sigue mostrando «sin datos» (FR-LOCSTATUS-006).
- Server y agente (el script del agente que arranca el servicio es otra issue).

## Reporte

- **FR-ONESHOT-001**: Cada fix one-shot produce exactamente un reporte, como mucho 30 s después de pedirse según el
  reloj. Los 30 s son el **tiempo límite** total del one-shot, alternativa incluida, y son fijos. Un reporte contiene
  como mucho un fix y siempre una muestra.
- **FR-ONESHOT-002**: Cuando la fuente de alta precisión da una lectura dentro del tiempo límite, el reporte lleva un
  fix con los cinco campos del glosario, con `lat`, `lon`, `acc`, `prov` y `ts` iguales a los de la lectura
  (FR-LOCSTATUS-012), y se produce en ese momento, sin esperar al tiempo límite. No se usa la alternativa.
- **FR-ONESHOT-003**: Cuando la fuente de alta precisión no da una lectura dentro del tiempo límite, el reporte usa la
  alternativa, en este orden:
  1. la última posición conocida, si existe y su antigüedad no supera 2 minutos;
  2. si no, la ubicación por red obtenida dentro del tiempo límite;
  3. si tampoco hay, el reporte sale sin fix (FR-ONESHOT-005).

  La antigüedad de la última posición conocida es la hora del reloj al aplicar la alternativa menos el `ts` de esa
  posición. Una posición con exactamente 2 minutos de antigüedad se usa; una con más, no.

  Que la fuente de alta precisión responda sin posición o con un error dentro del tiempo límite cuenta igual que no
  responder, y la alternativa se aplica en ese momento, sin esperar al tiempo límite; si entonces no hay última
  posición conocida reciente, el locator espera la ubicación por red como mucho hasta el tiempo límite.
- **FR-ONESHOT-004**: Un fix obtenido de la alternativa lleva `lat`, `lon`, `acc`, `ts` y `prov` iguales a los de la
  posición usada, sin cambiarlos. Su `prov` indica de dónde salió: el de la última posición conocida es el que esa
  posición ya tenía (`gps`, `fused` o `network`), y el de la ubicación por red es `network`.
- **FR-ONESHOT-005**: Cuando no hay lectura de alta precisión a tiempo ni ninguna posición en la alternativa, el
  reporte sale sin fix y con su muestra. No es un error: el locator no reintenta ni avisa a la persona del device más
  allá de la notificación de FR-ONESHOT-019.
- **FR-ONESHOT-006**: La muestra del reporte tiene `ts` igual a la hora del reloj al producir el reporte, batería
  (`level` entero de 0 a 100, `charging` booleano) y red (`type` `wifi`, `mobile` o `none`; `signal` entero de -150 a 0
  en dBm, opcional con `wifi` y `mobile` y ausente con `none`), con las mismas reglas que una muestra del lote
  (`docs/specifications/telemetry-batch/functional.md`). La muestra está en el reporte en los tres casos: fix a tiempo,
  fix de la alternativa y sin fix.
- **FR-ONESHOT-007**: El reporte nunca contiene el nombre de la red WiFi (SSID) ni otro identificador de red.

## Caché del último fix

- **FR-ONESHOT-008**: Tras cada reporte con fix, el locator escribe la caché del último fix: el fichero `last.json` en
  el almacenamiento privado de la app (`/data/data/com.jorge.locator/files/last.json`), con un objeto JSON de
  exactamente cinco campos, `lat`, `lon`, `acc`, `ts` y `prov`, con los valores del fix. Ejemplo con valores
  ficticios: `{ "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }`.
- **FR-ONESHOT-009**: Tras cada reporte sin fix, la caché del último fix contiene exactamente `{ "error": "no_fix" }`,
  como dice el README, y ya no contiene el fix anterior.
- **FR-ONESHOT-010**: Cada escritura sustituye entera a la anterior. Quien lee la caché en cualquier momento obtiene el
  contenido completo de la escritura anterior o el de la nueva, nunca un fichero a medias ni vacío.
- **FR-ONESHOT-011**: La caché queda en el almacenamiento privado de la app: otras apps sin root no pueden leerla.
- **FR-ONESHOT-012**: Si la caché no se puede escribir, el reporte se produce igual, con su fix o sin él, y el one-shot
  termina igual (FR-ONESHOT-019). Corregido por #30: el servicio vuelve al reposo, no se detiene (FR-FGSERVICE-016).

## Servicio de ubicación

- **FR-ONESHOT-018**: Arrancar el servicio de ubicación del locator desde un shell root con
  `am start-foreground-service -n com.jorge.locator/.LocationService` pide un fix one-shot. El locator no necesita
  estar abierto ni haberse abierto antes.
- **FR-ONESHOT-019**: Mientras dura el one-shot, Android muestra una notificación del locator, en español, que indica
  que está obteniendo la ubicación. Al terminar el one-shot (reporte producido y caché escrita o intentada), el
  servicio vuelve al reposo y sigue funcionando con su notificación «Atalaya activo» (corregido por #30:
  FR-FGSERVICE-012 y FR-FGSERVICE-016; sin permiso de ubicación o de notificaciones, FR-FGSERVICE-018 y
  FR-FGSERVICE-019).
- **FR-ONESHOT-020**: En el device, la fuente de alta precisión, la última posición conocida y la ubicación por red
  salen de Google Play services cuando está disponible en el device, y de la API de ubicación de la plataforma Android
  cuando no lo está. El comportamiento del one-shot (tiempo límite, alternativa, reporte y caché) es el mismo con las
  dos.
- **FR-ONESHOT-021**: Arrancar el servicio mientras otro one-shot está en curso no inicia otro: la petición queda
  atendida por el one-shot en curso, que produce un único reporte y una única escritura de la caché.

## Tests de JVM

- **FR-ONESHOT-013**: Los tres casos (fix a tiempo, fix de la alternativa, sin fix) se prueban en la JVM con una fuente
  de ubicación simulada, un reloj inyectado y una batería y red simuladas, sin device ni emulador. Cada test comprueba
  los campos del fix (o su ausencia) y la muestra del reporte.
- **FR-ONESHOT-014**: El caso de una fuente de alta precisión que nunca responde termina sin esperar tiempo real: el
  paso del tiempo límite y la antigüedad de la última posición conocida se miden con el reloj inyectado.
- **FR-ONESHOT-015**: Los tests comprueban el contenido de la caché del último fix tras un reporte con fix
  (FR-ONESHOT-008) y tras uno sin fix (FR-ONESHOT-009).
- **FR-ONESHOT-016**: Las coordenadas, niveles de batería y señales de los tests son ficticios.
- **FR-ONESHOT-022**: La alternativa se prueba en sus dos ramas: última posición conocida de exactamente 2 minutos (se
  usa) y de más de 2 minutos con ubicación por red disponible (se usa la de red, con `prov` `network`).

## Documentación

- **FR-ONESHOT-017**: `apps/locator/README.md` describe el fix one-shot (cómo arrancar el servicio de ubicación,
  tiempo límite de 30 s, orden de la alternativa, reporte sin ubicación) y la ruta y el formato de la caché del último
  fix, con y sin fix.
- **FR-ONESHOT-023**: La lista de comprobación manual de `apps/locator/README.md` añade: arrancar el servicio desde un
  shell root, ver la notificación mientras dura y cómo vuelve a «Atalaya activo» al terminar (corregido por #30), y
  leer `last.json` con root (con un fix al aire libre; con `{ "error": "no_fix" }` con la ubicación del device
  desactivada).

## Flujos

- **Fix a tiempo**: el agente arranca el servicio; aparece la notificación; la fuente de alta precisión responde dentro
  de los 30 s; el reporte lleva ese fix y la muestra; `last.json` contiene ese fix; la notificación vuelve a «Atalaya
  activo» (FR-FGSERVICE-012).
- **Alternativa**: la fuente de alta precisión no responde a tiempo; el reporte lleva la última posición conocida de
  hasta 2 minutos o, si no, la ubicación por red, con su `prov`, y la muestra; `last.json` contiene ese fix.
- **Sin ubicación**: ni alta precisión a tiempo ni alternativa; a los 30 s como mucho, el reporte lleva solo la
  muestra; `last.json` contiene `{ "error": "no_fix" }`.

No hay pantalla ni estados de carga: lo único visible para la persona del device es la notificación del servicio.

## Criterios de aceptación

1. Con un fix a tiempo, el reporte lleva `lat`, `lon`, `acc`, `ts` y `prov` de la lectura, y la muestra con batería y
   red.
2. Sin fix a tiempo, el reporte usa la última posición conocida de hasta 2 minutos o, si no, la de red, con su `prov`,
   y la muestra; todo dentro de 30 s desde la petición.
3. Sin ninguna posición, el reporte sale sin fix, con batería y red.
4. `last.json` contiene el último fix con exactamente los cinco campos, o `{ "error": "no_fix" }` sin fix.
5. Arrancar `LocationService` desde un shell root hace el one-shot y escribe `last.json`, con Play services o sin él.
6. Los tests de JVM cubren los tres casos, las dos ramas de la alternativa y la caché sin esperar tiempo real.
7. `apps/locator/README.md` describe el one-shot, la caché y su comprobación manual.
8. Los tests y ejemplos no contienen coordenadas reales, huellas, hostnames ni credenciales.
