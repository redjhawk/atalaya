# UC-AGENTKIOSK-004: Reproducción en curso y apps nuevas durante el refuerzo

Especificación: `docs/specifications/agent-kiosk-hardening/functional.md`.

## Actor

Agente (`atalaya-agent`), en el ciclo del watchdog (5 min o `WATCH_INTERVAL`).

## Precondiciones

- El refuerzo está aplicado, o se está aplicando (UC-AGENTKIOSK-001).

## Flujo principal

1. Al aplicar el refuerzo, una app tiene una sesión multimedia en reproducción, según `dumpsys media_session`.
2. El agente no la suspende (FR-AGENTKIOSK-020); su audio o vídeo sigue sonando con el kiosko visible.
3. La persona pausa o para la reproducción.
4. En el siguiente ciclo, el agente suspende la app y pasa a contar como suspendida por el refuerzo
   (FR-AGENTKIOSK-020).
5. Al pasar a `NORMAL`, la app vuelve a abrirse (UC-AGENTKIOSK-002).

## Flujos alternativos

- La app sigue reproduciendo en el ciclo siguiente: no se suspende todavía.
- Se instala una app con icono con el refuerzo aplicado: en el siguiente ciclo se suspende con las mismas reglas y
  cuenta como suspendida por el refuerzo (FR-AGENTKIOSK-021).
- La pantalla de la app reproduciendo pasa al frente: no está permitida y se devuelve el kiosko (UC-AGENTKIOSK-003).
- El agente solo mira el estado de las sesiones multimedia; nunca captura, graba ni escucha (FR-AGENTKIOSK-018,
  FR-AGENTKIOSK-020).

## Postcondiciones

- Ninguna app con icono fuera de la lista mínima queda abierta, salvo las que reproducen.

## Requisitos

FR-AGENTKIOSK-020, FR-AGENTKIOSK-021, FR-AGENTKIOSK-022.
