# Estado del rastreo en el panel

Origen: issue #86 (parte de #79; decisión Q10 de #79). Toca el server y el locator. Se apoya en el estado del device
(`docs/specifications/device-status/functional.md`, `FR-STATUS`, #15), el lote (`docs/specifications/telemetry-batch/functional.md`,
`FR-TELEMETRY-BATCH`, #13), el rastreo continuo (`FR-TRACKING`, #83 y #100) y el rastreo reducido (`FR-LOWBATT`, #85).

Amplía:

- FR-TELEMETRY-BATCH (reglas de entrada): una muestra puede traer el campo opcional `tracking`.
- FR-STATUS-003: `sample` de `GET /status/{device}` trae `tracking` cuando la última muestra lo trajo.
- FR-STATUS-011: el bloque de estado del mapa añade la línea «Rastreo: …».
- La exclusión de `FR-TRACKING` «Muestras de batería y red en el rastreo»: el locator produce además una muestra al
  cambiar el estado del rastreo (FR-TRKSTATUS-012). Un punto del rastreo sigue siendo solo un fix.

Issue #146 añade el estado `anti_theft` (rastreo de alta frecuencia del modo antirrobo, `FR-ATTRACK`): ver «Estado
antirrobo (#146)», que corrige la lista de estados, la tabla de reglas, FR-TRKSTATUS-003, FR-TRKSTATUS-007 y la
prioridad de FR-TRKSTATUS-010.

## Propósito

Quien mira el mapa sabe si el device está en movimiento, quieto (y desde cuándo) o en rastreo reducido, y si le falta
el permiso de ubicación para rastrear.

## Actores

- **Locator**: añade el estado del rastreo a cada muestra que produce y produce una muestra al cambiarlo.
- **Server**: acepta el estado en la muestra, lo guarda y lo devuelve en `GET /status/{device}`.
- **Persona del panel**: ve la línea «Rastreo: …» en el bloque de estado del mapa.

## Alcance

- Campo `tracking` opcional en la muestra del lote, con sus reglas de entrada.
- `tracking` en `sample` de `GET /status/{device}`.
- Línea «Rastreo: …» en el bloque de estado del mapa.
- Estado del rastreo en cada muestra del locator y muestra nueva al cambiarlo.
- Tests de integración del server, tests de JVM del locator, `server/README.md` y `apps/locator/README.md`.

## Exclusiones

- Histórico de estados del rastreo: solo cuenta el de la última muestra.
- Avisos o alertas por un estado del rastreo.
- Recarga automática del bloque de estado: el estado se carga al abrir la página (FR-STATUS-018).
- Enviar algo al server cuando el servicio de ubicación no funciona: al arrancar el device o al reanudarse sin permiso
  de ubicación, el locator sigue sin hacer nada (FR-FGSERVICE-018). «sin permiso de ubicación» solo sale en las muestras
  que el locator ya produce sin ese permiso (por ejemplo, el reporte del one-shot de la orden del shell root).
- Cambios en las peticiones de ubicación, la notificación, el fix one-shot o la cola offline más allá de llevar
  muestras con el estado del rastreo.
- Mostrar el estado del rastreo en la pantalla de estado del locator.

## Definiciones

- **Estado del rastreo**: lo que el locator informa en una muestra sobre su rastreo continuo, uno de:
  - `moving`: en movimiento, en rastreo normal;
  - `still`: quieto, en rastreo normal, con `since`, la hora del reloj del locator en que pasó a quieto, en
    milisegundos desde la época Unix (UTC);
  - `reduced`: en rastreo reducido, quieto o en movimiento;
  - `no_permission`: sin permiso de ubicación (el mismo de FR-FGSERVICE-018).
- **Prioridad**: `no_permission` va antes que todos; después `reduced`; después `still` o `moving`.

## Formato en la muestra

Ejemplos (valores ficticios):

```json
{ "id": "sample-0002", "ts": 1700000600000,
  "battery": { "level": 72, "charging": false },
  "network": { "type": "wifi", "signal": -50 },
  "tracking": { "state": "still", "since": 1700000300000 } }
```

```json
{ "id": "sample-0003", "ts": 1700000900000,
  "battery": { "level": 12, "charging": false },
  "network": { "type": "mobile" },
  "tracking": { "state": "reduced" } }
```

| Campo | Regla |
| --- | --- |
| `tracking` | Objeto con `state` y, según el estado, `since`. Opcional. |
| `tracking.state` | `moving`, `still`, `reduced` o `no_permission`. Obligatorio. |
| `tracking.since` | Entero mayor que 0, en milisegundos desde la época Unix. Obligatorio con `still`; debe faltar con los demás. |

Los campos desconocidos dentro de `tracking` se ignoran, como en el resto del lote.

## Server: entrada

- **FR-TRKSTATUS-001**: Una muestra sin `tracking` se acepta como hasta ahora (locator antiguo): el lote se guarda y
  responde igual que antes de este cambio.
- **FR-TRKSTATUS-002**: Una muestra con un `tracking` que cumple las reglas se acepta, y el estado queda guardado con la
  muestra con los valores recibidos.
- **FR-TRKSTATUS-003**: Una muestra cuyo `tracking` incumple una regla (no es un objeto, falta `state`, `state` no es uno
  de los cuatro valores, `still` sin `since`, `since` no entero o no mayor que 0, o `since` con un estado que no es
  `still`) hace inválido el lote: `400` con un mensaje que nombra el campo con la posición de la muestra y la regla
  incumplida, y no se guarda nada (FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008).
- **FR-TRKSTATUS-004**: Las reglas de idempotencia no cambian: una muestra reenviada con un `id` ya recibido conserva
  el `tracking` de la primera vez, también si el reenvío trae otro `tracking` o ninguno (FR-TELEMETRY-BATCH-005).

## Server: `GET /status/{device}`

- **FR-TRKSTATUS-005**: Si la última muestra del device (definición de `FR-STATUS`) trajo `tracking`, `sample` incluye
  `tracking` con exactamente los campos que envió el device (`state` y, con `still`, `since`) y sus valores. Si la
  última muestra no lo trajo, `sample` no tiene el campo `tracking`. El resto de la respuesta no cambia (FR-STATUS-001 a
  FR-STATUS-008).
- **FR-TRKSTATUS-006**: El estado se toma solo de la última muestra: una muestra anterior con `tracking` no se usa si la
  última no lo trae.

Ejemplo de respuesta (valores ficticios):

```json
{
  "last_contact": 1700000960000,
  "sample": {
    "ts": 1700000900000,
    "battery": { "level": 12, "charging": false },
    "network": { "type": "mobile" },
    "tracking": { "state": "reduced" }
  }
}
```

## Panel: bloque de estado del mapa

- **FR-TRKSTATUS-007**: Cuando la última muestra trae `tracking`, el bloque de estado del mapa muestra, junto a la
  batería y la red, una línea que empieza por «Rastreo: » seguida de:
  - `moving`: «en movimiento»;
  - `still`: «parado desde HH:MM», con `since` en la hora local del navegador, horas de 00 a 23 y minutos con dos
    cifras (p. ej. «parado desde 10:05», «parado desde 09:30»);
  - `reduced`: «reducido (batería baja)»;
  - `no_permission`: «sin permiso de ubicación».
- **FR-TRKSTATUS-008**: Cuando la última muestra no trae `tracking`, no aparece ninguna línea «Rastreo». Tampoco aparece
  cuando no hay muestra (FR-STATUS-017), cuando el device nunca ha reportado (FR-STATUS-016), mientras carga el estado
  (FR-STATUS-019) ni si la carga falla (FR-STATUS-020).
- **FR-TRKSTATUS-009**: Como el resto del bloque de estado, la línea se carga al abrir la página y no cambia al cambiar
  de día en el mapa (FR-STATUS-018).

## Locator: estado en las muestras

- **FR-TRKSTATUS-010**: Cada muestra que produce el locator (la del reporte del one-shot y la de FR-TRKSTATUS-012) trae
  `tracking` con el estado del rastreo en el momento de producirla, aplicando la prioridad:
  1. sin permiso de ubicación → `no_permission`, sea cual sea la batería o la actividad;
  2. si no, en rastreo reducido → `reduced`, quieto o en movimiento;
  3. si no, quieto → `still` con `since`;
  4. si no → `moving`.
- **FR-TRKSTATUS-011**: `since` es la hora del reloj del locator en que el device pasó a quieto (por `STILL` o por falta
  de movimiento), y no cambia mientras siga quieto: dos muestras producidas durante la misma parada traen el mismo
  `since`. Al volver a quieto tras moverse, `since` es la hora de la nueva parada.
- **FR-TRKSTATUS-012**: Cuando el estado del rastreo que iría en una muestra cambia (de `moving` a `still`, de `still`
  a `moving`, al entrar o salir del rastreo reducido, o al perder o recuperar el permiso con el servicio funcionando),
  el locator produce una muestra con batería, red y el estado nuevo como mucho 1 min después del cambio, según el reloj.
  Un cambio que no cambia el estado de la muestra (por ejemplo, pasar a quieto en rastreo reducido) no produce muestra.
- **FR-TRKSTATUS-013**: Al arrancar el servicio de ubicación con permiso de ubicación (orden del shell, arranque del
  device o reanudación tras morir el proceso), el locator produce una muestra con el estado del rastreo inicial
  (`moving` o `reduced`, FR-TRACKING-002, FR-LOWBATT-004).
- **FR-TRKSTATUS-014**: Las muestras de FR-TRKSTATUS-012 y FR-TRKSTATUS-013 tienen su propio ID de cliente, entran en la
  cola offline y siguen sus reglas (persistencia, descarte, borrado tras la confirmación del lote, reenvío sin duplicar);
  con red, el locator intenta enviar la cola en el momento, como con un punto del rastreo (FR-TRACKING-014). Sin red se
  envían al volver la red.
- **FR-TRKSTATUS-015**: Las muestras del locator cumplen las reglas de entrada de este documento: el server nunca
  responde `400` por el `tracking` de una muestra del locator.
- **FR-TRKSTATUS-016**: Ningún log del locator contiene coordenadas (FR-TRACKING-018). Un log puede nombrar el estado
  del rastreo.

## Estado antirrobo (#146)

- **FR-TRKSTATUS-022**: `tracking.state` admite un quinto valor, `anti_theft`: el locator está en rastreo de alta
  frecuencia (`FR-ATTRACK`). Como `moving`, `reduced` y `no_permission`, va sin `since`. Una muestra con
  `{"state": "anti_theft"}` se acepta y se guarda (FR-TRKSTATUS-002); una con `anti_theft` y `since` hace inválido el
  lote con `400` (FR-TRKSTATUS-003), y un `state` fuera de los cinco valores también.
- **FR-TRKSTATUS-023**: `GET /status/{device}` devuelve `{"state": "anti_theft"}` en `sample.tracking` cuando la última
  muestra lo trajo, con las reglas de FR-TRKSTATUS-005 y FR-TRKSTATUS-006.
- **FR-TRKSTATUS-024**: La prioridad del locator (FR-TRKSTATUS-010) pasa a ser: sin permiso de ubicación →
  `no_permission`; si no, en rastreo de alta frecuencia → `anti_theft`; si no, en rastreo reducido → `reduced`
  (también con una activación conocida y la batería por debajo del 5 % sin cargar, FR-ATTRACK-022); si no, `still` con
  `since` o `moving`. Entrar o salir del rastreo de alta frecuencia es un cambio de estado de FR-TRKSTATUS-012.
- **FR-TRKSTATUS-025**: Cuando la última muestra trae `anti_theft`, el bloque de estado del mapa muestra la línea
  «Rastreo: antirrobo» (amplía FR-TRKSTATUS-007).
- **FR-TRKSTATUS-026**: Los tests de integración del server comprueban FR-TRKSTATUS-022 y FR-TRKSTATUS-023 (aceptación
  de `anti_theft`, `400` con `since`, respuesta de `GET /status/{device}`), los tests del panel comprueban
  FR-TRKSTATUS-025, y `server/README.md` añade `anti_theft` a los valores documentados del campo `tracking`
  (FR-TRKSTATUS-020).

## Tests

- **FR-TRKSTATUS-017**: Los tests de integración del server comprueban FR-TRKSTATUS-001 a FR-TRKSTATUS-006, incluida
  la respuesta de `GET /status/{device}` con cada uno de los cuatro estados, sin `tracking` y con una muestra anterior
  con `tracking` y la última sin él.
- **FR-TRKSTATUS-018**: Con fakes de la batería, del permiso de ubicación, del reconocimiento de actividad, de la fuente
  de ubicación y del reloj, y el servidor HTTP de prueba local, sin device ni emulador y sin esperar tiempo real, los
  tests de JVM del locator comprueban:
  1. al arrancar el servicio con permiso y batería normal sale una muestra con `moving`; con 10 % sin cargar, con
     `reduced` (FR-TRKSTATUS-013);
  2. al pasar a quieto sale una muestra con `still` y `since` igual a la hora del reloj del paso a quieto; un one-shot
     posterior, todavía quieto, lleva el mismo `since` (FR-TRKSTATUS-011, FR-TRKSTATUS-012);
  3. al volver a en movimiento sale una muestra con `moving` (FR-TRKSTATUS-012);
  4. al entrar en rastreo reducido sale una muestra con `reduced`; pasar a quieto en rastreo reducido no produce
     muestra; al volver a rastreo normal sale la muestra con el estado que toque (FR-TRKSTATUS-010, FR-TRKSTATUS-012);
  5. el one-shot sin permiso de ubicación lleva `no_permission`, también con batería baja (FR-TRKSTATUS-010);
  6. las muestras de cambio de estado llegan al servidor de prueba con su ID de cliente y, sin red, se envían al volver
     la red (FR-TRKSTATUS-014);
  7. el lote que envía el locator cumple las reglas de `tracking` (FR-TRKSTATUS-015).
- **FR-TRKSTATUS-019**: Los tests y ejemplos usan ids, huellas, horas y valores de ejemplo evidentes, y coordenadas
  ficticias.

## Documentación

- **FR-TRKSTATUS-020**: `server/README.md` documenta el campo `tracking` de la muestra (valores, `since`, que es
  opcional) y su presencia en `sample` de `GET /status/{device}`.
- **FR-TRKSTATUS-021**: `apps/locator/README.md` describe el estado del rastreo que envía el locator (valores,
  prioridad, cuándo produce una muestra) y añade a la lista de comprobación manual, en el device de referencia:
  - dejar el device quieto hasta que pase a quieto y abrir el mapa en el panel: «Rastreo: parado desde HH:MM» con la
    hora de la parada;
  - caminar y recargar el mapa: «Rastreo: en movimiento»;
  - `dumpsys battery set level 10` y `dumpsys battery unplug` desde un shell root y recargar el mapa: «Rastreo:
    reducido (batería baja)»; `dumpsys battery reset`;
  - revocar el permiso de ubicación y lanzar la orden del shell root de FR-FGSERVICE-005: al recargar el mapa,
    «Rastreo: sin permiso de ubicación».

## Flujos

- **En movimiento**: el locator arranca y envía una muestra con `moving`; el mapa muestra «Rastreo: en movimiento».
- **Parada**: el device pasa a quieto a las 10:05 hora local; el locator envía una muestra con `still` y esa hora; el
  mapa muestra «Rastreo: parado desde 10:05».
- **Batería baja**: el rastreo pasa a rastreo reducido; el locator envía una muestra con `reduced`; el mapa muestra
  «Rastreo: reducido (batería baja)».
- **Sin permiso**: sin permiso de ubicación, el one-shot de la orden del shell root envía su reporte con
  `no_permission`; el mapa muestra «Rastreo: sin permiso de ubicación».
- **Locator antiguo**: la última muestra no trae `tracking`; el mapa no muestra línea de rastreo.
- **Estado inválido**: un lote con `tracking.state` desconocido recibe `400` y no guarda nada.

No hay estados de carga ni mensajes de error nuevos: la línea sigue los del bloque de estado (FR-STATUS-019,
FR-STATUS-020).

## Criterios de aceptación

1. Última muestra con `still` y `since` de las 10:05 hora local → el mapa muestra «Rastreo: parado desde 10:05».
2. Última muestra sin `tracking` (locator antiguo) → el lote se acepta, `sample` no trae `tracking` y no hay línea de
   rastreo.
3. Última muestra con `no_permission` → «Rastreo: sin permiso de ubicación»; con `moving` → «Rastreo: en movimiento»;
   con `reduced` → «Rastreo: reducido (batería baja)».
4. Una muestra con `tracking.state` desconocido, `still` sin `since` o `moving` con `since` → `400` que nombra el campo,
   y no se guarda nada.
5. `GET /status/{device}` devuelve en `sample.tracking` exactamente lo que trajo la última muestra; una muestra
   anterior con `tracking` no cuenta si la última no lo trae.
6. El locator envía el estado en cada muestra con la prioridad `no_permission` > `reduced` > `still`/`moving`, y una
   muestra nueva al arrancar el servicio y al cambiar de estado (tests de FR-TRKSTATUS-018).
7. Los READMEs describen el campo y la comprobación manual (FR-TRKSTATUS-020, FR-TRKSTATUS-021).
