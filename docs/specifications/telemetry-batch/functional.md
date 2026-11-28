# Telemetría en lote con idempotencia

Origen: issue #13 (padre #2, bloqueado por #12).

## Propósito

El locator guarda fixes y muestras en su **cola offline** cuando no tiene red y los reenvía al reconectar. Para que
esa cola sea segura, el device envía en **una sola petición** un **lote** con varios fixes y muestras, y puede
repetir la petición tras perder el ack sin que el server duplique nada.

## Actores

- **locator**: envía el lote por la API del device (`POST /telemetry/{device}`), tras mTLS en el edge.
- **server**: valida el lote, guarda lo nuevo y confirma.

## Alcance

- Recepción de un lote con cero o más fixes y cero o más muestras (al menos uno en total).
- Muestra: batería (nivel, cargando) y red (tipo y señal).
- Idempotencia por **ID de cliente**.
- Rechazo de cuerpos inválidos sin guardar nada.
- Contrato del cuerpo documentado en `server/README.md` para el locator.

## Exclusiones

- La identificación del device por huella y su alta (ADR 0003, issue #12). Aquí solo se exige que un lote que no
  supera esa identificación no guarde nada.
- Lectura de lo guardado (histórico, mapa, panel, última vez visto), retención y purga.
- Otros campos de telemetría (escaneo WiFi/celdas, pantalla, uso e inventario de apps, integridad).
- Nombre de la red WiFi (SSID) u otro identificador de red: no se recibe.
- La ruta no existe en el listener del panel.

## Formato del lote

Cuerpo JSON con dos listas opcionales; una lista ausente equivale a una lista vacía.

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
| `id` (fix y muestra) | Texto de 1 a 64 caracteres. Obligatorio. |
| `lat` | Número entre -90 y 90, ambos incluidos. Obligatorio. |
| `lon` | Número entre -180 y 180, ambos incluidos. Obligatorio. |
| `acc` | Número mayor o igual que 0, en metros. Obligatorio. |
| `ts` (fix y muestra) | Entero mayor que 0: milisegundos desde la época Unix (UTC). Obligatorio. |
| `prov` | `gps`, `fused` o `network`. Obligatorio. |
| `battery.level` | Entero entre 0 y 100, ambos incluidos (porcentaje). Obligatorio. |
| `battery.charging` | Booleano. Obligatorio. |
| `network.type` | `wifi`, `mobile` (datos móviles) o `none` (sin red). Obligatorio. |
| `network.signal` | Entero entre -150 y 0, en dBm. Opcional; debe faltar cuando `type` es `none`. |

Los campos desconocidos se ignoran.

## Requisitos

- **FR-TELEMETRY-BATCH-001**: `POST /telemetry/{device}` en el listener del device acepta un lote válido con varios
  fixes y varias muestras, y guarda cada fix y cada muestra del lote, asociados a `{device}`, con los valores
  recibidos.
- **FR-TELEMETRY-BATCH-002**: Una respuesta de éxito tiene estado `200` y un cuerpo JSON con `fixes` y `samples`:
  la lista de los `id` de los fixes y la lista de los `id` de las muestras del lote, en el orden en que llegaron.
  Incluye tanto los nuevos como los ya recibidos.
- **FR-TELEMETRY-BATCH-003**: Un fix o una muestra cuyo `id` ya recibió antes el server para el mismo device no se
  vuelve a guardar. Reenviar un lote idéntico da exactamente la misma respuesta que la primera vez y no cambia lo
  guardado.
- **FR-TELEMETRY-BATCH-004**: En un lote con parte de los `id` ya recibidos, el server guarda solo los nuevos y
  responde con todos los `id` del lote (FR-TELEMETRY-BATCH-002).
- **FR-TELEMETRY-BATCH-005**: Cuando llega de nuevo un `id` ya recibido con otros valores, el server conserva los
  valores de la primera vez y lo confirma como cualquier otro reenvío.
- **FR-TELEMETRY-BATCH-006**: Los `id` de fixes y los de muestras son independientes entre sí, y los de un device
  son independientes de los de otro: un fix y una muestra con el mismo `id`, o dos devices con el mismo `id`, se
  guardan los dos.
- **FR-TELEMETRY-BATCH-007**: Un cuerpo inválido se rechaza con estado `400` y un mensaje que nombra el primer
  problema encontrado (el campo y la regla incumplida, o que el JSON está mal formado). Es inválido un cuerpo que
  no es JSON, que incumple una regla de entrada, que no trae ningún fix ni ninguna muestra, o que repite un `id`
  dentro de la misma lista.
- **FR-TELEMETRY-BATCH-008**: Un lote rechazado no guarda nada: ni sus fixes ni sus muestras válidos. Lo mismo vale
  para un lote que el server no logra guardar entero; entonces responde con un estado `5xx`, y el device puede
  reenviar el lote completo.
- **FR-TELEMETRY-BATCH-009**: Un lote que no supera la identificación del device (ADR 0003) se rechaza y no guarda
  nada.
- **FR-TELEMETRY-BATCH-010**: `POST /telemetry/{device}` no existe en el listener del panel.
- **FR-TELEMETRY-BATCH-011**: `server/README.md` documenta el formato del lote, las reglas de entrada, la respuesta
  de éxito y la de error como contrato para el locator.

## Flujos

- **Éxito**: el locator envía su cola como un lote; el server guarda lo nuevo y responde con todos los `id`; el
  locator borra de su cola los `id` confirmados.
- **Ack perdido**: el locator no recibe la respuesta y reenvía el mismo lote; el server no duplica nada y responde
  igual que la primera vez.
- **Cuerpo inválido**: el server responde `400` con el motivo y no guarda nada; reenviar el mismo cuerpo da el
  mismo error.

## Criterios de aceptación

1. Un lote con 3 fixes y 2 muestras responde `200` con los 3 y los 2 `id`, y quedan guardados 3 fixes y 2 muestras.
2. Reenviar ese lote da la misma respuesta y siguen guardados 3 fixes y 2 muestras.
3. Un lote con 2 fixes ya recibidos y 1 nuevo guarda solo el nuevo y responde con los 3 `id`.
4. Un lote con un fix con `lat` 91 responde `400` con un mensaje que nombra `lat`, y no guarda ninguno de sus fixes
   ni muestras.
5. Un lote sin fixes ni muestras responde `400`.
6. Una muestra con `network.type` `none` y `signal` presente responde `400`.
7. Un lote con dos fixes con el mismo `id` responde `400` y no guarda nada.
8. `POST /telemetry/{device}` en el listener del panel no encuentra la ruta.
9. `server/README.md` describe el cuerpo, las reglas y las respuestas.
