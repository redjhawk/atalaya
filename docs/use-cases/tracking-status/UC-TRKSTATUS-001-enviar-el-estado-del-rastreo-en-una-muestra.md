# UC-TRKSTATUS-001: Enviar el estado del rastreo en una muestra

Especificación: `docs/specifications/tracking-status/functional.md` (issue #86; lote:
`docs/specifications/telemetry-batch/functional.md`).

## Actor

**Device**, a través del locator, por el device API (puerto 8080), tras mTLS en el edge.

## Precondiciones

- El device de ejemplo `dev-ejemplo-1` está dado de alta con su huella y no está revocado.
- El edge reenvía la huella del certificado de cliente en la cabecera configurada.
- El server no ha recibido antes la muestra `sample-0003`.

## Flujo principal

1. El locator envía en `POST /telemetry/dev-ejemplo-1` un lote con esta muestra (valores ficticios):

   ```json
   { "id": "sample-0003", "ts": 1700000900000,
     "battery": { "level": 12, "charging": false },
     "network": { "type": "mobile" },
     "tracking": { "state": "reduced" } }
   ```

2. El server comprueba la identidad del device y valida el lote completo, incluido `tracking`: `state` es uno de
   `moving`, `still`, `reduced` o `no_permission`, y `since` falta porque el estado no es `still`.
3. El server guarda la muestra con su batería, su red y su estado del rastreo, con los valores recibidos
   (FR-TRKSTATUS-002).
4. El server responde `200` con el ID de la muestra en `samples`, como con cualquier lote (FR-TELEMETRY-BATCH-001).

## Flujos alternativos

- **A1. Estado quieto**: la muestra trae `"tracking": { "state": "still", "since": 1700000300000 }`. El server la acepta
  y guarda `state` y `since` con esos valores (FR-TRKSTATUS-002).
- **A2. Locator antiguo**: la muestra no trae `tracking`. El server guarda el lote y responde exactamente igual que antes
  de este cambio (FR-TRKSTATUS-001).
- **A3. Campos desconocidos dentro de `tracking`**: la muestra trae `"tracking": { "state": "moving", "extra": 1 }`. El
  server ignora `extra`, acepta el lote y guarda solo `state`.
- **A4. Reenvío con otro estado**: el locator reenvía `sample-0003` (ya recibida) con `"tracking": { "state": "moving" }`
  o sin `tracking`. El server lo confirma con `200` y la muestra guardada conserva `reduced`, el estado de la primera vez
  (FR-TRKSTATUS-004, FR-TELEMETRY-BATCH-005).

## Flujos de error

- **E1. `tracking` inválido**: una muestra del lote trae un `tracking` que no es un objeto, sin `state`, con un `state`
  desconocido (p. ej. `"paused"`), `still` sin `since`, `since` no entero o no mayor que 0, o `since` con un estado que
  no es `still` (p. ej. `moving` con `since`). El server responde `400` con un mensaje que nombra el campo con la
  posición de la muestra y la regla incumplida, y no guarda nada del lote, ni siquiera los fixes y muestras válidos
  (FR-TRKSTATUS-003, FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008).
- **E2. Identidad no superada**: el server responde el `401` de siempre y no guarda nada, como en UC-TELEMETRY-BATCH-001
  E1.

## Postcondiciones

- **Éxito**: la muestra queda guardada con el estado del rastreo que trajo, o sin estado si no lo trajo; una muestra ya
  recibida no cambia.
- **Rechazo**: no se guarda ningún fix ni ninguna muestra del lote.

## Requisitos cubiertos

FR-TRKSTATUS-001, FR-TRKSTATUS-002, FR-TRKSTATUS-003, FR-TRKSTATUS-004.
