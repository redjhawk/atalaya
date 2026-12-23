# UC-AGENTKIOSK-003: Devolver el kiosko al frente

Especificación: `docs/specifications/agent-kiosk-hardening/functional.md`.

## Actor

Persona del device y agente (`atalaya-agent`).

## Precondiciones

- El refuerzo está aplicado (estado `LOCKED`) y el kiosko está visible.

## Flujo principal

1. Una pantalla no permitida pasa al frente (otra app, el marcador normal de la app de teléfono, un paquete que Android
   no dejó suspender).
2. Como mucho 2 s después, el agente lo detecta y vuelve a poner el kiosko al frente (FR-AGENTKIOSK-006).
3. El agente no escribe nada en el log por esta comprobación (FR-AGENTKIOSK-017).

## Flujos alternativos

- Pasa al frente una pantalla permitida (kiosko, pantalla de bloqueo, menú de encendido con llamada de emergencia,
  marcador de emergencia, pantalla de una alarma, pantalla de llamada): el agente no hace nada
  (FR-AGENTKIOSK-006).
- Entra una llamada: se ve la pantalla de llamada, se puede contestar, hablar y colgar; al terminar se ve el kiosko
  (FR-AGENTKIOSK-007).
- Suena una alarma del reloj: se puede parar desde su pantalla; al terminar se ve el kiosko (FR-AGENTKIOSK-007).
- La persona usa la llamada de emergencia, el SOS de Android, el volumen o el botón de encendido: el refuerzo no lo
  impide (FR-AGENTKIOSK-007).
- El estado es `NORMAL`: el agente nunca devuelve el kiosko (FR-AGENTKIOSK-011).

## Postcondiciones

- La persona solo ve pantallas permitidas o el kiosko; no puede hacer llamadas salientes que no sean de emergencia.

## Requisitos

FR-AGENTKIOSK-006, FR-AGENTKIOSK-007, FR-AGENTKIOSK-011, FR-AGENTKIOSK-017.
