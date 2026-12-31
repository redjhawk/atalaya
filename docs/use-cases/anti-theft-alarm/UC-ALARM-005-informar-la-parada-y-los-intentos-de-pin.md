# UC-ALARM-005: El device informa de la parada y de los intentos de PIN fallidos

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142).

## Actor

Device (simulado), por el device API con su identidad (ADR 0003).

## Precondiciones

- El device tiene una alarma con su `SOUND_ALARM` entregado.

## Flujo principal

1. El device envía `POST /anti-theft-alarm/{device}/reports` con `{"alarm_id", "type": "STOPPED", "reason"}`, con `reason`
   `timeout`, `pin` o `mode_ended`.
2. Con la alarma en `ringing` (o `pending` con su `SOUND_ALARM` entregado), el server la deja `stopped` con ese
   `stop_reason` y `ended_at` la hora de recepción, y responde `200` con `{"alarm_id", "status": "stopped"}`
   (FR-ALARM-024).
3. Sus comandos aún `pending` quedan anulados (FR-ALARM-022).
4. El device envía `{"alarm_id", "type": "PIN_FAILED", "at"}`: el server añade el intento a `pin_failures` sin cambiar el
   estado y responde `200` con el estado de la alarma (FR-ALARM-026).
5. Los informes no cambian el último contacto (FR-ALARM-029).

## Flujos alternativos

- **A1. `STOPPED` repetido sobre una alarma ya `stopped`**: `200` con el mismo objeto, sin cambios; gana el primer
  motivo (FR-ALARM-025).
- **A2. `PIN_FAILED` repetido con el mismo `at`**: no añade otro (FR-ALARM-026).
- **A3. `PIN_FAILED` sobre una alarma terminada**: se añade; es lo único que una alarma terminada admite
  (FR-ALARM-023, FR-ALARM-026).

## Flujos de error

- **E1. `STOPPED` sobre una alarma en `error` o con el `SOUND_ALARM` sin entregar; `PIN_FAILED` con el `SOUND_ALARM` sin
  entregar**: `409`, sin cambios (FR-ALARM-025, FR-ALARM-026).
- **E2. Cuerpo inválido** (no JSON, `alarm_id` no entero ≥ 1, `type` desconocido, `reason` ausente o distinto de
  `timeout`/`pin`/`mode_ended`, `at` no entero ≥ 0): `400`, sin cambios (FR-ALARM-027).
- **E3. `alarm_id` inexistente o de otro device**: `404`, idéntico en ambos casos (FR-ALARM-028).
- **E4. Identidad incorrecta** (sin huella, desconocida, de otro device, device inexistente o revocado): `401` idéntico
  al de `POST /telemetry/{device}`, antes de mirar el cuerpo (FR-ALARM-029).
- **E5. Fallo de la base de datos**: `503`, sin cambios a medias (FR-ALARM-040).

## Postcondiciones

- La alarma queda `stopped` con el motivo informado y sus intentos de PIN fallidos registrados.

## Requisitos cubiertos

FR-ALARM-022 a FR-ALARM-029, FR-ALARM-040.
