# Issue #243 [#122 › #151] [#122] Avisar por SMS con ubicación y llamada a los números configurados del device (locator)

<!-- factory-component {"component":"locator","parent":151,"contract":"docs/specifications/anti-theft-alerts/contract.md","change":"docs/changes/2026-12-26-2339-issue-151-122-avisar-por-sms-con-ubicacion-y-llam"} -->
Part of #151

Build the part of #151 that belongs to the component `locator` (root `apps/locator/`), against the contract fixed in PR #236.

- Contract: `docs/specifications/anti-theft-alerts/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/agent-permissions/functional.md docs/specifications/anti-theft-alerts/functional.md docs/specifications/anti-theft-mode/functional.md docs/specifications/locator-call-screening/functional.md docs/specifications/locator-foreground-service/functional.md
- Technical specification: docs/specifications/agent-permissions/technical.md docs/specifications/anti-theft-alerts/technical.md docs/specifications/anti-theft-mode/technical.md docs/specifications/locator-call-screening/technical.md docs/specifications/locator-foreground-service/technical.md
- Test cases of the whole change: `docs/changes/2026-12-26-2339-issue-151-122-avisar-por-sms-con-ubicacion-y-llam/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #151 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

