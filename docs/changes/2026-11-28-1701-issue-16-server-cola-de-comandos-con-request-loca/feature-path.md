# Feature path: forzar actualización y confirmar el comando

Precondición: el operador ha dado de alta un device con una huella de ejemplo, y el server está en
marcha.

1. Desde el panel, la persona fuerza la actualización de ese device. Observa que se ha creado un
   comando `REQUEST_LOCATION` en estado pendiente, con su id.
2. Fuerza la actualización otra vez. Observa el mismo comando, con el mismo id, todavía pendiente: no
   se ha creado un segundo.
3. El device, presentándose con su huella, consulta sus comandos. Observa en la lista ese único
   comando `REQUEST_LOCATION`, ahora en estado enviado.
4. El device vuelve a consultar. Observa una lista vacía.
5. El device confirma el comando con un ack `ok`. Observa el comando en estado `ok`.
6. Desde el panel, la persona fuerza la actualización de nuevo. Observa un comando pendiente nuevo,
   con un id distinto del anterior.
