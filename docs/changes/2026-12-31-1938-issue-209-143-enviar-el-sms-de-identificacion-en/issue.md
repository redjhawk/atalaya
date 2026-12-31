# Issue #209 [#143] Enviar el SMS de identificación en silencio

Part of #143

**Outcome**
Cuando la familia lo pide desde el panel, el móvil manda en silencio un SMS al número elegido, y la familia ve el número de la SIM que lleva puesta, sin que quien tiene el móvil lo note.

**Situation**
El use case 5 de #143 entrega al móvil la orden con el número destino y espera su confirmación. El use case 4 ya manda SMS discretos desde la SIM.

**Visible behavior**
- Al recibir la orden, el móvil manda al número elegido un SMS con el nombre del device y la hora.
- Sin notificación, sin sonido y sin rastro en la app de Mensajes.
- Confirma «enviado» al server, o «error» con el motivo (sin SIM, sin saldo, sin servicio).

**Decision rules**
1. El SMS no lleva contenido del móvil (ni contactos, ni mensajes, ni ubicación).
2. Sin SIM o sin servicio, no se reintenta en bucle: confirma error.
3. La orden se ejecuta aunque llegue tarde, mientras el modo antirrobo siga activo; si ya no lo está, confirma error «modo no activo» sin enviar.

**Acceptance examples**
- SIM con saldo → el número elegido recibe «<device> <hora>» desde el número de la SIM; Mensajes no lo muestra.
- Sin SIM → error «sin SIM»; no se envía nada.
- Orden recibida con el modo ya desactivado → error «modo no activo».

**Feature path**
1. En el panel, con el modo activo, pedir el número por SMS a un número configurado.
2. Ese teléfono recibe el SMS desde el número de la SIM del móvil; el panel muestra «enviado»; en el móvil no aparece nada.

**Out of scope**
- Hacer que el móvil llame o descuelgue (otra petición).

**Documentation**
- `apps/locator/README.md` (y `agent/README.md` si el agente borra el rastro con root): el SMS de identificación y su verificación manual.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #208 Pedir el número por SMS desde el panel
- #207 Avisar desde la SIM nueva


## Comments by trusted authors

