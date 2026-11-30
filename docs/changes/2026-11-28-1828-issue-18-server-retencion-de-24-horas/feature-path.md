# Feature path: retención de fixes y muestras

El device ya está dado de alta y sus peticiones pasan la identificación por huella. Los valores son ficticios. El
server ya está en marcha con la retención por defecto; la purga al arrancar, el reinicio y la retención configurada
no se recorren aquí: los cubren los tests de integración que arrancan el binario real (TC-008, TC-009, TC-012 a
TC-016).

## Los datos recientes se conservan

1. El device envía un lote con un fix y una muestra tomados hace 1 hora. Observa una respuesta de éxito con el ID del
   fix y el de la muestra.
2. La persona del panel abre el mapa del device. Hoy muestra el fix de hace 1 hora. El estado del device muestra la
   muestra de hace 1 hora y la última vez visto «hace 0 min».
