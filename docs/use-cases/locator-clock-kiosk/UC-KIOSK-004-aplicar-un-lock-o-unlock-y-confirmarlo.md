# UC-KIOSK-004: Aplicar un LOCK o UNLOCK y confirmarlo con el ack

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Locator; el server entrega el comando.

## Precondiciones

- El locator recibe un `LOCK` o `UNLOCK` (`reason` `schedule` o `manual`) por la conexión de comandos o en los
  pendientes que consulta al conectarse.

## Flujo principal

1. El locator pone el comando como orden en vigor, sustituyendo la anterior.
2. Aplica su estado: `LOCK` muestra el kiosko, `UNLOCK` lo quita.
3. Responde con un ack `ok` del `id` del comando, por la conexión de comandos o, si no está abierta, por HTTP.
4. La orden manda hasta el siguiente cambio de franja: con una franja de 22:00 a 07:00, un `UNLOCK` a las 23:00 quita el
   kiosko, a las 07:00 no pasa nada y a las 22:00 siguientes el kiosko vuelve; un `LOCK` a las 15:00 muestra el kiosko
   hasta las 22:00 y sigue hasta las 07:00 por la franja.

## Flujos alternativos

- **A1. `LOCK` con el kiosko visible** (paso 2): lo deja visible. **`UNLOCK` con el kiosko oculto**: no hace nada
  visible. En ambos casos hay ack `ok`.
- **A2. `LOCK` seguido de `UNLOCK`** (paso 1): el kiosko queda oculto, y al revés.
- **A3. Mismo `id` recibido otra vez** (paso 1): no se aplica de nuevo y se responde con el mismo ack.

## Flujos de error

- **E1. Android no deja mostrar el kiosko** (paso 2): el ack del `LOCK` es `error` y la orden en vigor sigue siendo
  `LOCK`; se reintenta en la siguiente reaplicación.

## Postcondiciones

- El estado del kiosko es el de la orden en vigor hasta el siguiente cambio de franja; el server ha recibido un ack.

## Requisitos cubiertos

FR-KIOSK-008, FR-KIOSK-012, FR-KIOSK-017, FR-KIOSK-018, FR-KIOSK-019, FR-KIOSK-020.
