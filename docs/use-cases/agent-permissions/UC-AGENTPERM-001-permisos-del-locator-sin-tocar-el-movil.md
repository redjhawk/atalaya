# UC-AGENTPERM-001: Permisos del locator sin tocar el móvil

Especificación: `docs/specifications/agent-permissions/functional.md`.

## Actor

Agente (`atalaya-agent`), en el ciclo de cada 5 minutos.

## Precondiciones

- El módulo está instalado y el móvil ha arrancado.
- El locator está instalado.

## Flujo principal

1. El agente lee qué permisos declara el locator (FR-AGENTPERM-003).
2. En el primer ciclo, o si el locator se ha instalado o actualizado, concede los cinco permisos que declara
   (FR-AGENTPERM-001).
3. En los ciclos siguientes, si todos siguen concedidos, no hace nada ni escribe en el log.

## Flujos alternativos

- La persona revoca el reconocimiento de actividad en Ajustes: el ciclo siguiente lo concede de nuevo
  (FR-AGENTPERM-002).
- El locator todavía no declara el reconocimiento de actividad (anterior a #83): el agente concede los otros cuatro;
  no lo concede ni lo echa en falta, y el log no muestra fallos (FR-AGENTPERM-003).
- El agente no puede leer el estado de permisos: concede los cinco (FR-AGENTPERM-004).

## Requisitos

FR-AGENTPERM-001 a FR-AGENTPERM-004.
