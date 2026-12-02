# UC-LIVEMAP-003: Ver otro día sin consulta periódica

Especificación: `docs/specifications/live-map/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- La persona del panel tiene abierto el mapa de un device dado de alta, con hoy seleccionado, la
  pestaña visible y la consulta periódica en marcha (UC-LIVEMAP-001).
- El device ha enviado fixes de ejemplo hoy y ayer.

## Flujo principal

1. La persona del panel selecciona el día anterior; la página carga y muestra ayer (UC-MAP-002).
2. Mientras ayer está seleccionado y sin una espera de «Actualizar ahora» en curso, la página no hace
   ninguna petición periódica a `/locations/` (FR-LIVEMAP-010).
3. La persona del panel vuelve a seleccionar hoy; la página carga el día (FR-MAP-017).
4. La página hace la consulta periódica cada 30 s desde que terminó esa carga (FR-LIVEMAP-010).

## Flujos alternativos

- **A1. Consulta en curso al cambiar de día** (paso 1): una consulta periódica de hoy en curso termina
  después de seleccionar ayer. Su respuesta no cambia lo que muestra la página (FR-LIVEMAP-012).
- **A2. Pasan las 00:00** (precondiciones): el día seleccionado no cambia solo, deja de ser hoy y la
  consulta periódica se detiene, como en el paso 2 (FR-LIVEMAP-010).
- **A3. «Actualizar ahora» con otro día** (paso 2): la persona del panel pulsa «Actualizar ahora». La
  espera del fix nuevo funciona igual que antes (UC-REFRESH-002) y, al llegar el fix, selecciona hoy;
  desde esa carga sigue la consulta periódica (FR-LIVEMAP-010, FR-LIVEMAP-013).
- **A4. Device que no existe** (precondiciones): la persona del panel abre el mapa de un device que no
  existe; la página muestra que no existe (FR-MAP-020) y no hace consultas periódicas
  (FR-LIVEMAP-011).

## Flujos de error

Ninguno propio: con otro día seleccionado no hay consultas periódicas que puedan fallar.

## Postcondiciones

- Con un día distinto de hoy o un device que no existe, la página no ha hecho consultas periódicas.
- Al volver a hoy, la consulta periódica continúa cada 30 s.

## Requisitos cubiertos

FR-LIVEMAP-010, FR-LIVEMAP-011, FR-LIVEMAP-012, FR-LIVEMAP-013.
