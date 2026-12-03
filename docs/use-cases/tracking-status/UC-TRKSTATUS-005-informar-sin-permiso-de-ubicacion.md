# UC-TRKSTATUS-005: Informar que falta el permiso de ubicación

Especificación: `docs/specifications/tracking-status/functional.md` (issue #86; servicio:
`docs/specifications/locator-foreground-service/functional.md`).

## Actor

Agente (o el operador con un shell root). La persona del panel ve la línea «Rastreo: …» al abrir el mapa.

## Precondiciones

- Al locator le falta el permiso de ubicación y tiene permiso de notificaciones.
- La batería está en 10 % sin cargar.
- Hay red y el server acepta los lotes del device con `200`.

## Flujo principal

1. El agente ejecuta desde un shell root la orden de FR-FGSERVICE-005; el one-shot no obtiene posición
   (UC-FGSERVICE-005).
2. La muestra del reporte del one-shot trae `"tracking": { "state": "no_permission" }`: sin permiso, el estado es
   `no_permission` aunque la batería esté baja (FR-TRKSTATUS-010).
3. El reporte llega al server, que lo acepta (UC-TRKSTATUS-001).
4. La persona del panel abre el mapa del device y ve «Rastreo: sin permiso de ubicación» (UC-TRKSTATUS-003).

## Flujos alternativos

- **A1. Arranque del device o reanudación sin permiso**: el locator sigue sin hacer nada y no envía ninguna muestra; la
  línea del panel sigue con el estado de la última muestra recibida (exclusión de `tracking-status`, FR-FGSERVICE-018).

## Flujos de error

- **E1. Sin red**: el reporte queda en la cola offline y se envía al volver la red (FR-TRKSTATUS-014).

## Postcondiciones

- La última muestra del device en el server trae `no_permission`.
- No queda servicio de ubicación funcionando (UC-FGSERVICE-005).

## Requisitos cubiertos

FR-TRKSTATUS-010.
