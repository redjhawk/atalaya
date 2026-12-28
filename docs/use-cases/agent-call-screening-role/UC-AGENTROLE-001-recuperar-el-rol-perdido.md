# UC-AGENTROLE-001: Recuperar el rol de filtrado de llamadas perdido

Especificación: `docs/specifications/agent-call-screening-role/functional.md`.

## Actor

Agente (`atalaya-agent`), en el ciclo de cada 5 minutos.

## Precondiciones

- El módulo está instalado y el móvil ha arrancado.
- El locator (`LOCATOR_PACKAGE`) está instalado.

## Flujo principal

1. Alguien quita el rol al locator: elige otra app de filtrado de llamadas en los ajustes o la toma otra app.
2. En el ciclo siguiente, el agente lee quién tiene el rol de filtrado de llamadas del usuario `0`
   (FR-AGENTROLE-001, FR-AGENTROLE-005).
3. El locator no lo tiene: el agente se lo asigna en ese ciclo (FR-AGENTROLE-001).
4. El agente escribe `call screening role assigned` en el log, sin números de teléfono, ids, huellas ni ubicaciones
   (FR-AGENTROLE-001, FR-AGENTROLE-009).

## Flujos alternativos

- El locator ya tiene el rol: el agente no lo asigna y no escribe nada por el rol; un ciclo sin cambios no escribe ni
  copia nada (FR-AGENTROLE-002).
- El agente no puede leer quién tiene el rol: lo asigna como si faltara (FR-AGENTROLE-006).
- El locator no está instalado y no hay copia local de su APK: el agente no comprueba ni asigna el rol
  (FR-AGENTROLE-008).

## Postcondiciones

- El locator tiene el rol, o la asignación falló (UC-AGENTROLE-003).
- El agente solo ha asignado el rol de filtrado de llamadas y solo a `LOCATOR_PACKAGE`; ningún otro rol ni app ha
  cambiado (FR-AGENTROLE-009).

## Requisitos

FR-AGENTROLE-001, FR-AGENTROLE-002, FR-AGENTROLE-005, FR-AGENTROLE-006, FR-AGENTROLE-008, FR-AGENTROLE-009.
