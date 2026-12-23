# Issue #129 [#118] Reforzar el kiosko de reloj desde el agente

Part of #118

**Outcome**
Mientras dura el bloqueo, el agente (root) impide salir del kiosko. **Requiere revisión humana (cambio privilegiado de Magisk).**

**Comportamiento**
- Fija el kiosko como actividad home y restaura el launcher real al salir.
- Desactiva barra de estado y ajustes rápidos.
- `pm suspend` de todo salvo lista mínima (marcador de emergencia, reloj y alarmas, atalaya); `pm unsuspend` al salir.
- Si otra Activity pasa al frente, devuelve el kiosko.
- `service.sh` reaplica el bloqueo al arrancar si el estado era LOCKED.
- Verificar cada comando en Android 14.

**Criterios de aceptación**
- Scripts testeables con fakes de los comandos; al salir todo queda restaurado.

**Componente:** agent.

## Blocked by

- #128

## Comments by trusted authors

