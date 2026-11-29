# UC-MAP-002: Cambiar de día en el mapa

Especificación: `docs/specifications/location-map/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- La persona del panel tiene abierto el mapa de un device dado de alta (UC-MAP-001).
- El device ha enviado fixes de ejemplo hoy y ayer.

## Flujo principal

1. La persona del panel pulsa el control de día anterior (FR-MAP-017).
2. La página muestra que el día seleccionado es ayer, quita el marcador, el círculo, la hora y la traza
   de hoy, y pide al panel los fixes de ayer, indicando mientras tanto que está cargando
   (FR-MAP-017, FR-MAP-019).
3. La página muestra el marcador y el círculo de radio `acc` de la última posición de ayer, su hora
   local y su `acc`, y la traza de ayer como una línea (FR-MAP-013, FR-MAP-014, FR-MAP-015).
4. El mapa queda encuadrado sobre la traza de ayer y el círculo de su última posición (FR-MAP-016).
5. La persona del panel pulsa el control de día siguiente; la página vuelve a mostrar la traza y la
   última posición de hoy, como en los pasos 2 a 4 (FR-MAP-017).

## Flujos alternativos

- **A1. Elegir una fecha**: en lugar de los pasos 1 o 5, la persona del panel elige una fecha; la
  página selecciona ese día y sigue en el paso 2 con él (FR-MAP-017).
- **A2. Día sin fixes**: tras el paso 2, la página muestra un mensaje que dice que no hay fixes ese día
  y no muestra marcador, círculo, hora ni traza; nada del día anterior sigue visible
  (FR-MAP-017, FR-MAP-018).
- **A3. Un solo fix en el día**: en el paso 3 no hay línea; solo el marcador y el círculo
  (FR-MAP-015).

## Flujos de error

- **E1. Falla la carga**: si el server responde con error o falla la red, la página muestra un mensaje
  de error que lo dice y no muestra fixes de otro día (FR-MAP-021).

## Postcondiciones

- La página muestra la última posición y la traza del día seleccionado, o el mensaje que explica por
  qué no las muestra; nunca fixes de un día distinto del seleccionado.
- Ningún dato del server cambia (FR-MAP-010).

## Requisitos cubiertos

FR-MAP-010, FR-MAP-013, FR-MAP-014, FR-MAP-015, FR-MAP-016, FR-MAP-017, FR-MAP-018, FR-MAP-019,
FR-MAP-021.
