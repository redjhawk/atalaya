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

### redjhawk at 2026-12-30T22:00:11Z

Decisión: los comandos pendientes de la lista HTTP se siguen ejecutando **en paralelo**, como hasta ahora (#32). La especificación no cambia y no se añade ninguna regla de orden.

Lo que hay que corregir es el test TC-078: no debe depender de por qué vía llega la confirmación del comando 9 (`REQUEST_LOCATION`). Vale tanto si llega por la conexión abierta como por `POST /commands/.../ack`. El test sigue comprobando que cada comando se ejecuta según su tipo y que cada id se confirma con el resultado correcto y se ejecuta una sola vez.

Continúa desde `tests`.


### redjhawk at 2026-12-31T07:54:21Z

Decisión: al abrirse la conexión, el locator consulta primero el estado antirrobo, espera a que termine la consulta (también si falla) y **después** ejecuta los comandos pendientes. El orden es `acks.flush`, consulta, `acks.pending`.

He corregido yo la especificación técnica en esta rama (TS-ATTRACK-005 y el apartado de `CommandChannel`). Es un cambio del dueño: no hay que revertirlo, y sustituye a lo que pedían R1-01 y R2-01 sobre ese orden. Los comandos pendientes se siguen ejecutando en paralelo con `execute`, sin `carryOutAndAck`.

Los tests TC-075, TC-076, TC-078 y TC-079 ya esperan este orden. Lo que falta es que el código lo siga.


