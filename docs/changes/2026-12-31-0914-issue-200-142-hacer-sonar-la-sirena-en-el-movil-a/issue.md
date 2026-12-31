# Issue #200 [#142] Hacer sonar la sirena en el móvil al recibir la orden

Part of #142

**Outcome**
Cuando la familia pulsa «Hacer sonar» en el panel, el móvil suena con una sirena a todo volumen y vibra, aunque esté en silencio o en no molestar, para que se pueda encontrar o para espantar a quien lo tenga; al pararse, el móvil queda como estaba.

**Situation**
El use case anterior (server y panel) entrega las órdenes de hacer sonar y parar por la cola de comandos y espera la confirmación del device con el estado y el motivo de parada. El locator ya recibe y confirma comandos. La alarma solo existe con el modo antirrobo activo (#145).

**Visible behavior**
- Al recibir la orden de hacer sonar → el móvil reproduce una sirena por el altavoz a volumen máximo y vibra, aunque esté en silencio, en vibración o en no molestar; confirma «sonando» al server.
- Al recibir la orden de parar → se para y confirma «parada, desde el panel».
- A los 15 minutos de sonar sin que nadie la pare → se para sola y lo informa con el motivo «a los 15 minutos».
- Si el modo antirrobo deja de estar activo → se para y lo informa con el motivo «fin del modo».
- Al pararse por cualquier motivo, el móvil recupera el volumen y el modo de sonido (normal, vibración o silencio) que tenía antes de sonar.
- Si el móvil no puede reproducir la sirena → confirma «error» y no cambia el volumen ni el modo de sonido.

**Decision rules**
1. Suena aunque el usuario baje el volumen o active el silencio mientras suena: el volumen vuelve al máximo.
2. Nunca suena más de 15 minutos seguidos por orden.
3. Una segunda orden de hacer sonar mientras ya suena no reinicia los 15 minutos ni crea otra sirena.
4. No hay botón para pararla en el locator (pararla con PIN es otro use case de #142); desactivar el modo con la credencial de Android (#229) sí la para.
5. La alarma no graba, no fotografía y no guarda ni envía ningún registro de llamadas ni de audio.

**Acceptance examples**
- Móvil en silencio, llega «hacer sonar» → suena la sirena a volumen máximo y vibra; el server recibe «sonando».
- Sonando, llega «parar» → se calla y el móvil vuelve a silencio; el server recibe «parada, desde el panel».
- Sonando, pasan 15 min → se calla sola; el server recibe «parada, a los 15 minutos».
- Sonando, se desactiva el modo → se calla; el server recibe «parada, fin del modo».
- Sonando, alguien baja el volumen → el volumen vuelve al máximo.

**Feature path**
1. Con el modo antirrobo activo y el móvil en silencio, pulsar «Hacer sonar» en el panel.
2. El móvil suena y vibra; el panel pasa a «sonando».
3. Pulsar «Parar» → el móvil se calla, vuelve a silencio y el panel muestra «parada, desde el panel».

**Out of scope**
- Pararla con PIN en el móvil (use case 4 de #142).
- Flash, encender la pantalla o elegir el sonido.
- Hacerla sonar con el modo desactivado.

**Documentation**
- `apps/locator/README.md`: la alarma del modo antirrobo, qué permisos o roles necesita para sonar en no molestar, y la lista manual de verificación en el device (silencio, no molestar, parada a los 15 min, volumen restaurado).
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #199 Hacer sonar y parar la alarma desde el panel



## Comments by trusted authors

