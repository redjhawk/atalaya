# Issue #156 [#141] Mostrar las capturas registradas en el panel

Part of #141

**Outcome**
El panel (tras login, listener 8081) lista las ráfagas de cada device con fecha, hora y ubicación, y permite ver las fotos y reproducir el audio. Cada captura es visible; ninguna queda sin registro.

**Acceptance**
- Listado por device en orden cronológico inverso.
- Las fotos y el audio solo se sirven con sesión de panel.
- Sin sesión: redirección al login.

**Component**: server.

## Blocked by

- #155

## Comments by trusted authors

