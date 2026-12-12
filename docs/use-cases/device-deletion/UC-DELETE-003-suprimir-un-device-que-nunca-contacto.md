# UC-DELETE-003 Suprimir un device que nunca contactó

Especificación: `docs/specifications/device-deletion/functional.md`.

## Actor

Operador, en el panel tras el login del edge.

## Precondiciones

- `phone-1` se dio de alta con `device add` y nunca ha contactado (sin último contacto).

## Flujo principal

1. `device add phone-1` guarda el momento del alta con la hora del server.
2. Pasan 10 días sin que el device contacte. El listado marca `phone-1` con `deletable: true`, medido desde el
   momento del alta, y muestra **Suprimir**.
3. El operador suprime el device como en UC-DELETE-001.

## Flujos alternativos

- **A1 Alta reciente**: dado de alta hace 6 días y sin contacto, `deletable` es `false` y no hay **Suprimir**; la
  petición directa recibe `409` (UC-DELETE-002).
- **A2 Con contacto**: si el device tiene último contacto, se mide desde él y no desde el alta.
- **A3 Alta anterior a esta versión**: un device sin momento del alta toma como tal el instante en que el server
  actualizado abre la base de datos por primera vez; no es suprimible hasta 7 días después, salvo que tenga un
  último contacto más antiguo.
- **A4 Cambios de huella**: `set-fingerprint` y `revoke` no cambian el momento del alta.

## Flujos de error

- Los de UC-DELETE-001.

## Postcondiciones

- Como en UC-DELETE-001 o UC-DELETE-002, según el caso.

## Requisitos cubiertos

FR-DELETE-001, FR-DELETE-002, FR-DELETE-003, FR-DELETE-004, FR-DELETE-005.
