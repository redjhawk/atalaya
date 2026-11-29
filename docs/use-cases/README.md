# Casos de uso

## telemetry-batch

Especificación: [telemetry-batch](../specifications/telemetry-batch/functional.md).

- [UC-TELEMETRY-BATCH-001](telemetry-batch/UC-TELEMETRY-BATCH-001-enviar-lote.md): el device envía un lote de fixes y muestras; éxito, rechazo y `503`.
- [UC-TELEMETRY-BATCH-002](telemetry-batch/UC-TELEMETRY-BATCH-002-reenviar-lote-tras-ack-perdido.md): el device reenvía un lote tras perder el ack, completo o en parte, sin duplicar.
- [UC-TELEMETRY-BATCH-003](telemetry-batch/UC-TELEMETRY-BATCH-003-consultar-contrato-del-lote.md): el desarrollador del locator consulta el contrato del lote en `server/README.md`.
