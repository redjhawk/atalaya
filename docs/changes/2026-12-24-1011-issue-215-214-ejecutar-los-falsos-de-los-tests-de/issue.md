# Issue #215 [#214] Ejecutar los falsos de los tests del agente también bajo busybox

Part of #214

**Outcome**
Quien mantiene el agente puede fiarse de su suite en el runner actual: pasa con `sh` y con `busybox sh`, y sus checks de alcance detectan de verdad un comando de red o de captura.

**Situation**
`agent/tests/run.sh` pone sus falsos (`pm`, `am`, `pidof`, `getprop`, `dumpsys`…) en `$WORK/bin`, al principio del `PATH`. La busybox 1.37.0 del runner ejecuta sus applets antes que el `PATH`, así que bajo `busybox sh` se ejecuta su `pidof` en lugar del falso y fallan 4 tests (2 ya en `main`: "same APK and running: no pm grant and no start" y "an undeclared permission does not count as missing"). Los checks "the module never talks to the network" y "the module never captures" usan `grep -r --include`, que la `grep` de busybox rechaza: salida vacía, check verde sin comprobar nada. El módulo en sí no cambia.

**Visible behavior**
- `sh agent/tests/run.sh` y `busybox sh agent/tests/run.sh`, desde la raíz en el runner actual → todos los tests pasan.
- Bajo `busybox sh`, un test que espera que el locator esté en marcha → ve la respuesta del falso de `pidof`, no la del sistema.
- Un script del módulo con `curl` o con `screencap` → el check de red o de captura correspondiente falla, con `sh` y con `busybox sh`.
- Un falso nuevo añadido a los tests → se usa también bajo `busybox sh`, sin pasos aparte.

**Decision rules**
1. Todo comando con falso en los tests ejecuta el falso con cualquier shell en que corra la suite (dash, busybox con o sin applets autónomos).
2. Los checks de alcance comprueban el contenido de los scripts y de `.prop` del módulo con cualquier `grep` disponible; un error de la herramienta nunca da el check por bueno.
3. El código del módulo (`agent/module/`) no cambia.

**Acceptance examples**
- Runner actual, `busybox sh agent/tests/run.sh` → 0 fallos (hoy 4 en `main`).
- Se añade `curl https://x` a un script del módulo → "the module never talks to the network" falla con ambos shells.
- Se añade `screencap` → "the module never captures" falla con ambos shells.

**Feature path**
1. Ejecutar `shellcheck -x -s sh agent/tests/run.sh`, `sh agent/tests/run.sh` y `busybox sh agent/tests/run.sh` desde la raíz → todo pasa.
2. Meter temporalmente `curl` en un script del módulo y volver a ejecutar ambos → el check de red falla; quitarlo → vuelve a pasar.

**Out of scope**
- Cambios en el módulo o en `agent/build.sh`.
- Cambiar la busybox del runner o el workflow de CI.
- Relanzar #193 y #134: lo hace el propietario al fusionar.

**Documentation**
- `agent/README.md`, sección de tests: decir que la suite corre con `sh` y con `busybox sh` y que los falsos funcionan también con una busybox de applets autónomos.
- Sin entrada de CHANGELOG: atalaya no tiene `CHANGELOG.md`.

**Depends on**
- nada.


## Comments by trusted authors

