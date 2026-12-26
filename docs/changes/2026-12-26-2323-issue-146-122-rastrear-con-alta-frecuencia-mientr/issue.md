# Issue #146 [#122] Rastrear con alta frecuencia mientras el modo antirrobo está activo

Part of #122

**Outcome**
Mientras hay una activación vigente, el locator envía un fix de alta precisión cada 30 s, esté o no en movimiento, y vuelve al rastreo normal al desactivarse o expirar. El server entrega al device el estado del modo por el canal de comandos/estado existente.

**Acceptance**
- Con el modo activo, el locator emite fixes cada 30 s aunque la actividad sea estática.
- Al desactivarse o expirar, se restablece la cadencia normal.
- Los fixes se ven en el histórico y el mapa del panel.
- Test JVM con fakes de localización, reloj y servidor local.

**Notes**
Respeta ADR 0006 y 0005 (el rastreo sigue sin interruptor ni modo oculto).

## Blocked by

- #145

## Comments by trusted authors

