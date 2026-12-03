# Feature path: paradas en el mapa (issue #88)

El device ya está dado de alta y sus peticiones pasan la identificación por huella. Coordenadas y valores ficticios.
Todos los fixes son de un mismo día de ayer, entre las 10:00 y las 12:00 en la hora local del verificador, y el rango
de ese día va de sus 00:00 a las 00:00 del día siguiente en milisegundos Unix. El dibujo de los marcadores de parada,
su texto «parado de HH:MM a HH:MM» y el detalle «HH:MM:SS · ±N m» de un punto los ve solo un navegador: los cubre la
captura del criterio de aceptación 9 de `map-stops`; los límites (10 min exactos, 100 m) los cubren los tests de
integración de los criterios 2 a 6.

## Una parada de 20 min aparece; una de 8 min no

1. El device envía un lote con cuatro fixes en el mismo sitio (A) a las 10:00, 10:05, 10:12 y 10:20, dos en otro sitio
   (B, a varios kilómetros de A) a las 11:00 y 11:08, y uno más en A a las 11:30. Observa una respuesta de éxito con
   los ID de los siete fixes.
2. La persona del panel consulta las paradas del device en el rango de ese día. Observa exactamente una parada, que
   empieza en el `ts` del fix de las 10:00, termina en el `ts` del de las 10:20 y está en la posición de A.
3. Consulta las paradas en un rango que solo cubre de las 10:00 a las 10:10 de ese día. Observa una lista vacía.
4. Consulta los fixes del device en el rango de ese día. Observa los siete fixes, en orden de tiempo, cada uno con su
   `ts` y su `acc`.
5. Abre la página del mapa del device. Observa que la página carga correctamente.
