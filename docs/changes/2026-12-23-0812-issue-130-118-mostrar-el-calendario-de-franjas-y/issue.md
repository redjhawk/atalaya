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

