# UC-TELEMETRY-BATCH-002: Reenviar un lote tras perder el ack

Especificación: `docs/specifications/telemetry-batch/functional.md`.

## Actor

**Device**, a través del locator, por el device API, tras mTLS en el edge.

## Requisitos cubiertos

FR-TELEMETRY-BATCH-002, FR-TELEMETRY-BATCH-003, FR-TELEMETRY-BATCH-004, FR-TELEMETRY-BATCH-005,
FR-TELEMETRY-BATCH-012, FR-TELEMETRY-BATCH-014.

## Precondiciones

- El device está dado de alta con su huella y no está revocado.
- El locator envió un lote (UC-TELEMETRY-BATCH-001), el server lo guardó, y el locator no recibió la respuesta: sus
  fixes y muestras siguen en la cola offline.

## Flujo principal

1. El locator reenvía exactamente el mismo lote en `POST /telemetry/{device}`.
2. El server comprueba la huella y valida el lote como en UC-TELEMETRY-BATCH-001.
3. El server reconoce, para ese device, todos los ID de cliente del lote como ya recibidos y no guarda ninguno de
   nuevo.
4. El server fija el último contacto del device en el momento de esta recepción.
5. El server responde lo mismo que la primera vez: `200` con los mismos ID de cliente en el mismo orden.
6. El locator borra de su cola los ID de cliente confirmados.

## Flujos alternativos

- **A1. Lote parcial**: el lote mezcla ID de cliente ya recibidos con otros nuevos (por ejemplo, la cola creció entre
  el envío y el reenvío). El server guarda solo los nuevos y responde `200` con todos los ID del lote, en orden
  (FR-TELEMETRY-BATCH-004).
- **A2. Mismo ID con otros valores**: un fix o una muestra llega con un ID de cliente ya recibido y valores distintos.
  El server conserva los valores y el momento de recepción de la primera vez y lo confirma como cualquier otro reenvío
  (FR-TELEMETRY-BATCH-005).
- **A3. Reenvío tras sustituir la huella o reiniciar el server**: los ID de cliente ya recibidos siguen reconocidos y
  no se duplican (FR-TELEMETRY-BATCH-014).

## Flujos de error

- **E1. Identidad no superada, cuerpo inválido, fallo al guardar o petición al panel**: igual que los flujos de error
  de UC-TELEMETRY-BATCH-001; no se guarda nada y el último contacto no cambia.

## Postcondiciones

- Cada fix y cada muestra del lote está guardado una sola vez para ese device, con los valores de su primera recepción
  (FR-TELEMETRY-BATCH-003).
- El último contacto del device es el momento del reenvío (FR-TELEMETRY-BATCH-012).
