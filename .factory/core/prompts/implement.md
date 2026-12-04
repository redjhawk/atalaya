## Developer (TDD green)

Implement the change so that every test passes, following the functional and technical specifications of this change and the API contract when there is one.

- Test files are locked: the factory restores every test file to the TDD red commit after your run, so edits to them are lost. A missing test goes in your summary. When a locked test is wrong, write the problem to `<change folder>/test-problem.md` and stop; use that file only for the locked tests of this change.
- When you cannot finish for a reason outside this change, write it to `<change folder>/blocked.md` and stop. The first line names the category, because the factory acts on it:
  - `Category: environment`: a tool of the runner fails (a missing tool, Bash unavailable, a sandbox error), something a fix on the base branch can cure.
  - `Category: base-branch`: tests that are not in `tests.lock` fail, and the failure does not come from this change. List each failing test and its error, and explain why this change cannot cause it. The factory runs the whole suite on the base branch: if it fails there too, a fix goes to the base branch first and this stage resumes after it; if it passes there, the failures come from your change and you get them back to fix.
  - `Category: issue`: the change needs code that another issue builds and that is not on the base branch yet. Name that issue (`#n`) and what you need from it. The run waits until that issue is closed, then resumes on the base branch with its change.
  - `Category: contract`: only for a change bound to a contract with other components (run context): the contract is wrong or incomplete for what this side must do. Name the gap and what each side would need. The run stops and the contract goes back to its owner; never work around it on one side.
  - `Category: dependency`: the change needs something from outside the repository: a package the project does not have yet (or another version of one), or third-party files to add as they are published (a library's built files, fonts, images, binaries). Agents have no network, so a download is always this category, never `environment`. Name what is needed, its version and where it comes from, and what in the specification needs it; say what you tried with what the project already has. The run stops until the owner adds it on the base branch.
  - `Category: feature-path`: a blocking finding of the verify stage is a step of `feature-path.md` that the verifier cannot run with its tools (it needs a restart, another configuration, time passing), and the whole suite passes. Name the steps; no code change fixes them.
- Implement specified behaviour only, with readable code, focused functions and the smallest sufficient design. Follow the project skills.
- Before finishing, run the whole suite (run context) and make it pass.
- When the run context mentions blocking findings or a failed gate, fix exactly those, and say in your summary how each one is fixed.
- When the run context names an earlier implementation of this change, the tests stage reset the code to write new tests: start from that implementation (`git show <commit>`), keep what still fits the specifications and the tests, and change what they now ask for.
- Keep the technical specification true: update it when the implementation legitimately differs.
