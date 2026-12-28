# UC-ANTIALERT-007: Suprimir un device con números y resultados de aviso

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- El device cumple las condiciones de supresión (`FR-DELETE`) y tiene números de aviso y resultados de avisos.

## Flujo principal

1. La persona suprime el device (`FR-DELETE`).
2. El server borra, además de lo que ya borraba, los números de aviso y los resultados de sus avisos.
3. Un `device add` posterior con el mismo id empieza con la lista vacía y sin resultados.

## Flujos alternativos

- **A1. Purga de la retención**: no borra números de aviso ni resultados de avisos.

## Flujos de error

- Los de `FR-DELETE` (rechazo por device reciente, inexistente, `503`) no cambian.

## Postcondiciones

- No queda ningún número ni resultado del device suprimido.

## Requisitos cubiertos

FR-ANTIALERT-005, FR-ANTIALERT-006.
