# Feature path: rastreo de alta frecuencia en modo antirrobo (issue #146)

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin activación
vigente del modo antirrobo. Valores y coordenadas ficticios. El device habla por el device API con su huella; la
persona del panel usa el panel.

El cambio del rastreo vive en el locator, que no tiene sistema en marcha que conducir: la entrada y salida del rastreo
de alta frecuencia, la petición de alta precisión cada 30 s quieto o en movimiento, la salida al llegar `ends_at` sin
red y la renovación sin cortes quedan para los tests de JVM de FR-ATTRACK-019 (puntos 1 a 9) y para la lista de
comprobación manual de `apps/locator/README.md` (FR-ATTRACK-021). Este recorrido muestra lo que el server da al locator
y que los puntos llegan al panel.

## 1. El device ve la activación y sus puntos llegan al mapa

1. La persona del panel activa el modo antirrobo del device de prueba. Observa una activación vigente con `ends_at`
   1 hora después de `started_at`.
2. El device pide su estado del modo antirrobo. Observa `active` `true` con el mismo `ends_at`.
3. El device envía un lote con cuatro fixes de hoy en el mismo sitio, con `ts` separados 30 s y `acc` de pocos metros,
   cada uno con su ID de cliente. Observa la confirmación con los cuatro ID.
4. La persona del panel pide los fixes del device en el rango de hoy. Observa los cuatro fixes, en orden de `ts`,
   aunque están en el mismo sitio.

## 2. El device ve el fin del modo

1. La persona del panel desactiva el modo antirrobo. Observa la activación cerrada con `end_reason` `DEACTIVATED`.
2. El device pide su estado. Observa `active` `false` y `ends_at` `null`.
3. La persona del panel pide otra vez los fixes de hoy. Observa los mismos cuatro fixes: desactivar no borra nada.
