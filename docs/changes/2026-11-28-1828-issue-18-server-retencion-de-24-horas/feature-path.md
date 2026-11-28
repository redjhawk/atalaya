# Feature path: retención de fixes y muestras

El device ya está dado de alta y sus peticiones pasan la identificación por huella. Los valores son ficticios.

## Purga al arrancar, retención por defecto

1. El device envía un lote con dos fixes y dos muestras: un fix y una muestra tomados hace 30 horas, y un fix y una
   muestra tomados hace 1 hora. Observa una respuesta de éxito con los cuatro IDs.
2. El operador abre el panel. Ve los dos fixes en el mapa y la última vez visto como "hace menos de 1 min".
3. El operador para el server y lo vuelve a arrancar sin cambiar su configuración.
4. El operador abre el panel. El mapa muestra solo el fix de hace 1 hora; el estado del device muestra la muestra de
   hace 1 hora y la misma última vez visto (unos minutos).

## Retención configurada

1. El operador arranca el server con una retención de 2 horas.
2. El device envía un lote con un fix tomado hace 3 horas y otro tomado hace 1 hora. Observa una respuesta de éxito
   con los dos IDs.
3. El operador reinicia el server con la misma retención y abre el panel. El mapa muestra solo el fix de hace 1
   hora.
