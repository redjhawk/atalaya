# UC-AGENTKIOSK-002: Quitar el refuerzo al pasar a `NORMAL`

Especificación: `docs/specifications/agent-kiosk-hardening/functional.md`.

## Actor

Agente (`atalaya-agent`).

## Precondiciones

- El refuerzo está aplicado (UC-AGENTKIOSK-001).

## Flujo principal

1. El locator pasa el estado del kiosko a `NORMAL`.
2. Como mucho 10 s después, el agente lo detecta (FR-AGENTKIOSK-001).
3. Restaura el lanzador real como pantalla de inicio (FR-AGENTKIOSK-008).
4. Vuelve a permitir la barra de notificaciones, los ajustes rápidos y Recientes (FR-AGENTKIOSK-009).
5. Deja de suspender exactamente las suspendidas por el refuerzo; las que ya lo estaban antes siguen suspendidas
   (FR-AGENTKIOSK-010).
6. Deja de devolver el kiosko al frente (FR-AGENTKIOSK-011).
7. Borra lo recordado y escribe en el log una línea con la hora de la retirada (FR-AGENTKIOSK-017).

## Flujos alternativos

- El locator no está instalado: el agente trata el estado como `NORMAL` y quita el refuerzo si estaba aplicado
  (FR-AGENTKIOSK-002).
- El refuerzo no estaba aplicado: no emite ninguna orden (FR-AGENTKIOSK-001).
- Falla algún comando de restauración: se aplica el resto, se deja una línea en el log y se reintenta en el siguiente
  ciclo (FR-AGENTKIOSK-016).

## Postcondiciones

- El device queda como antes del refuerzo en pantalla de inicio, barra de estado, ajustes rápidos y suspensión de cada
  paquete (FR-AGENTKIOSK-012).

## Requisitos

FR-AGENTKIOSK-001, FR-AGENTKIOSK-002, FR-AGENTKIOSK-008 a FR-AGENTKIOSK-012.
