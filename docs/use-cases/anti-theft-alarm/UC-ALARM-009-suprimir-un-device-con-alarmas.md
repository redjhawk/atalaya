# UC-ALARM-009: Suprimir un device con alarmas

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142). Se apoya en UC-DELETE-001.

## Actor

Persona del panel, con su sesión.

## Precondiciones

- El device tiene alarmas y puede suprimirse (FR-DELETE).

## Flujo principal

1. La persona del panel suprime el device (UC-DELETE-001).
2. El server borra sus alarmas, con sus intentos de PIN fallidos, junto con el resto de sus datos (FR-ALARM-043).
3. Tras suprimirlo no queda ninguna alarma; `GET /anti-theft/{device}/alarms` da `404`.
4. Un `device add` posterior con el mismo id empieza con `{"alarms": []}`.

## Flujos alternativos

- **A1. Purga de la retención**: no borra las alarmas (FR-ALARM-043).

## Flujos de error

- **E1. Supresión rechazada** (UC-DELETE-002): no se borra ninguna alarma.

## Postcondiciones

- Ninguna alarma del device suprimido.

## Requisitos cubiertos

FR-ALARM-043.
