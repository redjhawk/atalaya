# UC-AGENTTEST-001: Ejecutar la suite del agente con `sh` y con `busybox sh`

Especificación: `docs/specifications/agent-test-suite/functional.md` (#215, parte de #214).

## Actor

Mantenedor del agente, a mano o en CI, en el runner actual (dash como `sh`, busybox 1.37.0).

## Precondiciones

- El repositorio está descargado; el mantenedor está en su raíz.
- El módulo (`agent/module/`) y `agent/build.sh` no cambian en este cambio.

## Flujo principal

1. El mantenedor ejecuta `shellcheck -x -s sh agent/tests/run.sh`: sin avisos (FR-AGENTTEST-010).
2. Ejecuta `sh agent/tests/run.sh`. Cada test que tiene un falso (`pm`, `am`, `dumpsys`, `pidof`, `getprop`…) ejecuta
   ese falso. La última línea dice `N tests, 0 failures` y el código de salida es 0 (FR-AGENTTEST-001,
   FR-AGENTTEST-002).
3. Ejecuta `busybox sh agent/tests/run.sh`. Un test que da el locator por arrancado ve la respuesta del falso de
   `pidof`, no la del applet de busybox. Pasan los mismos tests, con `0 failures` y código de salida 0, incluidos
   "same APK and running: no pm grant and no start" y "an undeclared permission does not count as missing"
   (FR-AGENTTEST-001, FR-AGENTTEST-002).
4. Comprueba que ningún fichero de `agent/module/` ni `agent/build.sh` ha cambiado (FR-AGENTTEST-008).

## Flujos alternativos

- Busybox con applets autónomos o sin ellos: el módulo ejecuta el falso en ambos casos (FR-AGENTTEST-002).
- Un falso nuevo añadido a la suite como los existentes: se usa también bajo `busybox sh`, sin registrarlo ni dar
  ningún paso más (FR-AGENTTEST-003).
- Un test falla: la suite lo cuenta en `failures` y termina con código distinto de 0; el mantenedor corrige la causa.

## Postcondiciones

- La suite pasa con los dos shells y el mantenedor puede fiarse de ella.

## Requisitos

FR-AGENTTEST-001, FR-AGENTTEST-002, FR-AGENTTEST-003, FR-AGENTTEST-008, FR-AGENTTEST-010.
