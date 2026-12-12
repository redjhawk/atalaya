# Feature path: supresión de un device desde el panel (issue #117)

El server en marcha solo tiene el device de prueba, dado de alta al arrancar, así que nunca tiene más de 7 días: el
verificador solo puede ver el lado «no suprimible». La supresión en sí, el borrado en todas las tablas, la
atomicidad, el cierre de la conexión de comandos, el rechazo posterior de la huella, el nuevo alta tras suprimir, la
medida desde el momento del alta y el límite de 7 días exactos necesitan que pase el tiempo: los cubren los tests de
integración con reloj controlado de los criterios de aceptación 1 a 7 de `device-deletion`. La acción **Suprimir** y
su confirmación las ve solo un navegador (criterios 1, 2 y 8). Valores ficticios.

## Un device visto hace poco no se puede suprimir

1. La persona del panel pide el listado de devices. Observa el device de prueba con `deletable: false`.
2. El device envía un lote con un fix y una muestra con su huella. Observa una respuesta de éxito.
3. La persona del panel pide directamente la supresión del device de prueba. Observa que se rechaza con `409`.
4. Pide otra vez el listado de devices. Observa el device de prueba, todavía con `deletable: false` y con su último
   contacto.
5. Consulta el estado del device. Observa su último contacto y la muestra enviada en el paso 2.
6. El device envía otro lote con su huella. Observa que se acepta.
