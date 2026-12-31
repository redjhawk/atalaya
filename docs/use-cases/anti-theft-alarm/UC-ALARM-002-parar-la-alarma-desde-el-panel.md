# UC-ALARM-002: Parar la alarma desde el panel

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142).

## Actor

Persona del panel, con su sesión. Secundario: device (simulado).

## Precondiciones

- El device tiene una activación vigente y una alarma actual en `pending` o `ringing` (UC-ALARM-001).

## Flujo principal

1. La persona del panel pide parar: `POST /anti-theft/{device}/alarm/stop`.
2. Con la alarma `ringing` (o `pending` con su `SOUND_ALARM` ya entregado), el server crea un `STOP_ALARM` en `pending`,
   fija `stop_request` a `{by: "panel", at, status: "pending"}` y responde `200` con la alarma, aún en su estado
   (FR-ALARM-014).
3. El device recibe el `STOP_ALARM` y confirma con ack `ok`: la alarma pasa a `stopped`, con `stop_reason` `panel` y
   `ended_at` la hora del ack; `stop_request.status` pasa a `ok` (FR-ALARM-017).
4. Los comandos de la alarma que sigan en `pending` quedan anulados: no se entregan y su ack recibe `404`
   (FR-ALARM-022). Una alarma terminada no vuelve a cambiar de estado, `ended_at` ni motivo (FR-ALARM-023).

## Flujos alternativos

- **A1. `SOUND_ALARM` aún sin entregar**: se anula, la alarma queda `stopped` con `panel` y `ended_at` la hora de la
  petición, sin crear `STOP_ALARM`; `200` (FR-ALARM-013).
- **A2. Ya hay un `STOP_ALARM` en `pending` o `sent`**: no se crea otro; `200` sin cambios (FR-ALARM-015).
- **A3. Ack `error` del `STOP_ALARM`**: la alarma no cambia, `stop_request.status` pasa a `error`; pulsar «Parar» otra
  vez crea un `STOP_ALARM` nuevo (FR-ALARM-015, FR-ALARM-017).
- **A4. La alarma empieza a sonar tras pedir parar**: queda `ringing` hasta el ack `ok` del `STOP_ALARM` o un informe de
  parada (FR-ALARM-018).
- **A5. Sin avisos**: parar no crea `RELOAD_ANTI_THEFT`, `ANTI_THEFT_CHANGED`, evento ni aviso (FR-ALARM-033).

## Flujos de error

- **E1. Sin activación vigente o sin alarma `pending`/`ringing`**: `409` con el texto del caso que corresponde; no se
  crea ni cambia nada (FR-ALARM-016).
- **E2. Device inexistente**: `404` (FR-ALARM-038).
- **E3. Fallo de la base de datos**: `503`; no queda un `STOP_ALARM` sin su `stop_request` (FR-ALARM-040).

## Postcondiciones

- La alarma queda `stopped` con motivo `panel`, o con una parada pedida a la espera del device.

## Requisitos cubiertos

FR-ALARM-013 a FR-ALARM-018, FR-ALARM-022, FR-ALARM-023, FR-ALARM-033, FR-ALARM-038, FR-ALARM-040.
