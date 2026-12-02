# UC-RETENTION-004 Reenvío de datos antiguos

Especificación: `docs/specifications/retention/functional.md`; el envío del lote lo describe `telemetry-batch`.

## Actor

- Principal: device, que reenvía su cola offline.
- Secundario: server, que guarda el lote y hace la purga.

## Precondiciones

- El server está en marcha con una retención válida.
- El device tiene en su cola offline un fix o una muestra cuya edad (hora del server menos `ts`) ya supera la
  retención (p. ej. un fix tomado hace 30 horas con `ATALAYA_RETENTION_HOURS=24`).

## Flujo principal

1. El device recupera la red y envía un lote con el fix o la muestra antiguos.
2. El server lo acepta, lo guarda y lo confirma como cualquier otro (`telemetry-batch`); no lo rechaza por su edad.
3. En la siguiente purga (UC-RETENTION-001), el server lo borra porque su edad supera la retención.
4. La persona del panel deja de verlo en el mapa y en el estado del device.

## Flujos alternativos

- **A1. Reenvío tras la purga**: después del paso 3 el device vuelve a enviar el mismo fix o muestra con el mismo ID de
  cliente. Como ya no está en el server, este lo guarda de nuevo y lo confirma, y la siguiente purga lo vuelve a borrar
  si sigue superando la retención.
- **A2. Reenvío antes de la purga**: antes del paso 3 el device reenvía el mismo ID de cliente; el server lo reconoce
  como reenvío y no lo guarda dos veces.

## Flujos de error

- **E1. La purga falla**: el fix o la muestra antiguos siguen guardados hasta la siguiente purga correcta
  (UC-RETENTION-001, E1).

## Postcondiciones

- Un fix o una muestra que ya superaba la retención al llegar no se conserva más de una hora después de guardarse,
  salvo que una purga falle.

## Requisitos cubiertos

FR-RETENTION-001, FR-RETENTION-004.
