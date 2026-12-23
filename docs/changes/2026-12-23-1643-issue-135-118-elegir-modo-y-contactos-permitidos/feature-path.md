# Feature path: política de llamadas en el panel (issue #135)

Precondición: el server está en marcha con el device de prueba dado de alta con su huella de ejemplo, sin política
de llamadas guardada ni foto de la agenda. Nombres y números ficticios (`+155555501xx`).

Por HTTP el verificador ve las rutas del panel y que la página se sirve; lo que hace la página en el navegador
(enlace desde el mapa, casillas, «Añadir», mensajes de error, textos del estado) lo cubren las pruebas de navegador
(criterios 5 a 7 de `call-policy-panel`). Los tests de integración cubren el estado `ERROR`, los acks repetidos o
rechazados, los `404` por listener, la base de datos caída y la supresión (criterios 2, 4 y 8).

## La persona del panel ve la política y la agenda antes de cualquier cambio

1. La persona del panel consulta la política de llamadas del device de prueba en el panel. Observa la política por
   defecto: modo `OFF`, sin números permitidos y región `ES`.
2. Consulta el estado de aplicación. Observa `NONE` y ningún último ack.
3. Consulta la foto de la agenda en el panel. Observa que no hay contactos ni sincronización.
4. Abre la página de la política de llamadas del device de prueba. Observa que se sirve la página.

## El device sincroniza su agenda y la persona del panel la ve

1. El device, con su huella, envía la foto de la agenda con «Ana Ejemplo» `+15555550101` y «Luis Ejemplo»
   `+15555550102`. Observa `200` con `{"contacts": 2}`.
2. La persona del panel consulta la foto de la agenda. Observa los dos contactos, en ese orden, y una hora de
   sincronización.

## La persona del panel guarda la política y ve cómo se aplica

1. La persona del panel guarda la política en modo `EXPLICIT_LIST` con los números permitidos `+15555550101` (de la
   agenda) y `+15555550199` (número concreto) y región `ES`. Observa `200` con esa política.
2. Consulta la política en el panel. Observa la misma política, con los números en el mismo orden.
3. Consulta el estado de aplicación. Observa `PENDING` y ningún último ack.
4. El device consulta sus comandos. Observa un `UPDATE_CALL_POLICY` en estado enviado.
5. La persona del panel consulta el estado de aplicación. Observa todavía `PENDING`.
6. El device confirma ese comando con un ack `ok`.
7. La persona del panel consulta el estado de aplicación. Observa `APPLIED` y último ack `ok` con una hora.
8. Consulta otra vez la foto de la agenda. Observa los mismos dos contactos y la misma hora de sincronización que
   antes de guardar: guardar la política no cambió la agenda.
9. La persona del panel guarda la política en modo `ALL_CONTACTS`, con los mismos números y región. Observa `200`.
10. Consulta el estado de aplicación. Observa `PENDING` y el último ack `ok` del paso 7, con la misma hora.
