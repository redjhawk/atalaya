# Issue #157 [#141] Purgar las capturas del server a los 30 días

Part of #141

**Outcome**
Las ráfagas (registro y archivos) con más de 30 días se eliminan del server junto con la purga de retención existente (ver docs/specifications/retention).

**Acceptance**
- Una ráfaga de 31 días desaparece del panel y del disco; una de 29 días se conserva.
- La purga no toca otros datos.

**Component**: server.

## Blocked by

- #155

## Comments by trusted authors

