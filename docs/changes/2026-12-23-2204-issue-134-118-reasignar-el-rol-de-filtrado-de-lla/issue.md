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

### redjhawk at 2026-12-25T18:38:44Z

Los tests del agente ya funcionan con la busybox del runner en `main` (#216, que cierra #215). Reanuda la issue: fusiona `main` en la rama y sigue desde donde se paró.

### redjhawk at 2026-12-25T21:33:28Z

He fusionado `main` en `ai-dev/issue-134` a mano, conservando los dos lados del conflicto en `agent/tests/run.sh`, y he vuelto a calcular `tests.lock` (commit `chore(factory): merge main into #134 (tests relocked)`). La suite pasa con `sh` y con `busybox sh`. Sigue con la implementación.

