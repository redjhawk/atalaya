# Issue #193 [#118 › #129] [#118] Reforzar el kiosko de reloj desde el agente (agent)

<!-- factory-component {"component":"agent","parent":129,"contract":"docs/specifications/agent-kiosk-hardening/contract.md","change":"docs/changes/2026-12-23-0804-issue-129-118-reforzar-el-kiosko-de-reloj-desde-e"} -->
Part of #129

Build the part of #129 that belongs to the component `agent` (root `agent/`), against the contract fixed in PR #191.

- Contract: `docs/specifications/agent-kiosk-hardening/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/agent-kiosk-hardening/functional.md
- Technical specification: docs/specifications/agent-kiosk-hardening/technical.md
- Test cases of the whole change: `docs/changes/2026-12-23-0804-issue-129-118-reforzar-el-kiosko-de-reloj-desde-e/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #129 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

### redjhawk at 2026-12-25T18:38:43Z

Los tests del agente ya funcionan con la busybox del runner en `main` (#216, que cierra #215). Reanuda la issue: fusiona `main` en la rama y sigue desde donde se paró.

### redjhawk at 2026-12-25T21:33:29Z

He fusionado `main` en `ai-dev/issue-193` a mano, conservando los dos lados del conflicto en `agent/tests/run.sh`, y he vuelto a calcular `tests.lock` (commit `chore(factory): merge main into #193 (tests relocked)`). La suite pasa con `sh` y con `busybox sh`. Sigue con la implementación.

