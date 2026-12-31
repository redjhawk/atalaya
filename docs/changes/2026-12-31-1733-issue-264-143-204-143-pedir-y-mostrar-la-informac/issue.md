# Issue #264 [#143 › #204] [#143] Pedir y mostrar la información del device en el panel (locator)

<!-- factory-component {"component":"locator","parent":204,"contract":"docs/specifications/device-info/contract.md","change":"docs/changes/2026-12-31-0844-issue-204-143-pedir-y-mostrar-la-informacion-del"} -->
Part of #204

Build the part of #204 that belongs to the component `locator` (root `apps/locator/`), against the contract fixed in PR #262.

- Contract: `docs/specifications/device-info/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/anti-theft-alerts/functional.md docs/specifications/anti-theft-mode/functional.md docs/specifications/device-info/functional.md
- Technical specification: docs/specifications/anti-theft-alerts/technical.md docs/specifications/anti-theft-mode/technical.md docs/specifications/device-info/technical.md
- Test cases of the whole change: `docs/changes/2026-12-31-0844-issue-204-143-pedir-y-mostrar-la-informacion-del/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #204 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

