# Feature path: mapa de hoy en vivo (issue #87)

Datos de partida: un device de ejemplo dado de alta con una huella de ejemplo, que ha enviado hoy por el
device API al menos un fix de ejemplo con coordenadas ficticias.

Lo que pide tiempo o un navegador controlado (la consulta cada 30 s, la pestaña oculta durante 5
minutos sin peticiones, el día anterior sin consultas periódicas, la consulta fallida que no borra el
mapa) lo cubren los tests automáticos de FR-LIVEMAP-001 a FR-LIVEMAP-013, no este recorrido.

## Ver avanzar el recorrido de hoy

1. La persona del panel abre el mapa del device. Ve hoy seleccionado, la traza de hoy y la última
   posición en el fix más reciente, con su hora y su precisión.
2. El mapa pide los fixes de hoy al server: la consulta de fixes del device para hoy devuelve los fixes
   de ejemplo enviados hasta ahora.
3. El device envía por el device API un fix nuevo de hoy, con `ts` posterior a los anteriores y en otro
   punto ficticio. El server lo acepta.
4. La consulta de fixes del device desde justo después del `ts` de la última posición mostrada hasta el
   fin de hoy, la misma que hace la consulta periódica, devuelve solo ese fix nuevo.
5. Sin recargar la página, como mucho unos 30 s después, la persona del panel ve el marcador y su
   círculo en el punto del fix nuevo, la hora y la precisión de ese fix, y la traza de hoy que termina
   en él.
