# Feature path: lote de telemetría con reenvío

Recorrido por el device API, como lo haría el locator al vaciar su cola offline.

## 1. Lote, reenvío y lote parcial

1. El operador da de alta un device con una huella de ejemplo desde la línea de comandos del server y
   arranca el server.
2. El device envía un lote con tres fixes y dos muestras (batería y red), cada uno con su ID de
   cliente, con su huella en la cabecera que reenvía el edge. Recibe `200` con los tres IDs de los
   fixes y los dos de las muestras, en el orden enviado.
3. Quedan guardados para ese device tres fixes y dos muestras con los valores enviados, y el último
   contacto del device es el momento de esa petición.
4. El device reenvía exactamente el mismo lote, como tras perder el ack. Recibe la misma respuesta que
   en el paso 2.
5. Siguen guardados tres fixes y dos muestras: nada duplicado.
6. El device envía un lote con dos de los fixes ya enviados y un fix nuevo. Recibe `200` con los tres
   IDs.
7. Quedan guardados cuatro fixes y dos muestras.

## 2. Lote inválido

1. El device envía un lote con un fix válido y otro con latitud 91. Recibe `400` con un mensaje que
   nombra la latitud.
2. No se ha guardado ninguno de los dos fixes.
