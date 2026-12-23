# UC-AGENTKIOSK-006: Fallos al aplicar el refuerzo

Especificación: `docs/specifications/agent-kiosk-hardening/functional.md`.

## Actor

Agente (`atalaya-agent`).

## Precondiciones

- El estado del kiosko es `LOCKED` y el agente aplica el refuerzo.

## Flujo principal

1. Android se niega a suspender un paquete.
2. El agente lo deja sin suspender y no lo cuenta como suspendido por el refuerzo (FR-AGENTKIOSK-016).
3. Anota en el log, sin nombrarlo, una sola línea por aplicación del refuerzo, y no lo reintenta mientras dure
   (FR-AGENTKIOSK-016).
4. Su pantalla no está permitida al frente: si se abre, se devuelve el kiosko (FR-AGENTKIOSK-006).

## Flujos alternativos

- Falla otro comando (pantalla de inicio, barra de estado, ajustes rápidos): el agente aplica el resto, deja una línea
  en el log y reintenta en el siguiente ciclo mientras siga en `LOCKED` (FR-AGENTKIOSK-016).
- Un ciclo sin cambios de estado ni fallos nuevos no escribe nada (FR-AGENTKIOSK-017).
- El log nunca contiene ids, huellas, ubicaciones, nombres de paquetes ni la lista de apps (FR-AGENTKIOSK-017).

## Postcondiciones

- El refuerzo queda aplicado en lo posible y el fallo es visible en el log sin datos del device.

## Requisitos

FR-AGENTKIOSK-016, FR-AGENTKIOSK-017.
