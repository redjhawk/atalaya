# UC-ALARM-008: Las rutas de la alarma existen solo en su listener

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142). Decisión: ADR 0003.

## Actor

Cualquier cliente que llama al listener equivocado.

## Precondiciones

- El server está en marcha con el device API (8080) y el panel (8081).

## Flujo principal

1. Un cliente llama en el device API a `POST /anti-theft/{device}/alarm/sound`, `POST /anti-theft/{device}/alarm/stop`,
   `GET /anti-theft/{device}/alarm` o `GET /anti-theft/{device}/alarms`, con o sin cabecera de huella.
2. El server responde `404` y no crea ni cambia nada (FR-ALARM-041).
3. Un cliente llama en el panel a `POST /anti-theft-alarm/{device}/reports`, con o sin cabecera de huella.
4. El server responde `404` y no cambia nada (FR-ALARM-042).

## Flujos alternativos

- **A1. Rutas en su listener**: ver UC-ALARM-001, UC-ALARM-002, UC-ALARM-005 y UC-ALARM-006.

## Flujos de error

- Ninguno propio: el `404` es el resultado esperado.

## Postcondiciones

- Sin alarmas ni comandos nuevos ni cambios.

## Requisitos cubiertos

FR-ALARM-041, FR-ALARM-042.
