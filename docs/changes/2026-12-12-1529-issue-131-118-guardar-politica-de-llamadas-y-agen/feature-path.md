# Feature path: foto de la agenda y política de llamadas (issue #131)

Precondición: el server está en marcha con el device de prueba dado de alta con su huella de ejemplo, sin política
de llamadas guardada. Nombres y números ficticios (`+155555501xx`).

Por HTTP el verificador solo ve cuántos contactos se guardaron: ninguna ruta lee la foto. Los tests de integración
cubren el resto: contenido de la foto tras el reemplazo y aislamiento entre devices (criterios 1, 2, 5 y 6 de
`contact-sync`), cuerpos rechazados, casos `401`, supresión de la foto y de la política, ausencia de tablas de
llamadas, envío por una conexión de comandos abierta y cambios simultáneos (criterios 3 a 9 de `call-policy`).

## El device envía su agenda

1. El device, con su huella, envía la foto de la agenda con dos contactos («Ana Ejemplo» `+15555550101` y «Luis
   Ejemplo» `+15555550102`). Observa `200` con `{"contacts": 2}`.
2. El device envía otra foto con un solo contacto («Eva Ejemplo» `+15555550103`). Observa `200` con
   `{"contacts": 1}`.
3. El device envía una foto con un contacto cuyo número es `600 000 000`. Observa `400`.

## La persona del panel cambia la política y el device la recibe

1. El device, con su huella, consulta su política de llamadas. Observa la política por defecto: modo `OFF`, sin
   números permitidos y región `ES`.
2. La persona del panel fija la política del device de prueba en modo `EXPLICIT_LIST` con los números permitidos
   `+15555550101` y `+15555550102` y región `ES`. Observa `200` con esa misma política.
3. El device consulta sus comandos. Observa un comando `UPDATE_CALL_POLICY` en estado enviado.
4. El device consulta su política de llamadas. Observa la política del paso 2, con los números en el mismo orden.
5. El device confirma el comando `UPDATE_CALL_POLICY` con un ack `ok`. Observa el comando en estado `ok`.
6. La persona del panel envía otra vez exactamente la misma política. Observa `200` con la política.
7. El device consulta sus comandos. Observa que no hay ningún `UPDATE_CALL_POLICY` nuevo.
8. La persona del panel fija la política en modo `ALL_CONTACTS`, sin números permitidos y región `ES`. Observa `200`
   con esa política.
9. El device consulta sus comandos. Observa un comando `UPDATE_CALL_POLICY` nuevo, con un id distinto del del
   paso 3, en estado enviado; y al consultar su política observa el modo `ALL_CONTACTS`.
