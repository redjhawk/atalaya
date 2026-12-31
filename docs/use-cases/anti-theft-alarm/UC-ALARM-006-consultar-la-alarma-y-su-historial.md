# UC-ALARM-006: Consultar la alarma actual y el historial de alarmas

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142).

## Actor

Persona del panel, con su sesión.

## Precondiciones

- El device está dado de alta.

## Flujo principal

1. La persona del panel pide `GET /anti-theft/{device}/alarm`.
2. El server responde `200` con `{"alarm": <alarma actual>}`, la más reciente por `requested_at` y, a igualdad, por `id`;
   o `{"alarm": null}` sin ninguna (FR-ALARM-034).
3. Pide `GET /anti-theft/{device}/alarms`: `200` con `{"alarms": [...]}`, todas las del device de todas sus
   activaciones, de la más reciente a la más antigua, cada una con `activation_id`, quién la pidió, `started_at`,
   `ended_at`, `stop_reason` y `pin_failures`; `{"alarms": []}` sin ninguna (FR-ALARM-035).
4. Lo devuelto coincide con la última respuesta de hacer sonar o parar y con los acks e informes aceptados
   (FR-ALARM-036). Las consultas no cambian nada.

## Flujos alternativos

- **A1. Objeto activación**: el de `FR-ANTITHEFT` (también en `history`) sigue con sus seis campos; la alarma no se añade
  (FR-ALARM-037).
- **A2. Otros devices**: no aparecen alarmas de otro device (FR-ALARM-039).
- **A3. Campos de la alarma**: exactamente los de FR-ALARM-001.

## Flujos de error

- **E1. Device inexistente**: `404` (FR-ALARM-038).
- **E2. Fallo de la base de datos**: `503` (FR-ALARM-040).

## Postcondiciones

- Ninguna: son consultas.

## Requisitos cubiertos

FR-ALARM-001, FR-ALARM-034 a FR-ALARM-039, FR-ALARM-040.
