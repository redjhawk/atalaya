# UC-LOCK-006: Aplicar al momento las franjas nuevas y avisar al device

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona guarda franjas con `PUT /policies/{device}/lock-schedules` (UC-LOCK-001), p. ej. a las 22:30 una franja de
   `22:00` a `07:00` que cubre el instante.
2. El server acepta el `PUT` y termina la orden manual en vigor: el estado deseado pasa al de las franjas nuevas.
3. Si el estado deseado cambió, el server crea en ese momento un `LOCK` `schedule` (si el instante pasa a estar
   cubierto) o un `UNLOCK` `schedule` (si deja de estarlo), con las reglas de anulación y de no duplicar.
4. El server crea un `RELOAD_LOCK_SCHEDULES` para el device, salvo que ya tenga uno `pending`.
5. Los comandos se envían por la conexión de comandos si está abierta; si no, quedan `pending`.
6. El device, al recibir `RELOAD_LOCK_SCHEDULES`, vuelve a leer sus franjas (UC-LOCK-003).

## Flujos alternativos

- **A1. Durante un `UNLOCK` manual** (paso 2): si las franjas nuevas cubren el instante, se crea un `LOCK` `schedule`.
- **A2. Sin cambio de estado deseado** (paso 3): no se crea `LOCK`/`UNLOCK`, pero sí `RELOAD_LOCK_SCHEDULES`, aunque el
  conjunto sea igual al anterior o vacío.
- **A3. Ya hay un `RELOAD_LOCK_SCHEDULES` pendiente** (paso 4): no se crea otro.

## Flujos de error

- **E1. `PUT` rechazado**: no termina la orden manual ni crea comandos (UC-LOCK-002).
- **E2. Fallo de la base de datos**: `503`; no se guardan las franjas sin sus comandos, ni al revés.

## Postcondiciones

- Éxito: las franjas nuevas mandan desde ese instante; el device recibe el aviso. El ack de `RELOAD_LOCK_SCHEDULES` no
  cambia el estado de bloqueo.

## Requisitos cubiertos

FR-LOCK-014, FR-LOCK-024, FR-LOCK-033, FR-LOCK-045, FR-LOCK-049, FR-LOCK-052, FR-LOCK-053, FR-LOCK-054.
