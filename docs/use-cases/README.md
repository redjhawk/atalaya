# Casos de uso

## command

Cola de comandos (`docs/specifications/command-queue/functional.md`, `FR-COMMAND`).

- [UC-COMMAND-001](command/UC-COMMAND-001-forzar-actualizacion.md): forzar actualización desde el panel.
- [UC-COMMAND-002](command/UC-COMMAND-002-consultar-comandos.md): el device consulta sus comandos.
- [UC-COMMAND-003](command/UC-COMMAND-003-confirmar-comando.md): el device confirma un comando con un ack.

FR-COMMAND-023 (formato de comando y de ack en `server/README.md`) es el contrato que el locator sigue
en UC-COMMAND-002 y UC-COMMAND-003.
