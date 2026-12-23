---
name: factory-request
description: Structured design session, one question at a time, that converts an owner's need into a prioritised request and buildable, independently testable use case slices (outcome, context, observable behavior, decision rules, acceptance examples, live proof, documentation, dependencies).
disable-model-invocation: true
---

<!-- Own text. The interview adapts the grilling skill of mattpocock/skills (MIT, see THIRD_PARTY_NOTICES.md of the factory). -->

The factory works alone once a use case is launched, and it stops to ask whenever the issue leaves a functional decision open. This session is where those decisions get made, with the owner, before the factory starts: the human effort goes into design, the agents do the rest.

## 1. Understand the need

Read what the owner gave you (text, an issue number, a document) and the project: `AGENTS.md`, the glossary and decision records under the documentation root of `.factory/config.sh`, the functional specifications that touch the subject, and the code. Finding facts is your job: look them up instead of asking.

## 2. Interview, one question at a time

Map the need as a **design tree**: each decision branches into the decisions that depend on it. Pick the next undecided question whose prerequisites are settled and ask only that one: one question per message, with the options you see and your recommended answer, worded so that "yes" accepts the recommendation. Then wait for the answer before asking the next question.

```
❓ **<title>**: <question, with the options you see>

➡️ <recommended answer>
```

Ask only about what the user observes and decides: behaviour, business rules, acceptance, what is out of scope. Technical design is the factory's job. The interview is done when no decision is open and the owner confirms the shared understanding.

Every message that asks the owner something, until the issues are published, is one ❓ question with its ➡️ recommendation in the format above, the closing confirmation included: after the summary of the decisions, ask `❓ **Shared understanding**: …` and recommend confirming it. A message that asks nothing (a summary, a report) carries no ➡️: a ➡️ never comes without its ❓.

The priority of the request is one of the questions, asked like any other: its options are `must`, `should`, `could` and `wont` (MoSCoW), and you recommend one level with the reason why. The supervisor launches only the use cases of a request that has a priority, `must` first.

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

**Documentation**
- <User documentation the change updates and what each must say, or "none" with the reason.>
- <CHANGELOG.md entry the change adds.>

**Depends on**
- #<n> <title>, or "nothing".
```

No use case is written without its Documentation section. Use the glossary's terms. When the session settled a decision worth recording, say so and offer `/factory-decision`.

## 5. Publish

Show the final issues, with the request's priority, and ask before creating them. The issues form a tree, told apart by a `type:` label:

- **the request**, labelled `type:request` and `priority:<level>`, the one level the owner chose: the owner's need in their words and the outcome it seeks; GitHub lists its use cases as its sub-issues. The factory never develops it.
- **its use cases**, labelled `type:use-case` only: the slices of section 4, each a GitHub sub-issue of the request, with `Part of #<request>` as the first line of the body. Use cases carry no priority label: they take the priority of their request.
- technical tasks, labelled `type:technical`, are not written here: the factory opens them as sub-issues of the use case they come from.

Create the labels when missing (`gh label create type:request --color 5319E7`, `type:use-case --color 1D76DB`, `type:technical --color C5DEF5`, and the chosen priority:

```sh
gh label create priority:<level> --color BFD4F2 --description "The priority of a request (MoSCoW)"
```

An existing label, priority labels included, is left as it is). Create the request first with `gh issue create --label type:request --label priority:<level>`. When the priority label cannot be added, say in your report that `priority:<level>` must be added by hand (`gh issue edit <request> --add-label priority:<level>`) and go on creating the use cases. Then create the use cases with `gh issue create --label type:use-case`, each titled `[#<request>] <title>` (`[#10] Apply a discount code`) so that a list of issues shows where each one comes from, in dependency order, so each "Part of" and "Depends on" cites a real number. Make each use case a sub-issue of the request:

```sh
id=$(gh api repos/{owner}/{repo}/issues/<use case> -q .id)
gh api -X POST repos/{owner}/{repo}/issues/<request>/sub_issues -F sub_issue_id="$id"
```

When that call fails, say so and go on: the `Part of` line keeps the link readable. No label starts the factory. The supervisor's queue launches the use cases when it is enabled (it never launches a `type:request`); to start one by hand, dispatch the factory workflow with its number or run `factory run <n>`. Report the issue links as the tree.
