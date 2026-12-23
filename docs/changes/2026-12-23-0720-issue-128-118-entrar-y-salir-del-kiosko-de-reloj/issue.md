# Issue #128 [#118] Entrar y salir del kiosko de reloj en el locator

Part of #118

**Outcome**
El locator muestra un kiosko de reloj (hora, fecha y batería) en las franjas configuradas y al recibir LOCK/UNLOCK, también sin red.

**Comportamiento**
- `ClockLockActivity` a pantalla completa inmersiva, `singleInstance`, `excludeFromRecents`, intercepta Back.
- Planificador local (AlarmManager) con la última configuración de franjas guardada en el device; reevalúa ante cambio de hora o zona horaria; franjas que cruzan medianoche, hora local.
- Recibe LOCK/UNLOCK (`reason: schedule|manual`) y responde con ack; manual manda hasta el siguiente cambio de franja.
- Al arrancar consulta las franjas y reaplica el estado; sin contactos ni llamadas en el kiosko.
- Emergencias, SOS, alarmas y medios no se ven afectados.

**Criterios de aceptación**
- Tests JVM con fakes de reloj y servidor local: franja, medianoche, cambio de zona, manual sobre franja, ack.

**Componente:** locator.

## Blocked by

- #127

## Comments by trusted authors

