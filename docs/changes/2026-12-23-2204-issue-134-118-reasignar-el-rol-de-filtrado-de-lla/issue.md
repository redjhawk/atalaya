# Issue #134 [#118] Reasignar el rol de filtrado de llamadas desde el agente

Part of #118

**Outcome**
Si el locator pierde `ROLE_CALL_SCREENING`, el agente se lo asigna de nuevo, tras actualizaciones y reinicios. **Requiere revisión humana (cambio privilegiado de Magisk).**

**Comportamiento**
- Asignación con `cmd role` en `service.sh` y tras actualizar el módulo o el locator; comprobación periódica.

**Criterios de aceptación**
- Scripts testeables con fake de `cmd role`: asigna si falta, no hace nada si ya está.

**Componente:** agent.

## Blocked by

- #133

## Comments by trusted authors

