# Issue #204 [#143] Pedir y mostrar la información del device en el panel

Part of #143

**Outcome**
Quien entra al panel ve la batería, la red, el operador, la SIM y el IMEI del device durante un robo, con la fecha de cada lectura, para localizarlo y para una denuncia.

**Situation**
#145 registra el ciclo del modo antirrobo y su historial. Las órdenes al device van por la cola de comandos con ack. Actúa el login actual del panel (#119 añadirá permisos). Este slice es el lado del server y del panel; la respuesta del móvil es el use case siguiente, así que aquí se prueba con un device simulado.

**Visible behavior**
- Al activar el modo antirrobo, el server pide la información al device automáticamente.
- Con el modo activo, un botón «Pedir información» la vuelve a pedir.
- Mientras el device no responde, el panel muestra «pendiente» y sigue mostrando la última información recibida con su fecha.
- Al responder el device, el panel muestra: batería (porcentaje y si carga), red (wifi o datos y tipo, p. ej. 4G), operador, SIM (insertada o no, ICCID y número) e IMEI, con fecha y hora.
- Un dato que el device no da se muestra como «no disponible».
- Con el modo desactivado el botón no aparece y la ruta rechaza la petición sin cambiar nada; la última información recibida sigue visible.

**Decision rules**
1. La petición pendiente no caduca: el device responde cuando se conecte, aunque el modo ya haya terminado.
2. Pulsar el botón con una petición pendiente no crea otra.
3. IMEI e ICCID se muestran completos.
4. Cada lectura queda en el historial: el del modo antirrobo si está activo al recibirla; si no, el historial general del device.
5. Las rutas solo existen en el listener del panel; el device responde por su listener (mTLS).
6. Pedir la información no manda SMS ni llamadas.

**Acceptance examples**
- Activar el modo → aparece una petición pendiente; el device simulado responde → el panel muestra sus datos con la hora.
- Device sin red, pulsar el botón → «pendiente»; el device responde 3 horas después, con el modo ya terminado → se muestra y queda en el historial general.
- El device responde sin ICCID → «ICCID: no disponible».
- Modo desactivado, petición directa → rechazada.

**Feature path**
1. Activar el modo antirrobo de un device → «Información: pendiente».
2. El device simulado responde → batería, red, operador, SIM e IMEI con fecha.
3. Pulsar «Pedir información» → «pendiente»; responde → datos nuevos con la nueva hora.

**Out of scope**
- La respuesta del móvil (siguiente use case de #143).
- Cambios de SIM y SMS de identificación (otros use cases de #143).
- La vista del historial completo es #153.

**Documentation**
- `server/README.md`: la petición de información, sus campos, el estado pendiente y las rutas del panel.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #145 Registrar el ciclo del modo antirrobo de un device


## Comments by trusted authors

