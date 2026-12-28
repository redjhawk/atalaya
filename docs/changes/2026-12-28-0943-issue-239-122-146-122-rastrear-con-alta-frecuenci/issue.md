# Issue #239 [#122 › #146] [#122] Rastrear con alta frecuencia mientras el modo antirrobo está activo (locator)

<!-- factory-component {"component":"locator","parent":146,"contract":"docs/specifications/locator-anti-theft-tracking/contract.md","change":"docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr"} -->
Part of #146

Build the part of #146 that belongs to the component `locator` (root `apps/locator/`), against the contract fixed in PR #235.

- Contract: `docs/specifications/locator-anti-theft-tracking/contract.md`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: docs/specifications/anti-theft-mode/functional.md docs/specifications/locator-anti-theft-tracking/functional.md docs/specifications/locator-high-accuracy/functional.md docs/specifications/locator-low-battery/functional.md docs/specifications/tracking-status/functional.md
- Technical specification: docs/specifications/anti-theft-mode/technical.md docs/specifications/locator-anti-theft-tracking/technical.md docs/specifications/locator-high-accuracy/technical.md docs/specifications/locator-low-battery/technical.md docs/specifications/tracking-status/technical.md
- Test cases of the whole change: `docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/testcases.md`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #146 by component. The other components' sub-issues do not block this one._

## Comments by trusted authors

