# UC-TRACKING-006: Pedir un fix one-shot durante el rastreo

Especificación: `docs/specifications/locator-tracking/functional.md`.

## Actor

Persona del panel (pulsa «Actualizar ahora») u operador (orden del shell root). El locator hace el fix one-shot.

## Precondiciones

- El servicio de ubicación funciona y el rastreo está quieto o en movimiento.

## Flujo principal

1. La persona del panel pulsa «Actualizar ahora» y el locator recibe `REQUEST_LOCATION` (UC-REFRESH-001).
2. La notificación pasa a «Obteniendo la ubicación» (FR-TRACKING-024).
3. El locator hace un fix one-shot con la fuente de alta precisión, inmediato, con su tiempo límite, aunque el device
   esté quieto (FR-TRACKING-016).
4. El one-shot produce su reporte, que entra en la cola como hasta ahora, y escribe `last.json` (FR-TRACKING-016).
   Ese fix no se guarda además como punto del rastreo.
5. La notificación vuelve a «Rastreo activo» (FR-TRACKING-024).
6. El rastreo sigue en el estado que corresponda: el one-shot no lo interrumpe ni lo reinicia (FR-TRACKING-001).
   Si estaba quieto, vuelve a no tener ninguna petición activa.

## Flujos alternativos

- **A1. Orden del shell root**: en el paso 1 el operador pide el fix desde un shell root (UC-FGSERVICE-001); el resto
  es igual.
- **A2. Llega un punto del rastreo durante el one-shot**: se guarda y entra en la cola, pero no cambia `last.json`
  (FR-TRACKING-017).

## Flujos de error

- **E1. El one-shot no obtiene ubicación**: sigue `FR-ONESHOT` (UC-ONESHOT-002, UC-ONESHOT-003); el rastreo no
  cambia.

## Postcondiciones

- `last.json` contiene el resultado del último one-shot, nunca un punto del rastreo.
- El rastreo sigue activo y la notificación dice «Rastreo activo».

## Requisitos cubiertos

FR-TRACKING-001, FR-TRACKING-016, FR-TRACKING-017, FR-TRACKING-024.
