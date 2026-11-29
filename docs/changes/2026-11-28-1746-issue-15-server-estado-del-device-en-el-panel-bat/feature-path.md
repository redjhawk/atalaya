# Feature path: estado del device junto al mapa

Datos de ejemplo ficticios en todo el recorrido.

## Device que ha reportado

1. El operador da de alta un device de ejemplo con una huella de ejemplo.
2. El device envía, con su huella, un lote con un fix y dos muestras: una más antigua (batería 90 %, cargando, WiFi
   -50 dBm) y otra más reciente (batería 72 %, sin cargar, datos móviles -90 dBm). El server lo acepta.
3. La persona del panel abre el mapa de ese device. Mientras carga, ve que el estado se está cargando.
4. Junto al mapa ve la batería "72 %" y "sin cargar", la red "Datos móviles" con "-90 dBm" y la última vez visto
   "hace menos de 1 min".
5. Con la página abierta pasan más de dos minutos; sin recargar, la última vez visto pasa a "hace 2 min" o más.
6. La persona del panel cambia de día en el mapa; el estado sigue igual.

## Device que nunca ha reportado

1. El operador da de alta un segundo device de ejemplo y no envía nada con él.
2. La persona del panel abre el mapa de ese device y ve un mensaje que dice que el device no ha reportado nunca,
   sin batería, red ni última vez visto.
