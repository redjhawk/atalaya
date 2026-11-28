# Casos de uso

## command-websocket

Conexión de comandos por WebSocket (`docs/specifications/command-websocket/functional.md`, `FR-WS`).

- [UC-WS-001](command-websocket/UC-WS-001-abrir-la-conexion-de-comandos.md): el device abre la conexión de comandos y recibe sus comandos pendientes.
- [UC-WS-002](command-websocket/UC-WS-002-recibir-un-comando-conectado.md): forzar actualización con el device conectado.
- [UC-WS-003](command-websocket/UC-WS-003-confirmar-un-comando-por-la-conexion.md): el device confirma un comando por la conexión.
- [UC-WS-004](command-websocket/UC-WS-004-mantener-y-cerrar-la-conexion.md): mantener viva y cerrar la conexión de comandos.

FR-WS-026 (documentación de la conexión en `server/README.md`) es el contrato que el locator sigue en
UC-WS-001 a UC-WS-004.

## refresh-button

Botón «Actualizar ahora» del mapa (`docs/specifications/refresh-button/functional.md`, `FR-REFRESH`).

- [UC-REFRESH-001](refresh-button/UC-REFRESH-001-pedir-actualizacion-desde-el-mapa.md): pedir una actualización desde el mapa.
- [UC-REFRESH-002](refresh-button/UC-REFRESH-002-ver-el-fix-nuevo.md): ver el fix nuevo en el mapa.
