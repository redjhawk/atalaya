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

### redjhawk at 2026-12-23T13:44:19Z

Respuestas:

1. **a)** Todas las apps con icono en el lanzador (lo que la persona puede abrir), salvo la lista mínima. No se suspenden servicios del sistema como Google Play services, ni lo que Android se niega a suspender.
2. **a)** La app de teléfono entra en la lista mínima y solo su pantalla de llamada (entrante o en curso) está permitida al frente. El marcador normal no está permitido, así que las salientes que no sean de emergencia siguen sin poder hacerse.
3. **b)** Una app que está reproduciendo cuando se aplica el refuerzo no se suspende hasta que deja de reproducir. Detecta la reproducción con `dumpsys media_session` (estado de las sesiones), nunca con nada que capture o grabe: el test "the module never captures" de `agent/tests/run.sh` prohíbe en el módulo palabras como `audio` o `record`, y esa protección se mantiene.
4. a) **10 s** como mucho para aplicar o quitar el refuerzo tras cambiar el estado del kiosko. b) **2 s** como mucho para devolver el kiosko al frente cuando pasa al frente otra pantalla no permitida. El ciclo de 5 minutos del watchdog sigue como está para lo demás.

Nota: `agent/` ya es un componente de la factoría (PR #188): el código va en `agent/module/**` y sus tests en `agent/tests/` (fakes de cada comando nuevo: `cmd`, `settings`, `wm`, `pm suspend`...). El merge lo hace el propietario tras probar cada comando en el XCover.

