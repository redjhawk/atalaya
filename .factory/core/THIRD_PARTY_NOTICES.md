# Third-party notices

## mattpocock/skills

Source: https://github.com/mattpocock/skills, commit `6f7f783` (v1.3.2). License: MIT.

Copied verbatim (with a provenance comment):
- `skills/factory-writing-for-agents/SKILL.md` (from `skills/productivity/writing-for-agents/SKILL.md`; name and description changed)
- `skills/factory-writing-for-agents/SKILL-MECHANICS.md`
- `skills/factory-testing-rules/tests.md` and `mocking.md` (from `skills/engineering/tdd/`)

Adapted (rewritten in this project's words, same ideas):
- `skills/factory-testing-rules/SKILL.md`: summary of `tdd/tests.md` and `tdd/mocking.md`
- `core/prompts/tests.md`: the good-test rules
- `core/prompts/review-standards.md`: the code-smell baseline of `engineering/code-review` (after Fowler, *Refactoring*, ch. 3)
- the two-axis review (`core/prompts/review-spec.md`, `review-standards.md`): the idea of `engineering/code-review`
- `skills/factory-request/SKILL.md`: the interview in rounds of `productivity/grilling` and the vertical slicing of `engineering/to-tickets`
- `skills/factory-decision/SKILL.md`: the one-paragraph ADR format of `engineering/domain-modeling/ADR-FORMAT.md`
- `core/bin/factory.sh` (`pr_body`): the "one-way door" and "blast radius" of `engineering/pr`

```
MIT License

Copyright (c) 2026 Matt Pocock

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Matt Pocock skills audit metadata

The exact source snapshot and license text are retained for pinned reuse:

- Repository: https://github.com/mattpocock/skills
- Audited version: commit `6f7f783` (v1.3.2)
- License at that commit: MIT (copyright `2026 Matt Pocock`)
- Current license notice in this repository: above

The MIT notice covers the files identified below as copied or adapted. It does not grant rights over unrelated files in other repositories or later versions of the source.

## Loulen/prompt-driven-software-factory (PDSF)

Repository: https://github.com/Loulen/prompt-driven-software-factory

Audited commit: `9c1938568332cdcf2213f8834864528d6351b0b4` (repository-described commit `9c19385`).
No LICENSE or equivalent license metadata was found for that snapshot, and no PDSF text or code is identified as MIT-licensed here.

PDSF was consulted as a source of workflow ideas. Selected concepts were reimplemented in CustomFactory's own architecture, names and wording. The following acknowledgements identify concepts, not licensed text:

- an agent-driven feature path on the running system, represented by `verify`;
- the named-concrete-mistake test for decision records;
- one authority for glossary and decision-record writes;
- a repository health check, represented by `factory doctor`.

No PDSF page, prompt, code block, example or explanatory prose is copied here. The reproducible source comparison is documented in [PDSF_SIMILARITY_AUDIT.md](docs/PDSF_SIMILARITY_AUDIT.md). An integral comparison of every PDSF and CustomFactory file remains recommended before commercial distribution.


## pricetracker

The factory scripts (`core/bin/factory.sh`, `lib.sh`, `gates.sh`, `repair.sh`, `supervisor.mjs`), the stage
prompts and the workflows generalise the agent factory of the redjhawk/pricetracker repository, by the same
owner, released here under this project's MIT license.
