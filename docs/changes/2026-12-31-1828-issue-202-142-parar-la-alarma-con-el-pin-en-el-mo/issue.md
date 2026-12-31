# Issue #202 [#142] Parar la alarma con el PIN en el móvil

Part of #142

**Outcome**
Quien lleva el móvil puede parar la alarma si se ha disparado por error, escribiendo el PIN de alarma, sin que un ladrón pueda silenciarla probando PINs.

**Situation**
El use case 2 de #142 hace sonar la sirena y la para por orden, por los 15 min o por fin del modo. El use case 3 hace llegar al device la huella del PIN de alarma (o que no hay PIN). Falta pararla desde el móvil.

**Visible behavior**
- Mientras suena, el locator muestra una pantalla que pide el PIN de alarma.
- PIN correcto → la alarma se para, el móvil recupera su sonido de antes, y el server recibe «parada, con el PIN en el móvil».
- PIN incorrecto → la alarma sigue sonando y la pantalla dice que es incorrecto.
- Tras 5 intentos fallidos → la pantalla no acepta más PIN durante 15 minutos y lo dice; la alarma sigue.
- Sin PIN configurado → la pantalla dice que no se puede parar desde el móvil; no pide PIN.

**Decision rules**
1. El PIN se comprueba en el móvil contra la huella recibida; funciona sin red.
2. 5 intentos fallidos bloquean la entrada de PIN 15 minutos, aunque se reinicie el locator.
3. Cada intento fallido se informa al server para el historial del modo (cuándo), sin enviar nunca el PIN tecleado.
4. Sin red, los intentos fallidos y la parada con PIN se envían al recuperar la conexión.
5. Desactivar el modo con la credencial de Android (#229) sigue parando la alarma, con o sin PIN.

**Acceptance examples**
- PIN «4821» configurado, sonando, teclear «4821» → se calla; server: «parada, con el PIN en el móvil».
- Teclear «0000» → sigue sonando; server registra un intento fallido.
- 5 fallos → «bloqueado 15 min»; un sexto intento no se acepta, ni siquiera el correcto.
- Sin PIN configurado → la pantalla no pide PIN y explica que no se puede parar desde el móvil.
- Sin red, teclear el PIN correcto → se calla; al volver la red, el server recibe la parada.

**Feature path**
1. Configurar un PIN de alarma en el panel y hacer sonar la alarma.
2. En el móvil, teclear un PIN incorrecto → sigue sonando; el historial del modo muestra un intento fallido.
3. Teclear el PIN correcto → se calla; el panel muestra «parada, con el PIN en el móvil».

**Out of scope**
- El PIN de bloqueo de Android (#140).
- Pararla sin PIN desde el móvil.

**Documentation**
- `apps/locator/README.md`: cómo parar la alarma con el PIN, el bloqueo tras 5 fallos y que el PIN nunca sale del móvil; la verificación manual en el device.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #200 Hacer sonar la sirena en el móvil al recibir la orden
- #201 Configurar el PIN de alarma de cada device en el panel



## Comments by trusted authors

