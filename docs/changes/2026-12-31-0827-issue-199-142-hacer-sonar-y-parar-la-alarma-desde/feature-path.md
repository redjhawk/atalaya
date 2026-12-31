# Feature path — #199 hacer sonar y parar la alarma desde el panel

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin activación
vigente del modo antirrobo. El verificador hace de device simulado por el device API con su huella (sin conexión de
comandos: recibe las órdenes al pedir sus comandos) y de persona del panel por el panel.

Quedan para los tests de integración del server, porque necesitan que pase el tiempo o un reinicio: la caducidad de la
orden no entregada a los 15 min y su entrega a los 10 min (criterio 4 de `anti-theft-alarm`), el `STOP_ALARM` al
expirar el modo (criterio 5), y la supresión. Los botones, su desaparición y los textos de estado del bloque «Alarma»
quedan para los tests de navegador (criterio 11); aquí se observa lo que el panel recibe.

## 1. Hacer sonar y parar

1. El device pide sus comandos para vaciar los que tuviera. Observa una lista, quizá vacía.
2. La persona del panel activa el modo antirrobo del device. Observa una activación vigente nueva.
3. Abre la página del modo antirrobo del device. Observa la página «Modo antirrobo» con el id del device.
4. Pide la alarma actual. Observa que no hay alarma.
5. Pide hacer sonar la alarma. Observa una alarma nueva en `pending`, pedida por `panel`, de esa activación, sin
   `started_at`.
6. Pide hacer sonar otra vez. Observa la misma alarma, sin cambios.
7. El device pide sus comandos. Observa un único `SOUND_ALARM` con el `alarm_id` de la alarma.
8. El device confirma el `SOUND_ALARM` con un ack `ok`. La persona del panel pide la alarma actual y observa `ringing`,
   con `started_at` y un `ends_at` 15 minutos después.
9. Pide parar. Observa la alarma todavía `ringing` con la orden de parar pedida por `panel` en `pending`.
10. El device pide sus comandos. Observa un único `STOP_ALARM` con el mismo `alarm_id`, y ningún `RELOAD_ANTI_THEFT`
    ni `ANTI_THEFT_CHANGED` creado por la alarma.
11. El device confirma el `STOP_ALARM` con un ack `ok`. La persona del panel pide la alarma actual y observa `stopped`
    con motivo `panel` y su hora de fin.

## 2. El device informa de una parada y de un intento de PIN fallido

1. La persona del panel pide hacer sonar. Observa una alarma nueva, con otro `id`, en `pending`.
2. El device pide sus comandos y confirma el `SOUND_ALARM` con un ack `ok`. La alarma está `ringing`.
3. El device informa de un intento de PIN fallido con una hora de ejemplo, y luego otra vez el mismo. Observa la alarma
   `ringing`; la persona del panel ve un único intento con esa hora.
4. El device informa de que la alarma paró a los 15 minutos. Observa `stopped`.
5. La persona del panel pide la alarma actual. Observa `stopped` con motivo `timeout`.

## 3. Orden pendiente y fin del modo

1. La persona del panel pide hacer sonar. Observa una alarma nueva en `pending`.
2. Desactiva el modo antirrobo. Observa la activación cerrada.
3. Pide la alarma actual. Observa `stopped` con motivo `mode_ended`.
4. El device pide sus comandos. Observa que no hay ningún `SOUND_ALARM` (solo los avisos del modo, si los hay).
5. La persona del panel pide el registro de alarmas del device. Observa las tres alarmas, de la más reciente a la más
   antigua, cada una con quién la pidió, cuándo empezó a sonar (ninguna hora en la tercera), cuándo y por qué paró, y
   el intento de PIN fallido en la segunda.

## 4. Modo inactivo y listeners

1. Con el modo desactivado, la persona del panel pide hacer sonar. Observa un rechazo que dice que el modo antirrobo no
   está activo; la alarma actual sigue igual y el device, al pedir sus comandos, no recibe ninguno nuevo.
2. Pide parar. Observa un rechazo; nada cambia.
3. Por el device API, con la huella del device, se pide hacer sonar. Se observa que la ruta no existe.
4. Por el panel se envía un informe de la alarma del device API. Se observa que la ruta no existe.
5. El device envía un informe sin cabecera de huella. Observa un rechazo por falta de identidad.
