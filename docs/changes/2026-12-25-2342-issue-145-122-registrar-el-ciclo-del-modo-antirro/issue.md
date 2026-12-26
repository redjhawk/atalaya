# Issue #145 [#122] Registrar el ciclo del modo antirrobo de un device

Part of #122

**Outcome**
El server guarda las activaciones del modo antirrobo de un device y aplica su ciclo: activar, renovar y desactivar desde el panel (login actual, sin permisos por cuenta; #119 los añadirá). Cada activación y renovación fija un fin a 1 hora desde ese momento; se puede renovar indefinidamente. Al llegar el fin, la activación se desactiva sola. Cada evento (activación, renovación, desactivación manual o automática, quién y cuándo) queda registrado.

**Acceptance**
- Activar un device sin activación vigente crea una activación con fin a +1 h.
- Renovar una vigente mueve el fin a +1 h desde ese momento y registra la renovación.
- Desactivar, o pasar el fin sin renovar, cierra la activación y registra el motivo.
- Activar con una activación vigente no crea una segunda.
- Rutas solo en el listener del panel; el estado es visible para el device en el listener de device.
- Nunca hay una activación sin fin.

**Notes**
SOS-adjacent: requiere revisión humana. Sin captura ni avisos aún.

## Comments by trusted authors

