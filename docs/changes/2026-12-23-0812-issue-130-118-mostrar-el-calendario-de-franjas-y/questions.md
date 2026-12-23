# Preguntas para #130

La especificación parcial está en `docs/specifications/lock-panel/functional.md` (`FR-LOCKPANEL`). Los requisitos que
dependen de estas preguntas quedan fuera hasta tener respuesta.

1. **Dónde va la sección de bloqueo en el panel.** La cabecera del mapa ya lleva días, «Actualizar ahora» y el estado
   del device, y el editor puede tener hasta 50 franjas.
   - a) Una página propia por device («Bloqueo»), enlazada desde el mapa y desde el listado de devices, con enlace de
     vuelta al mapa. (Propuesta.)
   - b) Una sección más dentro de la página del mapa, bajo el estado del device.
   - c) Otra (indicar).

2. **Qué es «el último ack» que debe verse.** Hoy el server no guarda cuándo llega un ack ni lo devuelve en
   `GET /policies/{device}/lock-state`, que tiene exactamente `state`, `origin`, `since` y `desired`.
   - a) El último `LOCK`/`UNLOCK` del device con su tipo, `reason`, estado (`pending`, `sent`, `ok`, `error`), hora de
     creación y, si tiene ack, hora y resultado del ack. El server empieza a guardar la hora del ack y lo añade a
     `lock-state` en un campo nuevo (p. ej. `last_command`). (Propuesta.)
   - b) Solo la hora y el resultado (`ok`/`error`) del último ack de un `LOCK`/`UNLOCK`, en un campo nuevo de
     `lock-state`; nada de comandos sin ack.
   - c) No hace falta nada nuevo: basta con `since` (hora del último ack `ok` que cambió el estado).

3. **Cuándo la política está «aplicada» o «pendiente».** Tras un ack `error` el server no reenvía nada (exclusión de
   `lock-schedules`), así que el estado de bloqueo puede quedarse distinto del deseado sin ningún comando en curso.
   - a) Dos valores: «aplicada» si el estado de bloqueo coincide con el deseado; «pendiente» si no, también tras un
     ack `error`.
   - b) Tres valores: «aplicada» si coinciden; «pendiente» si no coinciden y hay un `LOCK`/`UNLOCK` en `pending` o
     `sent`; «no aplicada (el device respondió con error)» si no coinciden y el último `LOCK`/`UNLOCK` tiene ack
     `error`. Requiere la respuesta a) de la pregunta 2. (Propuesta.)
   - c) Otra (indicar).

4. **Si el estado de bloqueo se actualiza solo con la sección abierta**, para ver llegar el ack tras pulsar
   «Bloquear ahora».
   - a) No: se carga al abrir, tras guardar franjas y tras pedir un bloqueo manual; para ver el ack hay que recargar.
   - b) Sí: se vuelve a pedir cada 10 s mientras la pestaña está visible. (Propuesta.)
   - c) Sí, pero solo mientras el estado no está aplicado, cada 10 s.
