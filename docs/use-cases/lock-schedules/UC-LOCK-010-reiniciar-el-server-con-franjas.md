# UC-LOCK-010: Reiniciar el server con franjas y órdenes manuales

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Operador (reinicia el server); el server actúa solo.

## Precondiciones

- Hay devices con franjas habilitadas y, quizá, una orden manual en vigor.

## Flujo principal

1. El server se para y vuelve a arrancar.
2. Al arrancar, por cada device calcula el estado deseado actual.
3. Si hubo uno o más cambios de franja mientras estaba parado y el estado deseado difiere del último anterior a
   pararse, crea como mucho un comando `LOCK`/`UNLOCK` con `reason` `schedule` para ese device.
4. Una orden manual en vigor sin cambio de franja intermedio se conserva.

## Flujos alternativos

- **A1. Sin cambio de franja mientras estaba parado** (paso 3): no crea ningún comando.
- **A2. Cambio de franja mientras estaba parado con orden manual** (paso 4): la orden manual termina igualmente y el
  estado deseado vuelve al de las franjas.

## Flujos de error

- **E1. Fallo al crear los comandos** (paso 3): se reintenta como en UC-LOCK-005 E1.

## Postcondiciones

- Cada device tiene como mucho un comando nuevo; su estado deseado es el correcto al arrancar.

## Requisitos cubiertos

FR-LOCK-034, FR-LOCK-050, FR-LOCK-059.
