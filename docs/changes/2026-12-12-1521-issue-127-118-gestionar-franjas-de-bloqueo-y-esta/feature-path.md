# Feature path: franjas de bloqueo (issue #127)

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server. Valores ficticios.
Este recorrido cubre solo las franjas. Crear y confirmar `LOCK`/`UNLOCK` depende de las preguntas abiertas, así que
de momento lo cubren solo los tests de integración de los criterios 5 y 6 de `lock-schedules`. Las franjas que empiezan
o acaban con el paso del tiempo también quedan para los tests de integración.

## Guardar y leer las franjas

1. La persona del panel pide las franjas del device de prueba. Observa un conjunto vacío.
2. Guarda dos franjas: de lunes a viernes de 22:00 a 07:00, habilitada, y el sábado de 14:00 a 16:00, deshabilitada.
   Observa una respuesta de éxito con las dos franjas, en ese orden.
3. Pide otra vez las franjas. Observa las mismas dos franjas.
4. El device pide sus franjas por el device API con su huella. Observa las mismas dos franjas.
5. La persona del panel guarda una franja con el día `monday`. Observa un rechazo por entrada inválida que nombra el
   problema.
6. Pide las franjas. Observa que siguen las dos del paso 2.
7. Guarda solo una franja, el domingo de 09:00 a 10:00, habilitada. Observa una respuesta de éxito con esa única
   franja.
8. El device vuelve a pedir sus franjas con su huella. Observa solo la franja del domingo.
9. La persona del panel guarda una lista vacía. Observa una respuesta de éxito sin franjas, y el device, al pedirlas,
   también recibe un conjunto vacío.
