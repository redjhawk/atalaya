# Issue #199 [#142] Hacer sonar y parar la alarma desde el panel

Part of #142

**Outcome**
Quien entra al panel puede hacer sonar a todo volumen el móvil de un device con el modo antirrobo activo, y pararlo, para encontrarlo o espantar a quien lo tenga, viendo en todo momento si de verdad está sonando.

**Situation**
#145 registra el ciclo del modo antirrobo (activar, renovar, desactivar, fin a 1 h) y su historial de eventos. Las órdenes al device van por la cola de comandos existente, con su ack (`ok`/`error`). No hay permisos por cuenta: actúa el login actual del panel (#119 los añadirá). Este slice entrega el lado del server y del panel; la sirena en el móvil es el siguiente use case, así que aquí el device se prueba con un device simulado que confirma las órdenes.

**Visible behavior**
- Con el modo activo, la vista del device en el panel muestra «Hacer sonar» y «Parar» y el estado de la alarma.
- «Hacer sonar» → el estado pasa a **pendiente** hasta que el device la recibe; cuando el device confirma, **sonando**, con los minutos que faltan para que se pare sola (15 min desde que empezó a sonar).
- «Parar» → orden de parar al device; cuando confirma, **parada** con el motivo «desde el panel».
- El device puede informar de que ha parado por otro motivo (a los 15 minutos, con el PIN en el móvil, por fin del modo); el estado pasa a **parada** con ese motivo.
- Si el device responde con error al hacerla sonar → **error**.
- Con el modo desactivado los botones no aparecen, y las rutas rechazan la orden sin cambiar nada.
- Al desactivarse el modo (a mano o por su fin) se manda la orden de parar si estaba sonando o pendiente.

**Decision rules**
1. Solo se puede hacer sonar con el modo antirrobo activo.
2. Una orden de hacer sonar que el device no ha recibido caduca a los 15 minutos desde que se pulsó; caducada, no se entrega y el estado pasa a parada con motivo «caducada sin entregar».
3. «Parar» o el fin del modo anulan una orden de hacer sonar todavía pendiente: no se entrega.
4. Pulsar «Hacer sonar» con una orden pendiente o con la alarma sonando no crea otra orden.
5. Hacer sonar la alarma no manda SMS ni hace llamadas a los números configurados.
6. Cada alarma queda en el historial del modo: quién la pulsó, cuándo empezó a sonar, cuándo y por qué paró, y los intentos de PIN fallidos que el device informe.
7. Las rutas de la alarma solo existen en el listener del panel; el device recibe las órdenes y confirma por su listener habitual (mTLS).

**Acceptance examples**
- Modo activo, device conectado, pulsar «Hacer sonar» → pendiente; el device confirma → sonando, «quedan 15 min».
- Sonando, pulsar «Parar» → el device confirma → parada, motivo «desde el panel».
- Device sin red, pulsar «Hacer sonar», el device vuelve a los 10 min → la recibe y suena.
- Device sin red, pulsar «Hacer sonar», el device vuelve a los 16 min → no la recibe; estado parada, «caducada sin entregar».
- Orden pendiente y se desactiva el modo → la orden no se entrega nunca.
- Modo desactivado, petición directa de hacer sonar → rechazada; no hay comando nuevo.
- Device informa de parada «a los 15 minutos» → parada con ese motivo en el panel y en el historial.

**Feature path**
1. Activar el modo antirrobo de un device desde el panel.
2. Abrir la vista del device → aparecen «Hacer sonar», «Parar» y el estado.
3. Pulsar «Hacer sonar» → pendiente; el device simulado confirma → sonando con los minutos restantes.
4. Pulsar «Parar» → parada, «desde el panel».
5. Desactivar el modo → los botones desaparecen; el historial del modo muestra la alarma con su inicio, fin y motivo.

**Out of scope**
- La sirena en el móvil (siguiente use case de #142).
- El PIN de alarma y pararla desde el móvil (use cases 3 y 4 de #142).
- Hacerla sonar con el modo desactivado, flash, pantalla o sonido personalizado.
- La vista del historial en el panel es #153; aquí solo se registra.

**Documentation**
- `server/README.md`: las rutas de la alarma en el listener del panel, sus estados y motivos de parada, la caducidad de 15 min y que no avisa por SMS.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #145 Registrar el ciclo del modo antirrobo de un device


## Comments by trusted authors

