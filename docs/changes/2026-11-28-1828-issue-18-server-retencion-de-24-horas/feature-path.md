# Feature path: retención de fixes y muestras

El device ya está dado de alta y sus peticiones pasan la identificación por huella. Los valores son ficticios.

## Purga al arrancar, retención por defecto

1. El operador arranca el server sin configurar la retención.
2. El device envía un lote con un fix y una muestra tomados hace 30 horas, y un fix y una muestra tomados hace 1 hora.
   Observa una respuesta de éxito con los dos IDs de fix y los dos de muestra.
3. La persona del panel abre el mapa del device. Hoy muestra el fix de hace 1 hora; el día anterior muestra el fix de
   hace 30 horas. El estado del device muestra la muestra de hace 1 hora y la última vez visto «hace 0 min».
4. El operador para el server y lo vuelve a arrancar sin cambiar su configuración.
5. La persona del panel recarga el mapa. Hoy sigue mostrando el fix de hace 1 hora; el día anterior ya no tiene
   fixes. El estado del device muestra la misma muestra y la misma última vez visto.

## Retención configurada

1. El operador arranca el server con una retención de 2 horas.
2. El device envía un lote con un fix tomado hace 3 horas y otro tomado hace 1 hora. Observa una respuesta de éxito
   con los dos IDs.
3. El operador reinicia el server con la misma retención.
4. La persona del panel abre el mapa del device en el día de esos fixes. Muestra solo el fix de hace 1 hora.
