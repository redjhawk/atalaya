# UC-DELETE-002 Rechazar la supresión de un device reciente o inexistente

Especificación: `docs/specifications/device-deletion/functional.md`.

## Actor

Operador, que pide la supresión directamente (p. ej. `curl`) o desde un listado desactualizado. También, quien
intenta la ruta en el device API.

## Precondiciones

- `phone-1` existe y fue visto hace 6 días (o exactamente hace 7 días): no es suprimible.

## Flujo principal

1. El operador abre el listado. `GET /devices` devuelve `deletable: false` para `phone-1`.
2. La entrada de `phone-1` no muestra **Suprimir**.
3. El operador envía directamente `POST /devices/phone-1/delete` al panel.
4. El server responde `409 Conflict` y no borra ni cambia nada.

## Flujos alternativos

- **A1 Un lote concurrente**: un lote de `phone-1` se acepta a la vez que se pide su supresión. O el lote queda
  guardado y la supresión recibe `409`, o la supresión se completa y el lote recibe `401`. Nunca quedan datos de un
  device sin su alta.

## Flujos de error

- **E1 Device inexistente o ya suprimido**: `POST /devices/phone-9/delete` responde `404` y no borra nada.
- **E2 Ruta en el device API**: `POST /devices/phone-1/delete` en el listener del device API responde `404`, con
  o sin cabecera de huella, y no borra nada.
- **E3 Fallo de la base de datos**: el server responde `503`.

## Postcondiciones

- Ningún dato de ningún device cambia.

## Requisitos cubiertos

FR-DELETE-003, FR-DELETE-005, FR-DELETE-007, FR-DELETE-008, FR-DELETE-009, FR-DELETE-010, FR-DELETE-011,
FR-DELETE-015, FR-DELETE-020.
