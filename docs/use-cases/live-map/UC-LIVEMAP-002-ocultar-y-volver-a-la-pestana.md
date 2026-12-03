# UC-LIVEMAP-002: Ocultar y volver a la pestaña del mapa

Especificación: `docs/specifications/live-map/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- La persona del panel tiene abierto el mapa de un device dado de alta, con hoy seleccionado, y la
  página hace la consulta periódica (UC-LIVEMAP-001).

## Flujo principal

1. La persona del panel pasa la pestaña a segundo plano, minimiza la ventana o bloquea la pantalla: la
   pestaña queda oculta.
2. Mientras la pestaña está oculta, la página no hace consultas periódicas; tras 5 minutos oculta y
   sin una espera de «Actualizar ahora» en curso, no ha hecho ninguna petición a `/locations/`
   (FR-LIVEMAP-008).
3. La persona del panel vuelve a la pestaña: la pestaña queda visible.
4. La página hace al momento una consulta periódica de los fixes de hoy posteriores a la última
   posición mostrada y muestra los que traiga, como en UC-LIVEMAP-001 (FR-LIVEMAP-009).
5. La página sigue con una consulta periódica cada 30 s desde esa (FR-LIVEMAP-009).

## Flujos alternativos

- **A1. «Actualizar ahora» en curso** (paso 2): la página espera el fix nuevo de «Actualizar ahora»
  (UC-REFRESH-002). Esa espera sigue comprobando con la pestaña oculta, igual que antes; solo la
  consulta periódica se detiene (FR-LIVEMAP-013).
- **A2. Consulta en curso al ocultar** (paso 1): una consulta periódica ya en curso termina y la página
  muestra lo que traiga; no empieza otra mientras la pestaña está oculta (FR-LIVEMAP-008,
  FR-LIVEMAP-012).
- **A3. Otro día al volver** (paso 3): si la persona del panel tiene otro día seleccionado al volver a
  la pestaña, la página no hace consulta periódica (UC-LIVEMAP-003).

## Flujos de error

- **E1. Falla la consulta al volver** (paso 4): la página no cambia lo que muestra ni muestra mensaje,
  y vuelve a pedir 30 s después (FR-LIVEMAP-007).

## Postcondiciones

- Con la pestaña oculta, la página no ha hecho consultas periódicas.
- Al volver a ser visible, la página muestra los fixes de hoy recibidos mientras estaba oculta y la
  consulta periódica continúa cada 30 s.

## Requisitos cubiertos

FR-LIVEMAP-007, FR-LIVEMAP-008, FR-LIVEMAP-009, FR-LIVEMAP-012, FR-LIVEMAP-013.
