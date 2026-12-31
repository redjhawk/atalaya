# UC-ALARM-003: Caducar la orden de hacer sonar no entregada

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142).

## Actor

Server (por sí solo). Secundario: device sin red que vuelve (simulado).

## Precondiciones

- La persona del panel pidió hacer sonar (UC-ALARM-001) y el device no ha recibido el `SOUND_ALARM` (sigue `pending`).

## Flujo principal

1. Llegan 15 minutos (900 000 ms) desde `requested_at` sin que la orden se haya entregado.
2. El server anula el `SOUND_ALARM` (deja de existir; su ack recibe `404`) y pasa la alarma a `stopped` con
   `stop_reason` `expired_undelivered` y `ended_at` igual a `requested_at` + 900 000 (FR-ALARM-008).
3. El server lo registra por sí solo como mucho 1 minuto después, sin ninguna petición (FR-ALARM-009).
4. El device que vuelve a los 16 minutos no recibe la orden, ni por `GET /commands/{device}` ni por la conexión.
5. El panel muestra «Parada: caducada sin entregar».

## Flujos alternativos

- **A1. El device vuelve a los 10 minutos**: recibe la orden antes de caducar, la confirma con normalidad y la alarma
  pasa a `ringing` (FR-ALARM-009, FR-ALARM-010).
- **A2. Instante exacto de la caducidad**: tampoco se entrega (FR-ALARM-008).
- **A3. Server parado durante la caducidad**: al arrancar, la alarma aparece caducada con `ended_at` igual a
  `requested_at` + 900 000, no la hora del arranque (FR-ALARM-009).

## Flujos de error

- **E1. Ack de la orden caducada**: `404` (FR-ALARM-008, FR-ALARM-022).

## Postcondiciones

- La alarma queda `stopped` con `expired_undelivered` y no vuelve a cambiar (FR-ALARM-023).

## Requisitos cubiertos

FR-ALARM-008, FR-ALARM-009, FR-ALARM-022, FR-ALARM-023.
