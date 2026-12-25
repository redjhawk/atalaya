# UC-AGENTTEST-003: Leer cómo correr la suite en el README del agente

Especificación: `docs/specifications/agent-test-suite/functional.md` (#215, parte de #214).

## Actor

Mantenedor del agente.

## Precondiciones

- El cambio está implementado.

## Flujo principal

1. El mantenedor abre la sección de tests de `agent/README.md`.
2. Lee que la suite corre con `sh` y con `busybox sh`, y que los falsos funcionan también con una busybox de applets
   autónomos (FR-AGENTTEST-009).
3. Ejecuta los dos comandos desde la raíz, como en UC-AGENTTEST-001.

## Flujos alternativos

- Ninguno.

## Postcondiciones

- El mantenedor sabe con qué shells se prueba el agente y que añadir un falso no exige pasos para busybox.

## Requisitos

FR-AGENTTEST-009.
