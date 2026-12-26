# UC-BURST-005: Suprimir un device con ráfagas

Especificación: `docs/specifications/burst-intake/functional.md` (amplía `docs/specifications/device-deletion/functional.md`).

## Actor

Persona del panel que suprime un device (UC-DELETE-001).

## Precondiciones

- El device cumple las condiciones de supresión (UC-DELETE-001) y tiene ráfagas registradas, con archivos o sin ellos.
- Otros devices tienen sus propias ráfagas.

## Flujo principal

1. La persona del panel suprime el device según UC-DELETE-001.
2. El server borra el device y todos sus datos, incluidas sus ráfagas y sus archivos, en la misma transacción.
3. El server responde como en UC-DELETE-001.

## Flujos alternativos

- **A1. Device sin ráfagas** (paso 2): la supresión sigue igual.
- **A2. Alta posterior** (UC-DELETE-005): el device dado de alta de nuevo empieza sin ráfagas.

## Flujos de error

- **E1. Supresión rechazada o fallo de la base de datos**: no se borra nada, tampoco las ráfagas ni los archivos.

## Postcondiciones

- Éxito: no queda ninguna ráfaga ni archivo del device; las de los demás devices no cambian.
- Error: las ráfagas y sus archivos siguen enteros.

## Requisitos cubiertos

FR-BURST-018.
