# Feature path: estado del rastreo en el panel

El device ya está dado de alta y sus peticiones pasan la identificación por huella. Los ids, horas y valores son
ficticios. El recorrido actúa como el device enviando lotes y como la persona del panel leyendo el estado. Lo que hace
el locator (estado en cada muestra, muestra al arrancar y al cambiar de estado, prioridad) no se puede recorrer contra
el server: lo cubren los tests de JVM de FR-TRKSTATUS-018. La hora local de «parado desde» depende de la zona horaria
del navegador: la cubren los criterios de aceptación 1 y 3 de `tracking-status`.

## Rastreo reducido

1. El device envía un lote con una muestra que trae el estado del rastreo `reduced` (batería 12 %, sin cargar, datos
   móviles). Observa una respuesta de éxito con el ID de la muestra.
2. La persona del panel consulta el estado del device. La muestra de la respuesta trae el estado del rastreo `reduced`,
   junto a la batería y la red enviadas.
3. La persona del panel abre el mapa del device. El bloque de estado muestra «Rastreo: reducido (batería baja)».

## Quieto

1. El device envía un lote con una muestra más reciente que trae el estado `still` y la hora en que pasó a quieto.
   Observa una respuesta de éxito.
2. La persona del panel consulta el estado del device. La muestra trae `still` con esa misma hora.

## Locator antiguo

1. El device envía un lote con una muestra más reciente sin estado del rastreo. Observa una respuesta de éxito.
2. La persona del panel consulta el estado del device. La muestra no trae estado del rastreo, aunque la anterior sí lo
   traía.
