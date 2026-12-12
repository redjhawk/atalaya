# Preguntas abiertas — issue #127

Lo ya especificado está en `docs/specifications/lock-schedules/functional.md` (franjas, su validación, la ruta del
device, el formato de `LOCK`/`UNLOCK` y el efecto del ack). Estas preguntas deciden el resto.

1. **¿Quién crea los comandos `LOCK`/`UNLOCK` con `reason: schedule`?**
   a) El server: con su reloj, al empezar una franja habilitada crea un `LOCK` y al acabar un `UNLOCK`, y los empuja
      por la conexión de comandos (o los deja en la cola). El device solo obedece; las franjas que lee por el device
      API son para aplicarlas sin red.
   b) El device: aplica las franjas por su cuenta con su reloj; el server nunca crea comandos `schedule` y `reason:
      schedule` solo existe si el device lo informa de otra forma.
   c) Los dos: el server los crea como en a) y el device además aplica las franjas sin red.

2. **¿En qué zona horaria se leen `start` y `end`?** (Solo importa si el server crea comandos, opciones a o c.)
   a) Una zona fija configurable del server (p. ej. `Europe/Madrid` por defecto), igual para todos los devices.
   b) La zona del sistema donde corre el server.
   c) Una zona por device, que se guarda con las franjas.

3. **¿Cómo pide la persona del panel un `LOCK`/`UNLOCK` manual?** Propuesta: `POST /policies/{device}/lock` y
   `POST /policies/{device}/unlock` en el panel, que crean el comando con `reason: manual` y responden como forzar
   actualización (`201` con el comando, en `sent` si el device está conectado y en `pending` si no). Además:
   a) Si ya hay un `LOCK`/`UNLOCK` pendiente del mismo tipo, ¿se devuelve ese (`200`, como `REQUEST_LOCATION`) o se
      crea otro?
   b) Si hay uno pendiente del tipo contrario (un `LOCK` sin entregar y se pide `UNLOCK`), ¿se anula el pendiente, o se
      entregan los dos en orden?

4. **¿Cómo se consulta el estado de bloqueo y qué es el «estado deseado»?** El criterio del issue habla de «estado
   real (no el deseado)». Propuesta: `GET /policies/{device}/lock-state` en el panel con `state`, `origin`, `since`.
   a) Solo el estado real (lo confirmado por el ack).
   b) El real y el deseado (lo que el server quiere ahora según franjas y orden manual, p. ej. `desired: LOCKED`).
   c) Otra forma (p. ej. dentro de `GET /status/{device}`).

5. **¿Qué es exactamente «hasta el siguiente cambio de franja»?** Propuesta: tras un `LOCK`/`UNLOCK` manual, el
   server no crea comandos `schedule` hasta el siguiente inicio o fin de cualquier franja habilitada; en ese instante
   vuelve a mandar lo que diga la franja. Además:
   a) ¿Un `PUT` de franjas durante la anulación manual la termina (manda de nuevo la franja) o la mantiene hasta el
      siguiente cambio de las franjas nuevas?
   b) Si un `UNLOCK` manual llega dentro de una franja y la franja acaba poco después, ¿el server envía igualmente el
      `UNLOCK` de fin de franja (redundante) o no envía nada?

6. **¿Qué pasa al guardar franjas que cubren el instante actual?** Si la persona del panel guarda a las 22:30 una franja
   de 22:00 a 07:00:
   a) El server crea en ese momento un `LOCK` con `reason: schedule`.
   b) No pasa nada hasta el siguiente inicio de franja.
   Y en el device: ¿el server le avisa por la conexión de comandos de que sus franjas cambiaron (p. ej. un comando
   nuevo para que vuelva a leerlas), o el device las vuelve a leer por su cuenta?
