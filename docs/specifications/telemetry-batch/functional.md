# Telemetría en lote con idempotencia

Origen: issue #13 (padre #2, sobre #12). Identidad del device: `docs/specifications/telemetry-intake/functional.md` y
ADR 0003.

Issue #86 añade a la muestra el campo opcional `tracking` y sus reglas de entrada:
`docs/specifications/tracking-status/functional.md` (`FR-TRKSTATUS`).

## Propósito

El locator guarda fixes y muestras en su **cola offline** cuando no tiene red y los reenvía al reconectar. Para que
esa cola sea segura, el device envía en **una sola petición** un **lote** con varios fixes y muestras, y puede
repetir la petición tras perder el ack sin que el server duplique nada.

Este lote sustituye al cuerpo de un solo fix en `location` de #12: desde este cambio, `POST /telemetry/{device}`
solo acepta lotes.

## Actores

- **Device** (a través del locator): envía el lote por el device API, tras mTLS en el edge.
- **Server**: comprueba la huella, valida el lote, guarda lo nuevo y confirma.

## Alcance

- Recepción de un lote con fixes y muestras (al menos uno en total).
- Muestra: batería (nivel, cargando) y red (tipo y señal).
- Idempotencia por **ID de cliente**.
- Rechazo de cuerpos inválidos sin guardar nada.
- Contrato del cuerpo y de las respuestas documentado en `server/README.md` para el locator.

## Exclusiones

- Alta del device y comprobación de la huella: no cambian (`device-enrolment`, `telemetry-intake`).
- Lectura de lo guardado (histórico, mapa, panel), retención y purga.
- Otros campos de telemetría (escaneo WiFi/celdas, pantalla, uso e inventario de apps, integridad): se ignoran.
- Nombre de la red WiFi (SSID) u otro identificador de red: no se recibe ni se guarda.
- El cliente del locator.

## Formato del lote

Cuerpo JSON con dos listas, `fixes` y `samples`. Una lista ausente equivale a una lista vacía.

```json
{
  "fixes": [
    { "id": "fix-0001", "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }
  ],
  "samples": [
    {
      "id": "sample-0001",
      "ts": 1700000000000,
      "battery": { "level": 72, "charging": false },
      "network": { "type": "mobile", "signal": -90 }
    }
  ]
}
```

Los valores del ejemplo son ficticios.

## Reglas de entrada

| Campo | Regla |
| --- | --- |
| `fixes` | Lista de 0 a 500 fixes. Opcional. |
| `samples` | Lista de 0 a 500 muestras. Opcional. |
| `id` (fix y muestra) | De 1 a 64 caracteres, solo letras ASCII `A-Z` `a-z`, dígitos `0-9`, `-` y `_`. Obligatorio. |
| `lat` | Número entre -90 y 90, ambos incluidos. Obligatorio. |
| `lon` | Número entre -180 y 180, ambos incluidos. Obligatorio. |
| `acc` | Número mayor o igual que 0, en metros. Obligatorio. |
| `ts` (fix y muestra) | Entero mayor que 0: milisegundos desde la época Unix, momento de la lectura en el device. Obligatorio. |
| `prov` | `gps`, `fused` o `network`. Obligatorio. |
| `battery` | Objeto con `level` y `charging`. Obligatorio en cada muestra. |
| `battery.level` | Entero entre 0 y 100, ambos incluidos (porcentaje). Obligatorio. |
| `battery.charging` | Booleano. Obligatorio. |
| `network` | Objeto con `type` y, según el tipo, `signal`. Obligatorio en cada muestra. |
| `network.type` | `wifi`, `mobile` (datos móviles) o `none` (sin red). Obligatorio. |
| `network.signal` | Entero entre -150 y 0, ambos incluidos, en dBm. Opcional con `wifi` y `mobile`; debe faltar con `none`. |

Los campos desconocidos, en el cuerpo, en un fix o en una muestra, se ignoran. Un cuerpo de más de 1 MiB es
inválido.

## Comportamiento

### Identidad

- **FR-TELEMETRY-BATCH-009**: La identidad se comprueba como en `telemetry-intake` (FR-TELEMETRY-003,
  FR-TELEMETRY-004, FR-TELEMETRY-007): una petición que no la supera recibe `401`, el mismo `401` idéntico de
  siempre, aunque su cuerpo sea inválido, y no guarda nada.

### Éxito

- **FR-TELEMETRY-BATCH-001**: Una petición que supera la identidad y trae un lote válido se acepta, y cada fix y cada
  muestra nuevos del lote quedan guardados para ese device con los valores recibidos y el momento en que el server
  recibió la petición.
- **FR-TELEMETRY-BATCH-002**: La respuesta de éxito tiene estado `200` y un cuerpo JSON
  `{ "fixes": [...], "samples": [...] }`: los `id` de los fixes y los `id` de las muestras del lote, en el orden en
  que llegaron, tanto los nuevos como los ya recibidos. Una lista ausente en la petición sale vacía en la respuesta.
- **FR-TELEMETRY-BATCH-012**: Una petición aceptada fija el último contacto del device en el momento en que el server
  la recibió, también cuando todos sus fixes y muestras ya se habían recibido (FR-TELEMETRY-002).

### Idempotencia

- **FR-TELEMETRY-BATCH-003**: Un fix o una muestra cuyo `id` ya recibió antes el server para el mismo device no se
  vuelve a guardar. Reenviar un lote idéntico da exactamente la misma respuesta (estado y cuerpo) que la primera vez
  y no cambia los fixes ni las muestras guardados.
