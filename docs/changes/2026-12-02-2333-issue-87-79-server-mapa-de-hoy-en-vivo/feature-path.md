# Feature path: mapa de hoy en vivo (issue #87)

Datos de partida: un device de ejemplo dado de alta con una huella de ejemplo, que ha enviado hoy por el
device API al menos un fix de ejemplo con coordenadas ficticias.

Lo que pide tiempo o un navegador controlado (la consulta cada 30 s, la pestaña oculta durante 5
minutos sin peticiones, el día anterior sin consultas periódicas, la consulta fallida que no borra el
mapa) lo cubren los tests automáticos de FR-LIVEMAP-001 a FR-LIVEMAP-013, no este recorrido.

## Ver avanzar el recorrido de hoy

Lo que se ve en el navegador (abrir el mapa con hoy, la traza y la última posición; y, sin recargar, en unos 30 s,
el marcador, el círculo, la hora y la precisión del fix nuevo con la traza que termina en él) lo recorre en Chromium
el test **TC-130** (`server/tests/live_map_browser.rs`), dentro de la suite. Aquí se verifica lo que el sistema en
marcha sirve a esa página:

1. La página del mapa del device se sirve en el panel: `GET /map/{device}` responde `200`.
2. El mapa pide los fixes de hoy al server: la consulta de fixes del device para hoy devuelve los fixes de ejemplo
   enviados hasta ahora.
3. El device envía por el device API un fix nuevo de hoy, con `ts` posterior a los anteriores y en otro punto
   ficticio. El server lo acepta.
4. La consulta de fixes del device desde justo después del `ts` de la última posición mostrada hasta el fin de hoy,
   la misma que hace la consulta periódica, devuelve solo ese fix nuevo.
