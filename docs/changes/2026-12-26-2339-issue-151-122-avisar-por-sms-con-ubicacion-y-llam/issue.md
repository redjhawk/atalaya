# Issue #151 [#122] Avisar por SMS con ubicación y llamada a los números configurados del device

Part of #122

**Outcome**
El panel permite configurar por device los números de aviso del modo antirrobo (página de configuración y seguimiento del device). Cada activación, renovación y desactivación (también la automática) envía un SMS con la ubicación y hace una llamada a esos números. El aviso no puede suprimirse.

**Acceptance**
- Se pueden añadir, editar y quitar números en el panel; no se guardan datos reales en el código ni en los tests.
- Cada evento del ciclo dispara el SMS con la última ubicación y la llamada.
- Sin números configurados, el evento se registra y el panel avisa de que no hay destinatarios.
- Test con un fake del envío de SMS y de llamadas.

**Notes**
Supuesto: SMS y llamada salen del device (como la cascada del SOS), no del server; si se prefiere otro canal, el spec técnico lo decide. Requiere revisión humana.

## Blocked by

- #145

## Comments by trusted authors