- **FR-TELEMETRY-BATCH-004**: En un lote con parte de los `id` ya recibidos, el server guarda solo los nuevos y
  responde con todos los `id` del lote (FR-TELEMETRY-BATCH-002).
- **FR-TELEMETRY-BATCH-005**: Cuando llega de nuevo un `id` ya recibido con otros valores, el server conserva los
  valores y el momento de recepción de la primera vez y lo confirma como cualquier otro reenvío.
- **FR-TELEMETRY-BATCH-006**: Los `id` de fixes y los de muestras son independientes entre sí, y los de un device son
  independientes de los de otro: un fix y una muestra con el mismo `id`, o dos devices con el mismo `id`, se guardan
  los dos.
- **FR-TELEMETRY-BATCH-013**: Los `id` distinguen mayúsculas de minúsculas: `fix-a` y `FIX-A` son dos fixes.
- **FR-TELEMETRY-BATCH-014**: Un `id` ya recibido sigue reconocido tras sustituir la huella del device o reiniciar el
  server.

### Rechazo

- **FR-TELEMETRY-BATCH-007**: Una petición que supera la identidad con un cuerpo inválido se rechaza con estado `400`
  y un mensaje de texto que nombra el primer problema encontrado: el campo (con su posición en la lista cuando está
  en un fix o una muestra) y la regla incumplida, o que el cuerpo no es JSON, o que es demasiado grande. Es inválido
  un cuerpo que no es JSON, que es mayor de 1 MiB, que incumple una regla de entrada, que no trae ningún fix ni
  ninguna muestra, o que repite un `id` dentro de la misma lista.
- **FR-TELEMETRY-BATCH-015**: El cuerpo de un solo fix en `location` de #12 ya no se acepta: `{ "location": {...} }`
  sin `fixes` ni `samples` es un lote sin fixes ni muestras y recibe `400`.
- **FR-TELEMETRY-BATCH-008**: Una petición rechazada, por cualquier motivo, no guarda nada (ni sus fixes ni sus
  muestras válidos) y no cambia el último contacto del device. Cuando el server no logra guardar el lote entero,
  responde `503`, no guarda nada, y el device puede reenviar el lote completo.
- **FR-TELEMETRY-BATCH-016**: Reenviar un cuerpo rechazado con `400` da el mismo `400` con el mismo mensaje.

### Listeners y contrato

- **FR-TELEMETRY-BATCH-010**: `POST /telemetry/{device}` no existe en el panel: recibe `404` con o sin cabecera de
  huella y no guarda nada (FR-TELEMETRY-008).
- **FR-TELEMETRY-BATCH-011**: `server/README.md` documenta como contrato para el locator el formato del lote, las
  reglas de entrada, los límites, la respuesta de éxito, el significado de cada estado de error y cuáles conviene
  reenviar (`401`, `503`: sí; `400`: no, el mismo cuerpo nunca se aceptará).

## Flujos

- **Éxito**: el locator envía su cola como un lote; el server guarda lo nuevo y responde `200` con todos los `id`; el
  locator borra de su cola los `id` confirmados.
- **Ack perdido**: el locator no recibe la respuesta y reenvía el mismo lote; el server no duplica nada y responde
  igual que la primera vez.
- **Cola grande**: el locator parte su cola en lotes de hasta 500 fixes y 500 muestras.
- **Cuerpo inválido**: el server responde `400` con el motivo y no guarda nada; reenviar el mismo cuerpo da el mismo
  error.
- **Server sin base de datos**: el server responde `503` y no guarda nada; el locator conserva su cola y reenvía más
  tarde.

## Criterios de aceptación

1. Un lote con 3 fixes y 2 muestras, con la huella registrada, responde `200` con los 3 y los 2 `id` en orden;
   quedan guardados 3 fixes y 2 muestras con sus valores, y el último contacto pasa a ser el momento de la recepción.
2. Reenviar ese lote da el mismo estado y el mismo cuerpo, y siguen guardados 3 fixes y 2 muestras.
3. Un lote con 2 fixes ya recibidos y 1 nuevo guarda solo el nuevo y responde con los 3 `id`.
4. Un fix reenviado con el mismo `id` y otra `lat` conserva la `lat` de la primera vez.
5. Un fix y una muestra con el mismo `id`, y dos devices que envían el mismo `id`, quedan guardados todos.
6. Un lote con un fix con `lat` 91 responde `400` con un mensaje que nombra `lat`, y no guarda ninguno de sus fixes
   ni muestras.
7. Un lote sin fixes ni muestras, un cuerpo `{ "location": {...} }`, un cuerpo no JSON y un lote con 501 fixes
   responden `400` y no guardan nada.
8. Una muestra con `network.type` `none` y `signal` presente, con `battery.level` 101, o sin `network`, responde
   `400`.
9. Un lote con dos fixes con el mismo `id` responde `400` y no guarda nada.
10. Un lote válido sin cabecera de huella o con la huella de otro device responde el `401` de siempre y no guarda
    nada; con cuerpo inválido, también `401`.
11. `POST /telemetry/{device}` en el panel responde `404` y no guarda nada.
12. `server/README.md` describe el cuerpo, las reglas, los límites y las respuestas.
13. Los tests usan huellas de ejemplo evidentes y coordenadas ficticias.
