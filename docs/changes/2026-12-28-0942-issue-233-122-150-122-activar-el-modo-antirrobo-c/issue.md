# Issue #233 [#122 › #150] [#122] Activar el modo antirrobo con un botón en la pantalla del locator (locator)

<!-- factory-component {"component":"locator","parent":150,"contract":"docs/specifications/locator-anti-theft-button/contract.md","change":"docs/changes/2026-12-26-2331-issue-150-122-desactivar-el-modo-antirrobo-con-un"} -->
Part of #150

Build the part of #150 that belongs to the component `locator` (root `apps/locator/`), against the contract fixed in PR #231.

- Contract: `docs/specifications/locator-anti-theft-button/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/anti-theft-mode/functional.md docs/specifications/locator-anti-theft-button/functional.md docs/specifications/locator-status-screen/functional.md
- Technical specification: docs/specifications/anti-theft-mode/technical.md docs/specifications/locator-anti-theft-button/technical.md docs/specifications/locator-status-screen/technical.md
- Test cases of the whole change: `docs/changes/2026-12-26-2331-issue-150-122-desactivar-el-modo-antirrobo-con-un/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #150 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

### redjhawk at 2026-12-29T10:34:04Z

Branch had a conflict. Can you fix it?

