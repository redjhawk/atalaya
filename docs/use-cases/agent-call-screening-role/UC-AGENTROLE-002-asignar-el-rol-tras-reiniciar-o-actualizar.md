# UC-AGENTROLE-002: Asignar el rol tras reiniciar o actualizar

Especificación: `docs/specifications/agent-call-screening-role/functional.md`.

## Actor

Agente (`atalaya-agent`); el operador instala o actualiza el módulo o el locator.

## Precondiciones

- El módulo está instalado.
- El locator no tiene el rol de filtrado de llamadas.

## Flujo principal

1. El device arranca, o se reinicia para aplicar una actualización del módulo.
2. En el primer ciclo tras arrancar, el agente comprueba el rol como en cualquier otro ciclo (FR-AGENTROLE-003).
3. El locator no lo tiene: el agente se lo asigna y escribe `call screening role assigned` en el log
   (FR-AGENTROLE-001, FR-AGENTROLE-003).

## Flujos alternativos

- Se instala, actualiza o reinstala el locator (ruta del APK distinta): en el ciclo siguiente el agente concede los
  permisos (FR-AGENTPERM-001), copia el APK y, si el rol falta, lo asigna en ese mismo ciclo (FR-AGENTROLE-004).
- El locator ya tiene el rol tras el reinicio o la actualización: el agente no asigna nada ni escribe por el rol
  (FR-AGENTROLE-002).

## Postcondiciones

- El locator tiene el rol sin que nadie toque el móvil.

## Requisitos

FR-AGENTROLE-001, FR-AGENTROLE-002, FR-AGENTROLE-003, FR-AGENTROLE-004.
