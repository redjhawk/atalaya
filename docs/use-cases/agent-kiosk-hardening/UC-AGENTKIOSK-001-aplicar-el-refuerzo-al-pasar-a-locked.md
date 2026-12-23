# UC-AGENTKIOSK-001: Aplicar el refuerzo al pasar a `LOCKED`

Especificación: `docs/specifications/agent-kiosk-hardening/functional.md`.

## Actor

Agente (`atalaya-agent`), que sigue el estado del kiosko que decide el locator.

## Precondiciones

- El módulo está instalado y el locator está instalado.
- El refuerzo no está aplicado y el estado del kiosko es `NORMAL`.

## Flujo principal

1. El locator pasa el estado del kiosko a `LOCKED` y muestra el kiosko.
2. Como mucho 10 s después, el agente detecta el cambio (FR-AGENTKIOSK-001).
3. El agente guarda en su directorio cuál es el lanzador real y qué paquetes ya estaban suspendidos
   (FR-AGENTKIOSK-013).
4. Fija el kiosko como pantalla de inicio (FR-AGENTKIOSK-003).
5. Desactiva la barra de notificaciones, los ajustes rápidos y Recientes (FR-AGENTKIOSK-004).
6. Suspende todas las apps con icono salvo la lista mínima, las apps reproduciendo y las que Android rechaza
   (FR-AGENTKIOSK-005), y guarda cuáles ha suspendido.
7. Escribe en el log una línea con la hora de la aplicación, sin ids ni lista de apps (FR-AGENTKIOSK-017).

## Flujos alternativos

- El estado `LOCKED` ya estaba aplicado: el agente no repite ningún cambio ni escribe en el log
  (FR-AGENTKIOSK-001, FR-AGENTKIOSK-017).
- Ninguna app que suspender: el resto del refuerzo se aplica igual.
- Un paquete sin icono (servicio del sistema): no se suspende (FR-AGENTKIOSK-005).
- Un paquete ya suspendido antes: no cuenta como suspendido por el refuerzo (FR-AGENTKIOSK-010).

## Postcondiciones

- Inicio, Recientes, la barra y los ajustes rápidos no sacan del kiosko; las apps suspendidas no se abren.
- El agente recuerda lanzador real y suspendidas por el refuerzo.

## Requisitos

FR-AGENTKIOSK-001, FR-AGENTKIOSK-003, FR-AGENTKIOSK-004, FR-AGENTKIOSK-005, FR-AGENTKIOSK-013,
FR-AGENTKIOSK-017.
