# Suite de tests del agente con `sh` y con `busybox sh`

Origen: issue #215 (parte de #214). Afecta solo a `agent/tests/run.sh` y a la sección de tests de `agent/README.md`.

## Propósito

Quien mantiene el agente puede fiarse de su suite en el runner actual. Pasa con `sh` (dash) y con `busybox sh`. Sus
checks de alcance detectan de verdad un comando de red o de captura en el módulo.

## Actores

- **Mantenedor del agente**: ejecuta la suite desde la raíz del repositorio, a mano o en CI.
- **Runner actual**: tiene dash como `sh` y la busybox 1.37.0. Esa busybox ejecuta sus applets antes que lo que haya
  en el `PATH` y su `grep` no acepta `--include`.

## Alcance

- Qué ejecutan los comandos falsos de la suite (`pm`, `am`, `dumpsys`, `pidof`, `getprop`…) con cada shell.
- Los checks de alcance "the module never talks to the network" y "the module never captures (camera, microphone,
  screen, messages)".
- La sección de tests de `agent/README.md`.

## Exclusiones

- El código del módulo (`agent/module/`) y `agent/build.sh` no cambian.
- No cambian la busybox del runner ni el workflow de CI.
- Volver a lanzar #193 y #134: lo hace el propietario al fusionar.
- No hay entrada de CHANGELOG: atalaya no tiene `CHANGELOG.md`.

## Comportamiento visible

### Flujo de éxito

1. El mantenedor ejecuta `sh agent/tests/run.sh` desde la raíz: todos los tests pasan y la última línea dice
   `N tests, 0 failures`.
2. Ejecuta `busybox sh agent/tests/run.sh`: pasan los mismos tests, también con `0 failures`.

### Flujo de fallo

- Si un script del módulo contiene un comando de red (por ejemplo `curl https://x`), el check de red falla con los dos
  shells. Si contiene un comando de captura (por ejemplo `screencap`), falla el check de captura con los dos shells.
- Si la herramienta de búsqueda falla (opción no admitida, error de lectura…), el check falla y no se da por bueno.

## Requisitos

- **FR-AGENTTEST-001**: `sh agent/tests/run.sh` y `busybox sh agent/tests/run.sh`, ejecutados desde la raíz en el
  runner actual sin cambiar el módulo, terminan con 0 fallos y código de salida 0. Esto incluye "same APK and running:
  no pm grant and no start" y "an undeclared permission does not count as missing", que hoy fallan bajo
  `busybox sh`.
- **FR-AGENTTEST-002**: Cuando un test tiene un falso para un comando, el módulo ejecuta ese falso y no el comando del
  sistema ni un applet de busybox. Vale con cualquier shell que ejecute la suite: dash, busybox sh, y busybox con o sin
  applets autónomos. Ejemplo: bajo `busybox sh`, un test que da el locator por arrancado ve la respuesta del falso de
  `pidof`.
- **FR-AGENTTEST-003**: Un falso nuevo añadido a la suite de la misma forma que los existentes ya se usa bajo
  `busybox sh`. No hay que registrarlo ni dar ningún paso más para ese shell.
- **FR-AGENTTEST-004**: El check "the module never talks to the network" falla, con `sh` y con `busybox sh`, cuando un
  script del módulo (`*.sh`) o su `.prop` contiene un comando de red (`curl`, `wget`, `nc`, `ncat`, `socat`, `telnet`)
  o una URL `http://` o `https://`. Ejemplo: `curl https://x` añadido a un script del módulo.
- **FR-AGENTTEST-005**: El check "the module never captures (camera, microphone, screen, messages)" falla, con `sh` y
  con `busybox sh`, cuando un script del módulo (`*.sh`) contiene uno de los términos de captura que comprueba hoy:
  `screencap`, `screenrecord`, `camera`, `audio`, `record`, `sms`, `mmssms` o `content query`, sin distinguir
  mayúsculas. Ejemplo: `screencap` añadido a un script del módulo.
- **FR-AGENTTEST-006**: Si la herramienta de búsqueda de los checks de FR-AGENTTEST-004 y FR-AGENTTEST-005 termina con
  error (opción no admitida, fichero ilegible…), el check falla. Una salida vacía causada por un error nunca da el check
  por bueno.
- **FR-AGENTTEST-007**: Con el módulo sin ninguno de esos comandos ni términos, como está hoy, los dos checks pasan con
  los dos shells.
- **FR-AGENTTEST-008**: El cambio no modifica ningún fichero de `agent/module/` ni `agent/build.sh`.
- **FR-AGENTTEST-009**: La sección de tests de `agent/README.md` dice que la suite corre con `sh` y con `busybox sh`,
  y que los falsos funcionan también con una busybox de applets autónomos.
- **FR-AGENTTEST-010**: `shellcheck -x -s sh agent/tests/run.sh` pasa sin avisos.
- **FR-AGENTTEST-011** (issue #217): La especificación técnica de esta suite
  (`docs/specifications/agent-test-suite/technical.md`) nombra el fichero de ayudas de los tests por su ruta actual,
  `agent/tests/support.sh`, y no menciona `agent/tests/support.inc`, que no existe. Solo cambia esa ruta: ni el
  código ni los tests del agente cambian.

## Criterios de aceptación

- En el runner actual, `busybox sh agent/tests/run.sh` da 0 fallos (hoy, 4 en `main`), y `sh agent/tests/run.sh`
  también da 0.
- Con `curl https://x` metido temporalmente en un script del módulo, "the module never talks to the network" falla
  con los dos shells. Al quitarlo, vuelve a pasar.
- Con `screencap` metido temporalmente en un script del módulo, "the module never captures" falla con los dos shells.
  Al quitarlo, vuelve a pasar.
