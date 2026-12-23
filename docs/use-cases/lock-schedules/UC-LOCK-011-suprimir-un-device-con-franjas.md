# UC-LOCK-011: Suprimir un device con franjas y estado de bloqueo

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Persona del panel (suprime el device, UC-DELETE-001); operador (vuelve a darlo de alta).

## Precondiciones

- El device tiene franjas, estado de bloqueo y quizá una orden manual en vigor, y puede suprimirse (FR-DELETE).

## Flujo principal

1. La persona suprime el device.
2. El server borra con él las franjas, el estado de bloqueo, el estado deseado y la orden manual en vigor.
3. El server deja de crear comandos de franjas para ese device.
4. El operador da de alta de nuevo el mismo id con `device add`.
5. El device nuevo empieza sin franjas, sin orden manual y con `{"state": "NORMAL", "origin": null, "since": null,
   "desired": "NORMAL"}`.

## Flujos alternativos

- **A1. Supresión rechazada** (paso 1): si no se puede suprimir (UC-DELETE-002), nada de esto cambia.

## Flujos de error

- **E1. Fallo de la base de datos** (paso 2): sigue las reglas de la supresión; no queda un device a medio borrar.

## Postcondiciones

- No queda ningún dato de bloqueo del device suprimido.

## Requisitos cubiertos

FR-LOCK-023.
