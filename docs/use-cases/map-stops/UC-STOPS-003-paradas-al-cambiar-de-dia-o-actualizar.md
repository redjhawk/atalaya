# UC-STOPS-003: Paradas y puntos al cambiar de día o al actualizar

Especificación: `docs/specifications/map-stops/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- La persona del panel ve el mapa de un device dado de alta con las paradas y los puntos de hoy (UC-STOPS-002).
- El device ha enviado fixes de ejemplo hoy y ayer, con al menos una parada ayer.

## Flujo principal

1. La persona del panel cambia al día anterior (UC-MAP-002).
2. La página quita los marcadores de parada y los puntos de hoy (FR-STOPS-017).
3. La página pide los fixes y las paradas de ayer (UC-STOPS-001) y muestra sus puntos y sus marcadores de parada
   (FR-STOPS-013, FR-STOPS-015, FR-STOPS-017).
4. La persona del panel vuelve al día de hoy; la página muestra de nuevo los puntos y las paradas de hoy, como en los
   pasos 2 y 3 (FR-STOPS-017).

## Flujos alternativos

- **A1. «Actualizar ahora»**: con hoy seleccionado, la persona del panel pulsa «Actualizar ahora» y llega un fix nuevo
  (UC-REFRESH-002). Al mostrar ese fix (FR-REFRESH-007), la página muestra también los puntos y las paradas de hoy con
  ese fix incluido; p. ej. si alarga una parada en curso, el marcador de esa parada termina en la hora del fix nuevo
  (FR-STOPS-003, FR-STOPS-017).
- **A2. Día sin paradas**: en el paso 3 la página muestra los puntos de ese día sin ningún marcador de parada
  (FR-STOPS-016).

## Flujos de error

- **E1. Día sin fixes o carga fallida**: tras el paso 2, la página se muestra como en FR-MAP-018 o FR-MAP-021, sin
  marcadores de parada ni puntos; nada del día anterior sigue visible (FR-STOPS-017, FR-STOPS-018).

## Postcondiciones

- La página nunca muestra paradas ni puntos de un día distinto del seleccionado.
- Ningún dato del server cambia, salvo lo que hace el propio «Actualizar ahora» (FR-REFRESH).

## Requisitos cubiertos

FR-STOPS-003, FR-STOPS-013, FR-STOPS-015, FR-STOPS-016, FR-STOPS-017, FR-STOPS-018.
