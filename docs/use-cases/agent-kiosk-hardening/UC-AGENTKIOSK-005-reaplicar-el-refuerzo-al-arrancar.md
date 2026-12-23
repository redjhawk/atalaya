# UC-AGENTKIOSK-005: Reaplicar el refuerzo al arrancar el device

Especificación: `docs/specifications/agent-kiosk-hardening/functional.md`.

## Actor

Agente (`atalaya-agent`), al arrancar `service.sh`.

## Precondiciones

- El device se reinicia o se enciende.

## Flujo principal

1. El agente arranca y lee lo que recordó: si el refuerzo estaba aplicado, el lanzador real y las suspendidas por el
   refuerzo (FR-AGENTKIOSK-013).
2. Si el refuerzo estaba aplicado, lo vuelve a aplicar como mucho 10 s después de arrancar, sin esperar al locator
   (FR-AGENTKIOSK-014).
3. Después sigue el estado del kiosko que decide el locator (FR-AGENTKIOSK-001); si es `LOCKED`, el refuerzo se
   mantiene y el locator muestra el kiosko.

## Flujos alternativos

- Reinicio pasada la franja: el locator decide `NORMAL`; el agente quita el refuerzo con el lanzador real y las
  suspendidas recordadas y el device queda como antes (FR-AGENTKIOSK-014, FR-AGENTKIOSK-012).
- El refuerzo no estaba aplicado: el agente no cambia nada hasta que el estado sea `LOCKED` (FR-AGENTKIOSK-015).

## Postcondiciones

- Reiniciar el device no sirve para salir del kiosko ni deja el device suspendido sin kiosko.

## Requisitos

FR-AGENTKIOSK-012 a FR-AGENTKIOSK-015.
