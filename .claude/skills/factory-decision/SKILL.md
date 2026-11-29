---
name: factory-decision
description: Record a design decision (ADR) or a domain term (glossary) for the agent factory, only when it prevents a concrete mistake.
disable-model-invocation: true
---

<!-- Own text. The one-paragraph ADR format follows the domain-modeling skill of mattpocock/skills (MIT, see THIRD_PARTY_NOTICES.md of the factory). -->

Decision records and the glossary are read by every stage of the factory, on every issue. Each line costs attention on every run, so a record earns its place only by preventing a mistake.

The documentation root is `FACTORY_DOCS` in `.factory/config.sh` (`docs` by default). Records live in `<docs>/adr/NNNN-<slug>.md`; terms in `<docs>/GLOSSARY.md`. Two writers only: this session, with the owner, and the factory's specification stage. Other stages read them.

## Decision record

1. Describe the design consequence: state what a future contributor would wrongly change or assume if the context were missing. A record earns its place only when that consequence is concrete, survives review tools and tests, and would cost meaningful work to undo. When no such consequence exists, stop; put a one-place rule in the nearest source comment instead.
2. Take the next free number in `<docs>/adr/` (create the folder on the first record).
3. Write one dense paragraph. Open with `Design consequence:` and name the incorrect future change or assumption. Continue with `Decision:`, `Reason:` and, when a measurement removed an alternative, `Evidence:`. Mark an older record as `Status: superseded by NNNN` instead of deleting it.

```md
# <Short title of the decision>

**Design consequence:** A future contributor may <incorrect change or assumption>.
**Decision:** We <choice>.<Optional reason and evidence>.
```

## Glossary term

Add a term when two names for one concept would lead agents to build two things. One line: `**<Term>**: <meaning>. Avoid: <synonyms>.` Keep the file sorted.

Show the text to the owner and write it once they approve.
