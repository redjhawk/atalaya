# UC-LOCK-005: El server crea los comandos en cada cambio de franja

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Server, con su reloj. Sin petición de nadie.

## Precondiciones

- El device tiene franjas habilitadas guardadas, leídas en la zona de las franjas (UC-LOCK-009).

## Flujo principal

1. Llega un cambio de franja: empieza o acaba una franja habilitada del device (p. ej. lunes 22:00 en una franja de
   `22:00` a `07:00`).
2. Como mucho 1 minuto después, el server calcula el estado deseado y lo compara con el anterior.
3. Si cambió, crea un comando con `reason` `schedule`: `LOCK` si pasa a `LOCKED`, `UNLOCK` si pasa a `NORMAL`. Anula
   el `LOCK`/`UNLOCK` pendiente del tipo contrario, o no crea otro si ya hay uno del mismo tipo.
4. Si el device tiene la conexión abierta, el comando le llega por ella; si no, queda `pending` para su siguiente
   conexión o consulta HTTP.
5. A las 07:00 del martes repite el proceso con un `UNLOCK` `schedule`.

## Flujos alternativos

- **A1. Franjas solapadas o encadenadas** (paso 3): si el instante sigue cubierto (`22:00`–`07:00` y `06:00`–`08:00`),
  no hay comando a las 07:00 y hay `UNLOCK` a las 08:00. Sin cambio de estado deseado no se crea ningún
  `LOCK`/`UNLOCK`.
- **A2. Tras un bloqueo manual** (paso 3): la orden manual termina en el primer cambio de franja posterior, sea inicio
  o fin. El server crea el comando solo si el estado de las franjas difiere del de la orden: un `UNLOCK` manual a las
  23:00 no va seguido de `UNLOCK` a las 07:00, y a las 22:00 siguientes se crea `LOCK` `schedule`; un `LOCK` manual a
  las 23:00 va seguido de `UNLOCK` `schedule` a las 07:00.
- **A3. Sin franjas habilitadas** (paso 2): el estado deseado es `NORMAL` y el server no crea comandos por el paso del
  tiempo; una orden manual sigue en vigor hasta el siguiente `PUT` o la siguiente petición manual.
- **A4. Franja deshabilitada** (paso 1): no produce cambios de franja.
- **A5. Device revocado** (paso 3): se crean igualmente y quedan `pending`.

## Flujos de error

- **E1. Fallo al crear los comandos** (paso 3): el server escribe en su salida de errores que falló y por qué, sigue
  atendiendo peticiones y lo reintenta como mucho 1 minuto después, hasta crearlos.

## Postcondiciones

- El estado deseado coincide con el de las franjas (salvo orden manual en vigor) y hay un comando que lo lleva al
  device. El estado de bloqueo solo cambia con el ack (UC-LOCK-007).

## Requisitos cubiertos

FR-LOCK-014, FR-LOCK-030, FR-LOCK-032, FR-LOCK-035, FR-LOCK-036, FR-LOCK-045, FR-LOCK-046, FR-LOCK-047,
FR-LOCK-048, FR-LOCK-051, FR-LOCK-059.
