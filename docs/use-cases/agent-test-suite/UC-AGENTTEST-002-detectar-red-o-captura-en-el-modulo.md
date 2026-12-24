# UC-AGENTTEST-002: Detectar un comando de red o de captura en el módulo

Especificación: `docs/specifications/agent-test-suite/functional.md` (#215, parte de #214).

## Actor

Mantenedor del agente, a mano o en CI, en el runner actual. La `grep` de busybox no acepta `--include`.

## Precondiciones

- El mantenedor está en la raíz del repositorio.
- El módulo no contiene comandos de red ni términos de captura, como está hoy.

## Flujo principal

1. El mantenedor ejecuta `sh agent/tests/run.sh` y `busybox sh agent/tests/run.sh`. Los checks "the module never talks
   to the network" y "the module never captures (camera, microphone, screen, messages)" pasan con los dos shells
   (FR-AGENTTEST-007).
2. Añade temporalmente `curl https://x` a un script del módulo y vuelve a ejecutar ambos. "the module never talks to
   the network" falla con los dos shells; el check mira los `*.sh` y el `.prop` del módulo y busca `curl`, `wget`,
   `nc`, `ncat`, `socat`, `telnet` y URL `http://` o `https://` (FR-AGENTTEST-004).
3. Quita `curl`, añade `screencap` y vuelve a ejecutar ambos. "the module never captures" falla con los dos shells; el
   check busca en los `*.sh`, sin distinguir mayúsculas, `screencap`, `screenrecord`, `camera`, `audio`, `record`,
   `sms`, `mmssms` y `content query` (FR-AGENTTEST-005).
4. Quita `screencap` y vuelve a ejecutar: los dos checks vuelven a pasar (FR-AGENTTEST-007).

## Flujos alternativos

- La herramienta de búsqueda termina con error (opción no admitida, fichero ilegible…): el check falla. Una salida
  vacía causada por un error nunca da el check por bueno (FR-AGENTTEST-006).

## Postcondiciones

- Los checks de alcance detectan de verdad un comando de red o de captura con los dos shells.
- El módulo queda sin modificar.

## Requisitos

FR-AGENTTEST-004, FR-AGENTTEST-005, FR-AGENTTEST-006, FR-AGENTTEST-007.
