# Issue #208 [#143] Pedir el número por SMS desde el panel

Part of #143

**Outcome**
Durante un robo, la familia puede pedir desde el panel que el móvil le mande un SMS discreto, para conocer el número de la SIM que lleve puesta en ese momento.

**Situation**
#151 crea los números de aviso configurados. El use case 1 de #143 añade la información del device al panel. Este slice es el lado del server y del panel; el envío en el móvil es el use case siguiente (se prueba con un device simulado).

**Visible behavior**
- Con el modo antirrobo activo, un botón «Pedir el número por SMS» con un selector de uno de los números configurados.
- Al pulsarlo → «pendiente»; cuando el device confirma → «enviado»; si informa de fallo → «error» con el motivo.
- Sin números configurados, el botón explica que hay que configurar uno.
- Con el modo desactivado, el botón no aparece y la ruta rechaza la petición.

**Decision rules**
1. Solo con el modo antirrobo activo.
2. El SMS va a un solo número, el elegido, que debe estar entre los configurados.
3. Cada petición y su resultado quedan en el historial del modo.
4. Una petición pendiente al mismo número no se duplica.
5. Las rutas solo existen en el listener del panel.

**Acceptance examples**
- Modo activo, elegir un número y pulsar → «pendiente»; el device confirma → «enviado».
- El device informa de «sin saldo» → «error: sin saldo».
- Petición con un número que no está configurado → rechazada.
- Modo desactivado → rechazada.

**Feature path**
1. Activar el modo antirrobo y abrir la vista del device.
2. Elegir un número configurado y pulsar «Pedir el número por SMS» → «pendiente» → «enviado».

**Out of scope**
- El envío en el móvil (siguiente use case).
- Mandarlo con el modo desactivado o a varios números.

**Documentation**
- `server/README.md`: la petición del SMS de identificación, sus estados y la ruta.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #204 Pedir y mostrar la información del device en el panel
- #151 Avisar por SMS con ubicación y llamada a los números configurados del device


## Comments by trusted authors

