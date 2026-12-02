# Feature path: retención de 7 días por defecto

El device ya está dado de alta y sus peticiones pasan la identificación por huella. Los valores son ficticios. El
server ya está en marcha con su configuración por defecto, sin `ATALAYA_RETENTION_HOURS`. La purga de lo que supera
168 horas, la conservación de lo de 167 horas, los fixes de hace 6 y 8 días y el comportamiento con
`ATALAYA_RETENTION_HOURS=24` necesitan controlar el reloj o reconfigurar el server: no se recorren aquí y los cubren
los tests de integración de los criterios de aceptación 1 y 6 de `retention`.

## Un fix de hace 3 días sigue en el mapa

1. El device envía un lote con un fix tomado hace 3 días. Observa una respuesta de éxito con el ID del fix.
2. La persona del panel consulta los fixes del device en el rango del día de hace 3 días. La respuesta incluye ese
   fix, con su `ts` y su posición.
