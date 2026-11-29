# Issue #14 [#2] Server: panel con mapa, última posición y traza por día

## Parent

#2

## What to build

El responsable del device abre el panel y ve en un mapa dónde está el device, con qué precisión y a qué hora, y la línea de su recorrido del día. Puede elegir otro día.

## Acceptance criteria

- [ ] `GET /locations/{device}?from=&to=` en el listener del panel devuelve los fixes del rango ordenados por tiempo.
- [ ] El panel muestra la última posición con un marcador, un círculo de radio `acc` y la hora del fix.
- [ ] El panel dibuja la traza del día seleccionado como una línea y permite cambiar de día.
- [ ] Sin fixes en el rango, el panel lo indica en lugar de mostrar un mapa vacío sin explicación.
- [ ] El mapa usa Leaflet con teselas de OpenStreetMap, sin clave de API; los ficheros de Leaflet los sirve el propio binario.
- [ ] Las rutas del panel no existen en el listener del device.
- [ ] El PR incluye una captura del panel con datos de ejemplo, no reales.

## Blocked by

- #12


## Comments by trusted authors

