---
name: factory-request
description: Structured design session that converts an owner's need into buildable, independently testable issue slices (outcome, context, observable behavior, decision rules, acceptance examples, live proof, dependencies).
disable-model-invocation: true
---

<!-- Own text. The interview in rounds adapts the grilling skill of mattpocock/skills (MIT, see THIRD_PARTY_NOTICES.md of the factory). -->

The factory works alone from the moment an issue gets its label, and it stops to ask whenever the issue leaves a functional decision open. This session is where those decisions get made, with the owner, before the factory starts: the human effort goes into design, the agents do the rest.

## 1. Understand the need

Read what the owner gave you (text, an issue number, a document) and the project: `AGENTS.md`, the glossary and decision records under the documentation root of `.factory/config.sh`, the functional specifications that touch the subject, and the code. Finding facts is your job: look them up instead of asking.

## 2. Interview in rounds

Map the need as a **design tree**: each decision branches into the decisions that depend on it. The **frontier** is every decision whose prerequisites are settled. Ask the whole frontier in one round: number each question, give your recommended answer, and word it so that "yes" accepts the recommendation. Wait for the answers, recompute the frontier, ask the next round.

```
❓ **Q1** - **<title>**: <question, with the options you see>

➡️ <recommended answer>
```

Ask only about what the user observes and decides: behaviour, business rules, acceptance, what is out of scope. Technical design is the factory's job. The interview is done when the frontier is empty and the owner confirms the shared understanding.

## 3. Slice into issues

One issue is one pull request. Cut the need into **vertical slices**: each one a narrow but complete path through every tier, verifiable on its own, small enough for one factory run. Prefactoring comes first, as its own slice. A wide mechanical change (a rename across the codebase) goes as expand, migrate in batches, contract.

Show the slices as a numbered list (title, what it delivers, blocked by) and iterate until the owner approves the granularity and the dependencies.

## 4. Write each issue

Title: `<verb> <object>` in domain terms; when published, a use case's title starts with its request's number (section 5). Body:

```markdown
**Outcome**
<The observable value this slice creates for a named role. Say the benefit, not the implementation.>

**Situation**
<What a reader missed in the design session needs to know: current state, settled assumptions and the smallest useful starting point.>

**Visible behavior**
- <Primary flow: action → observable result.>
- <Rejected or incomplete flow: reason the user sees; state must remain unchanged.>

**Decision rules**
1. <Numbered rule whose result can be checked without implementation knowledge.>

**Acceptance examples**
- <Concrete input or action> → <observable result>

**Feature path**
1. <Journey through the UI, CLI or API: action → what is observed. Use domain terms; omit selectors, ports and file names.>

**Out of scope**
- <Boundary and its destination: defer, sibling change or later release.>

**Depends on**
- #<n> <title>, or "nothing".
```

Use the glossary's terms. When the session settled a decision worth recording, say so and offer `/factory-decision`.

## 5. Publish

Show the final issues and ask before creating them. The issues form a tree, told apart by a `type:` label:

- **the request**, labelled `type:request`: the owner's need in their words and the outcome it seeks; GitHub lists its use cases as its sub-issues. The factory never develops it.
- **its use cases**, labelled `type:use-case`: the slices of section 4, each a GitHub sub-issue of the request, with `Part of #<request>` as the first line of the body.
- technical tasks, labelled `type:technical`, are not written here: the factory opens them as sub-issues of the use case they come from.

Create the labels when missing (`gh label create type:request --color 5319E7`, `type:use-case --color 1D76DB`, `type:technical --color C5DEF5`; an existing label is left as it is). Create the request first, then the use cases with `gh issue create --label type:use-case`, each titled `[#<request>] <title>` (`[#10] Apply a discount code`) so that a list of issues shows where each one comes from, in dependency order, so each "Part of" and "Depends on" cites a real number. Make each use case a sub-issue of the request:

```sh
id=$(gh api repos/{owner}/{repo}/issues/<use case> -q .id)
gh api -X POST repos/{owner}/{repo}/issues/<request>/sub_issues -F sub_issue_id="$id"
```

When that call fails, say so and go on: the `Part of` line keeps the link readable. The factory label (`FACTORY_LABEL` in `.factory/config.sh`, `ai-dev` by default) starts the factory: add it only to use cases and only when the owner asks; otherwise the supervisor's queue picks the use cases up when it is enabled (it never launches a `type:request`). Report the issue links as the tree.
