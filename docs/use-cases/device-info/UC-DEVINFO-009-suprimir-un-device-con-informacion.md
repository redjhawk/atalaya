# UC-DEVINFO-009: Suprimir un device con información

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Persona del panel, con su sesión.

## Precondiciones

- El device tiene peticiones y respuestas de información, de cualquier antigüedad.

## Flujo principal

1. Se suprime el device (UC-DELETE-001).
2. Sus peticiones y respuestas de información se borran con él (FR-DEVINFO-033, FR-DELETE-012).
3. Un `device add` posterior con el mismo id empieza con `{"request": null, "reply": null}` y `{"replies": []}`.

## Flujos alternativos

- **A1. Purga de la retención**: no borra peticiones ni respuestas, por antiguas que sean (FR-DEVINFO-033).
- **A2. Otros devices**: sus peticiones y respuestas no cambian (FR-DEVINFO-029).

## Flujos de error

- **E1. Fallo de la base de datos**: ver UC-DELETE-001; no queda la supresión a medias.

## Postcondiciones

- No queda ninguna petición ni respuesta del device suprimido.

## Requisitos cubiertos

FR-DEVINFO-029, FR-DEVINFO-033.
