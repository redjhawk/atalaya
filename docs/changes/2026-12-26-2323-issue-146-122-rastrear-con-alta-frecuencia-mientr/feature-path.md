# Feature path: rastreo de alta frecuencia en modo antirrobo (issue #146)

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin activación
vigente del modo antirrobo. Valores y coordenadas ficticios. El device habla por el device API con su huella; la
persona del panel usa el panel.

El rastreo de alta frecuencia vive en el locator, que no tiene sistema en marcha que conducir: la consulta del estado
al recibir el aviso, el primer punto en ≤ 60 s, la petición de alta precisión cada 30 s quieto o en movimiento, la
salida al llegar `ends_at` sin red, el estado guardado tras un reinicio, el 5 % de batería, el proveedor `gps` y la
notificación sin cambios quedan para los tests de JVM de FR-ATTRACK-019 (puntos 1 a 17) y para la lista de
comprobación manual de `apps/locator/README.md` (FR-ATTRACK-021). Que la expiración no crea ningún
`ANTI_THEFT_CHANGED` (FR-ANTITHEFT-047) necesita que pase el tiempo: queda para los tests de integración del server, y
la línea «Rastreo: antirrobo» del mapa (FR-TRKSTATUS-025) para los tests del panel en el navegador. Este recorrido
muestra lo que el server da al locator y que lo que envía el locator llega al panel.

## 1. Activar: el device recibe el aviso y sus puntos llegan al panel

1. El device consulta sus comandos para vaciar los que tuviera pendientes. Observa una lista, quizá vacía.
2. La persona del panel activa el modo antirrobo del device de prueba. Observa una activación vigente nueva con
   `ends_at` 1 hora después de `started_at`.
3. El device consulta sus comandos. Observa un único comando `ANTI_THEFT_CHANGED` en `sent`, con sus cuatro campos.
4. El device pide su estado del modo antirrobo. Observa `active` `true` con el mismo `ends_at`.
5. El device confirma el comando con un ack `ok`. Observa el comando en `ok`.
6. El device envía un lote con cuatro fixes de hoy en el mismo sitio, con `ts` separados 30 s y `acc` de pocos metros,
   y una muestra con el estado del rastreo `anti_theft`, cada uno con su ID de cliente. Observa la confirmación con
   los cinco ID.
7. La persona del panel pide los fixes del device en el rango de hoy. Observa los cuatro fixes, en orden de `ts`,
   aunque están en el mismo sitio.
8. La persona del panel pide el estado del device. Observa en la última muestra el estado del rastreo `anti_theft`.

## 2. Renovar: el device recibe otro aviso

1. La persona del panel renueva el modo antirrobo. Observa la misma activación con un `ends_at` posterior y un evento
   `RENEWED`.
2. El device consulta sus comandos. Observa un `ANTI_THEFT_CHANGED` nuevo, con otro `id`.
3. El device pide su estado. Observa `active` `true` con el nuevo `ends_at`.
4. El device confirma el comando con un ack `ok`. Observa el comando en `ok`.

## 3. Desactivar: el device recibe el aviso y vuelve al rastreo de siempre

1. La persona del panel desactiva el modo antirrobo. Observa la activación cerrada con `end_reason` `DEACTIVATED`.
2. El device consulta sus comandos. Observa un `ANTI_THEFT_CHANGED` nuevo.
3. El device pide su estado. Observa `active` `false` y `ends_at` `null`.
4. El device confirma el comando con un ack `ok` y envía un lote con una muestra con el estado del rastreo `moving`.
   Observa el comando en `ok` y la confirmación del lote.
5. La persona del panel pide el estado del device. Observa en la última muestra el estado del rastreo `moving`.
6. La persona del panel pide otra vez los fixes de hoy. Observa los mismos cuatro fixes: desactivar no borra nada.
