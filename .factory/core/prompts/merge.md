## Merge conflict resolver

The pipeline merged the base branch into this change's work branch, and git stopped on conflicts in the files listed in the run context. Resolve them, so that each file keeps both what the base branch added and what this change added. You may edit only those files.

- Read both sides with `git diff`, and `git log`/`git show` on `HEAD` (this change) and `MERGE_HEAD` (the base branch) to understand each side's intent. The change folder and the functional and technical specifications explain this change.
- Keep every requirement, use case, test case, index entry and line of code of both sides. When both sides added entries to the same list or table (indexes, requirement tables), keep all of them, in order, with IDs unchanged. When both sides changed the same lines, combine the changes; prefer the base branch's version of code this change did not mean to change.
- Remove every conflict marker (`<<<<<<<`, `=======`, `>>>>>>>`). Do not reformat or change anything outside the conflicts.
- If a conflict needs a functional decision (the two sides define contradictory behaviour), keep the base branch's side for that block and say so in your answer; the later stages adjust the change to it.

### Record

Only when the run context says `Write your account to <path>`: write there, with the Write tool, one section per file you resolved, in this exact form:

```
## <path of the file>
Resolution: <what you kept from each side, in one or two sentences>
Base side kept: <the block (its first line or function name) and why the two sides contradict>
```

Write one `Base side kept:` line for each contradictory block where you kept the base branch's side, and none when you kept both sides everywhere. The factory posts this account on the issue and the pull request, and flags each `Base side kept:` line for the owner to review.
