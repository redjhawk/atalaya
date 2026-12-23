# Feature path: franjas de bloqueo y estado de bloqueo (issue #127)

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin franjas, sin
comandos pendientes y sin conexión de comandos abierta. Valores ficticios. El device consulta y confirma sus comandos
por HTTP con su huella.

Para no depender de la hora a la que se recorre, las franjas habilitadas de este recorrido cubren la semana entera
(todos los días de `00:00` a `12:00` y todos los días de `12:00` a `00:00`) y las demás están deshabilitadas. Las
`00:00` y las `12:00` de la zona de las franjas (`Europe/Madrid`) son cambios de franja y terminan una orden manual en
vigor: los recorridos 3 y 4 no deben cruzar esas horas.

Quedan para los tests de integración, con el reloj del server controlado: los comandos de los cambios de franja con
el paso del tiempo y el fin de la orden manual en vigor (criterios 7 y 9 de `lock-schedules`), la zona de las franjas y
`ATALAYA_TIMEZONE` (criterio 7), el reinicio del server (criterio 12) y la conexión de comandos (criterio 5).

## 1. Guardar y leer las franjas

1. La persona del panel pide las franjas del device de prueba. Observa un conjunto vacío.
2. Pide el estado de bloqueo. Observa `state` `NORMAL`, `origin` y `since` vacíos (`null`) y `desired` `NORMAL`.
3. Guarda dos franjas deshabilitadas: de lunes a viernes de 22:00 a 07:00 y el sábado de 14:00 a 16:00. Observa una
   respuesta de éxito con las dos franjas, en ese orden.
4. Pide otra vez las franjas. Observa las mismas dos franjas.
5. El device pide sus franjas por el device API con su huella. Observa las mismas dos franjas.
6. El device pide sus comandos. Observa un único comando `RELOAD_LOCK_SCHEDULES` en `sent`, sin `LOCK` ni `UNLOCK`.
7. El device lo confirma con `ok`. Observa el comando en `ok`.
8. La persona del panel pide el estado de bloqueo. Observa `state` `NORMAL` y `desired` `NORMAL`.
9. Guarda una franja con el día `monday`. Observa un rechazo por entrada inválida que nombra el problema.
10. Pide las franjas. Observa que siguen las dos del paso 3. El device pide sus comandos y observa una lista vacía.

## 2. Franjas que cubren el instante actual

1. La persona del panel guarda las dos franjas habilitadas que cubren la semana entera. Observa una respuesta de éxito
   con las dos.
2. Pide el estado de bloqueo. Observa `state` `NORMAL` y `desired` `LOCKED`.
3. El device pide sus comandos. Observa un `RELOAD_LOCK_SCHEDULES` y un `LOCK` con `reason` `schedule`, los dos en
   `sent`.
4. El device confirma los dos con `ok`.
5. La persona del panel pide el estado de bloqueo. Observa `state` `LOCKED`, `origin` `SCHEDULE`, `since` una hora de
   hace un momento y `desired` `LOCKED`.

## 3. Bloqueo manual

1. La persona del panel pide el desbloqueo manual. Observa una respuesta de creación con un `UNLOCK` con `reason`
   `manual` en `pending`.
2. Pide el estado de bloqueo. Observa `state` `LOCKED`, `origin` `SCHEDULE` y `desired` `NORMAL`.
3. Pide otra vez el desbloqueo manual. Observa una respuesta de éxito (no de creación) con el mismo `UNLOCK`, mismo
   `id`.
4. Pide el bloqueo manual. Observa una respuesta de creación con un `LOCK` `manual` en `pending`, con otro `id`.
5. El device pide sus comandos. Observa solo ese `LOCK` `manual`; el `UNLOCK` anterior no aparece.
6. El device confirma con `ok` el `id` del `UNLOCK` anulado. Observa un rechazo por comando inexistente.
7. El device confirma el `LOCK` con `ok`. La persona del panel pide el estado de bloqueo y observa `state` `LOCKED`,
   `origin` `MANUAL`, el mismo `since` que en el recorrido 2 y `desired` `LOCKED`.
8. La persona del panel pide el desbloqueo manual. Observa una respuesta de creación con un `UNLOCK` `manual`.
9. El device pide sus comandos, recibe ese `UNLOCK` y lo confirma con `ok`.
10. La persona del panel pide el estado de bloqueo. Observa `state` `NORMAL`, `origin` `MANUAL`, un `since` más
    reciente y `desired` `NORMAL`, aunque las franjas cubren el instante.
11. El device pide sus comandos. Observa una lista vacía: el server no ha vuelto a bloquear.

## 4. Un PUT termina la orden manual

1. La persona del panel vuelve a guardar las mismas dos franjas habilitadas. Observa una respuesta de éxito.
2. Pide el estado de bloqueo. Observa `state` `NORMAL` y `desired` `LOCKED`.
3. El device pide sus comandos. Observa un `RELOAD_LOCK_SCHEDULES` y un `LOCK` con `reason` `schedule`, y los
   confirma con `ok`.
4. La persona del panel guarda una lista vacía. Observa una respuesta de éxito sin franjas.
5. Pide el estado de bloqueo. Observa `desired` `NORMAL`.
6. El device pide sus comandos. Observa un `RELOAD_LOCK_SCHEDULES` y un `UNLOCK` con `reason` `schedule`, y los
   confirma con `ok`. Al pedir sus franjas recibe un conjunto vacío.
7. La persona del panel pide el estado de bloqueo. Observa `state` `NORMAL`, `origin` `SCHEDULE` y `desired` `NORMAL`.
