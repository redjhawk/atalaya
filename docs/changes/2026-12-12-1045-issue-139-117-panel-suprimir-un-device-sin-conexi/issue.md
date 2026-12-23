# Issue #139 [#117] Panel: suprimir un device sin conexión desde hace más de 7 días, con todos sus datos (locator)

<!-- factory-component {"component":"locator","parent":117,"contract":"docs/specifications/device-deletion/contract.md","change":"docs/changes/2026-12-12-1034-issue-117-panel-suprimir-un-device-sin-conexion-de"} -->
Part of #117

Build the part of #117 that belongs to the component `locator` (root `apps/locator/`), against the contract fixed in PR #137.

- Contract: `docs/specifications/device-deletion/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/device-deletion/functional.md docs/specifications/device-enrolment/functional.md docs/specifications/device-list/functional.md
- Technical specification: docs/specifications/device-deletion/technical.md docs/specifications/device-enrolment/technical.md docs/specifications/device-list/technical.md
- Test cases of the whole change: `docs/changes/2026-12-12-1034-issue-117-panel-suprimir-un-device-sin-conexion-de/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #117 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

### redjhawk at 2026-12-22T12:05:33Z

Arreglado a mano en `ai-dev/issue-139` (commit 08a09da, `chore(factory): merge main into #139 (tests relocked)`): he mergeado `main` y he recalculado `tests.lock` con los ficheros de test actuales, idénticos a los del commit rojo `cbc842d`. Ahora el lock tiene el hash correcto de `DeletedDeviceTest.kt`.

Decisión: se mantienen los tests como tests de regresión y de contrato (TC-201..TC-206) y se acepta `no-tests.md`, porque el contrato dice que el locator no necesita cambios. Sigue con la implementación y el merge.

