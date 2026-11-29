# Feature path: mapa del panel (issue #14)

Datos de partida: un device de ejemplo dado de alta, que ha enviado por el device API varios fixes de
ejemplo hoy (al menos tres, en puntos distintos) y varios ayer, con coordenadas ficticias.

## Ver la última posición y la traza de hoy

1. La persona del panel abre en el navegador la página del mapa del device. Ve que el día seleccionado
   es hoy y, mientras cargan los fixes, un aviso de carga.
2. Ve un mapa de OpenStreetMap con la atribución de OpenStreetMap, encuadrado sobre la traza de hoy.
3. Ve un marcador en el último fix de hoy, rodeado por un círculo de radio igual a su precisión, y
   junto al mapa la hora local de ese fix y su precisión en metros.
4. Ve una línea que une los fixes de hoy en orden de tiempo.

## Cambiar de día

1. Desde la página del mapa, la persona del panel pasa al día anterior. Ve la traza y el marcador de
   ayer; la traza de hoy ya no aparece.
2. Elige una fecha sin fixes. Ve un mensaje que dice que no hay fixes ese día, sin marcador ni traza.
3. Elige la fecha de ayer y pasa al día siguiente. Ve de nuevo la traza y la última posición de hoy.
