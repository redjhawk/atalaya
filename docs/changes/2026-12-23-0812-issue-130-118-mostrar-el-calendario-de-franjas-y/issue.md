# Issue #130 [#118] Mostrar el calendario de franjas y el estado de bloqueo en el panel

Part of #118

**Outcome**
El operador edita las franjas semanales en el panel, fuerza LOCK/UNLOCK y ve el estado de bloqueo real del device (`NORMAL`/`LOCKED`, origen, desde cuándo) según el último ack, junto con si la política está aplicada o pendiente y el último ack.

**Criterios de aceptación**
- Tests de integración y de navegador del panel: editar franjas, botones LOCK/UNLOCK, estado real vs pendiente.

**Componente:** server.

## Blocked by

- #127

## Comments by trusted authors

### redjhawk at 2026-12-23T13:44:20Z

Respuestas: se aceptan las cuatro propuestas.

1. **a)** Una página propia por device («Bloqueo»), enlazada desde el mapa y desde el listado de devices, con enlace de vuelta al mapa.
2. **a)** El último `LOCK`/`UNLOCK` del device con su tipo, `reason`, estado (`pending`, `sent`, `ok`, `error`), hora de creación y, si tiene ack, hora y resultado del ack. El server empieza a guardar la hora del ack y lo añade a `lock-state` en un campo nuevo (`last_command`).
3. **b)** Tres valores: «aplicada» si el estado coincide con el deseado; «pendiente» si no coinciden y hay un `LOCK`/`UNLOCK` en `pending` o `sent`; «no aplicada (el device respondió con error)» si no coinciden y el último `LOCK`/`UNLOCK` tiene ack `error`.
4. **b)** Se vuelve a pedir cada 10 s mientras la pestaña está visible.

