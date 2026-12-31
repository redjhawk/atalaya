# Issue #260 [#142 › #199] [#142] Hacer sonar y parar la alarma desde el panel (locator)

<!-- factory-component {"component":"locator","parent":199,"contract":"docs/specifications/anti-theft-alarm/contract.md","change":"docs/changes/2026-12-31-0827-issue-199-142-hacer-sonar-y-parar-la-alarma-desde"} -->
Part of #199

Build the part of #199 that belongs to the component `locator` (root `apps/locator/`), against the contract fixed in PR #258.

- Contract: `docs/specifications/anti-theft-alarm/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/anti-theft-alarm/functional.md docs/specifications/anti-theft-alerts/functional.md docs/specifications/anti-theft-mode/functional.md
- Technical specification: docs/specifications/anti-theft-alarm/technical.md docs/specifications/anti-theft-alerts/technical.md docs/specifications/anti-theft-mode/technical.md
- Test cases of the whole change: `docs/changes/2026-12-31-0827-issue-199-142-hacer-sonar-y-parar-la-alarma-desde/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #199 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

