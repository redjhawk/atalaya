# UC-TRACKING-003: Guardar las lecturas pasivas de otras apps

Especificación: `docs/specifications/locator-tracking/functional.md`.

## Actor

Locator, sin intervención de nadie. Otra app del device pide ubicación y Android entrega la lectura también al
locator.

## Precondiciones

- El servicio de ubicación funciona; el rastreo está quieto o en movimiento.
- Hay al menos un punto del rastreo guardado.

## Flujo principal

1. Otra app (p. ej. un navegador de mapas) pide ubicación y Android obtiene una lectura.
2. Android entrega esa lectura pasiva al locator, que no la ha pedido; escucharla no es una petición activa
   (FR-TRACKING-008, FR-TRACKING-011).
3. La lectura tiene proveedor `gps`, `fused` o `network` y `lat`, `lon` y `acc` válidos (FR-TRACKING-012).
4. La lectura está a 50 m o más del último punto del rastreo guardado; el locator la guarda como punto del rastreo con
   los valores de la lectura (FR-TRACKING-011).
5. El punto entra en la cola y se envía como en UC-TRACKING-001, pasos 5 y 6 (FR-TRACKING-013, FR-TRACKING-014).
6. Si estaba en movimiento, sigue en movimiento. Si estaba quieto, el device pasa a en movimiento y el locator vuelve
   a la petición de UC-TRACKING-001, paso 2 (FR-TRACKING-026).

## Flujos alternativos

- **A1. No hay ningún punto guardado**: la primera lectura pasiva válida se guarda sin comparar distancias
  (FR-TRACKING-011).
- **A2. Lectura cercana**: en el paso 4 la lectura está a menos de 50 m del último punto; no se guarda ni entra en la
  cola, y el estado del rastreo no cambia: si estaba quieto, sigue sin peticiones activas (FR-TRACKING-011,
  FR-TRACKING-026).

## Flujos de error

- **E1. Lectura no válida**: en el paso 3 el proveedor no es `gps`, `fused` ni `network`, o faltan `lat`, `lon` o
  `acc` válidos. No se guarda (FR-TRACKING-012).

## Postcondiciones

- El server recibe como fix cada lectura pasiva válida a 50 m o más del punto anterior.
- Ninguna coordenada aparece en los logs (FR-TRACKING-018).

## Requisitos cubiertos

FR-TRACKING-008, FR-TRACKING-011, FR-TRACKING-012, FR-TRACKING-013, FR-TRACKING-014, FR-TRACKING-018,
FR-TRACKING-026.
