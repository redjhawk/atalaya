# Feature path: lote de telemetría con reenvío

Recorrido por la API del device, como lo haría el locator al vaciar su cola offline. El device ya está dado de alta y
sus peticiones pasan la identificación por huella.

1. El device envía un lote con tres fixes y dos muestras (batería y red), cada uno con su ID de cliente. Observa una
   respuesta de éxito que lista los tres IDs de los fixes y los dos de las muestras.
2. El operador consulta lo guardado para ese device. Observa tres fixes y dos muestras, con los valores enviados.
3. El device reenvía exactamente el mismo lote, como tras perder el ack. Observa la misma respuesta que en el paso 1.
4. El operador vuelve a consultar lo guardado. Sigue habiendo tres fixes y dos muestras: nada duplicado.
5. El device envía un lote con dos de los fixes ya enviados y un fix nuevo. Observa una respuesta de éxito con los
   tres IDs.
6. El operador consulta lo guardado. Hay cuatro fixes y dos muestras.
