# Issue #268 [#141 › #156] [#141] Mostrar las capturas registradas en el panel (locator)

<!-- factory-component {"component":"locator","parent":156,"contract":"docs/specifications/burst-panel/contract.md","change":"docs/changes/2026-12-31-0900-issue-156-141-mostrar-las-capturas-registradas-en"} -->
Part of #156

Build the part of #156 that belongs to the component `locator` (root `apps/locator/`), against the contract fixed in PR #266.

- Contract: `docs/specifications/burst-panel/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/anti-theft-alerts/functional.md docs/specifications/burst-intake/functional.md docs/specifications/burst-panel/functional.md
- Technical specification: docs/specifications/anti-theft-alerts/technical.md docs/specifications/burst-intake/technical.md docs/specifications/burst-panel/technical.md
- Test cases of the whole change: `docs/changes/2026-12-31-0900-issue-156-141-mostrar-las-capturas-registradas-en/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #156 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

