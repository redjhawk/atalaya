# Agent factory workflow

The factory takes one GitHub issue to one merged pull request, with agents doing the work and deterministic gates deciding whether it advances. It runs the same way on a workstation (`.factory/core/bin/factory run <issue>`) and in GitHub Actions (`.github/workflows/factory.yml`). Paths below use the defaults of `.factory/config.sh`: documentation root `docs`, base branch `main`, label `ai-dev`.

## Stages

| # | Stage | Who | Output | Gate (deterministic) |
|---|---|---|---|---|
| 1 | `spec` | functional specifier | `docs/specifications/<subject>/functional.md` (`FR-<SUBJECT>-NNN`), the index, `feature-path.md`; the only writer of `docs/GLOSSARY.md` and `docs/adr/` | a functional spec changed and defines FR IDs; a feature path exists when verify is enabled |
| ⏸ | questions | — | `questions.md`, posted on the issue | the run stops until the owner answers in a comment |
| ⏸ | declined | — | `declined.md`: the request crosses the project's boundary or an accepted decision | the run stops until the owner answers |
| 2 | `usecases` (optional) | use-case writer | `docs/use-cases/<subject>/UC-*.md` | every new use case cites an FR ID |
| 3 | `testcases` | test designer | `<change>/testcases.md` (`TC-NNN`, Given/When/Then, level) | every FR ID of the change has a TC |
| 4 | `techspec` (optional) | technical specifier | `technical.md` per subject, the API contract | each subject has a technical spec |
| 4b | `split` (monorepos: a change across components) | script | a pull request with the specifications and the contract only, merged; one sub-issue per component (`type:technical`, labelled for the factory), each an ordinary one-component change that starts at `testcases` | with `FACTORY_COMPONENTS`, `techspec` binds the change to the components whose roots its technical specification names. One component: no split, and from then on only that component's settings, permissions, suite and system apply. Several: the `techspec` gate requires a complete contract (`<subject>/contract.*`, no open point), and the sub-issues run in parallel. The last one merged closes this issue |
| 5 | `tests` | test author | tests for every TC | every TC is in a test and the suite **fails** (TDD red); project checks (`project_red_checks`); tests locked in `tests.lock`. Before the agent, the script merges the base branch and resets every implementation path to it |
| 6 | `implement` | developer | code | locked tests unchanged and the whole suite (`project_tests`) **passes**; up to 3 attempts with the gate output; each round first merges the base branch |
| 7 | `verify` (when `project_start` is defined) | verifier | `<change>/verify.json` | the system starts (`project_ready`); every step of the feature path passes and no finding blocks. A failure goes back to `implement` with the findings, twice, then asks the owner |
| 8 | `pr` | script | one PR to the base branch, `Closes #<n>`, with the door (one-way/two-way) and the blast radius | — |
| 9 | `review` | two independent reviewers in parallel (read-only): spec axis and standards axis; from round 2, they review the changes since the previous round (`reviewed_head` in `state.json`), with that round's findings and triage | `review-rN.json` (ids `R<round>-NN`, each with its axis), posted as one inline review | valid JSON from both |
| 10 | `triage` | independent triage agent | `triage-rN.json`. Blocking → back to `implement` with `blocking.md`, or to `tests` with `test-findings.md` when the fix is a test (`fix: tests`: test files are locked for the developer, and the developer is then pointed at its earlier implementation). Non-blocking → an issue (`type:technical`, a sub-issue of the one in development) only when the triage names the consequence of leaving it; otherwise a note in `<change>/followups.md` | one decision per review id; after 3 rounds with blocking findings, 3 more start once without asking, then the owner decides |
| 11 | `merge` | script | squash merge, branch deleted | `project_security_scan` passes; **the pull request's own checks pass**: the factory waits for them (`FACTORY_CHECKS_TIMEOUT`, 30 minutes) and sends a failure back to `implement` with the check's log, `FACTORY_MAX_CHECKS` (2) times, then asks the owner (`FACTORY_CHECKS=0` turns it off); then, only with green checks, no sensitive file changed and no one-way door, else it stops for a human merge |

When the gate of stages 1 to 5 fails, the agent runs once more with the gate's output (`FACTORY_STAGE_ATTEMPTS`), and only then does the run stop. A project adds checks to any gate with `local_<gate>` functions in `.factory/local/gates.sh`; they run after the core gate and can only make it stricter.

Every agent stage is a separate `claude -p` process with its own prompt and only the tools its stage needs, so roles share no context: the reviewers and the triage agent cannot see the developer's reasoning. Agents never commit, push or open PRs; the script does, after the gate passes.

## What each agent reads

- The core prompt of its stage (`.factory/core/prompts/common.md` + `<stage>.md`), then this project's additions (`.factory/local/prompts/common.md` + `<stage>.md`).
- The run context: issue, change folder, stack, test commands, documentation layout, the paths the code stages may edit.
- **Every skill already in the repository** (`FACTORY_SKILL_DIRS`), listed with its description; their rules apply to the agent's work. Where a skill describes a process (asking, committing, opening PRs), the factory runs that part. The factory never edits, renames or removes a project skill, and installs its own skills under the `factory-` prefix.
- `AGENTS.md`, whose factory block sits beside the project's own rules.

## State and resuming

- Branch `ai-dev/issue-<n>`; change folder `docs/changes/<YYYY-MM-DD-HHMM>-issue-<n>-<slug>/` with `state.json` (`stage`, `round`, `pr`, counters), `issue.md` and the stage outputs. The script commits and pushes after every stage, so any run resumes from the recorded stage; the stage is also shown as a `factory:<stage>` label.
- A developer who finds a wrong locked test writes `test-problem.md`; the run returns to `tests`, where the test author checks the report against the specifications. Once per issue without asking; the second time the owner decides.
- A developer, a test author or a specification writer who cannot finish for a reason outside the change writes `blocked.md`. `Category: dependency` covers anything from outside the repository, a package or third-party files to add as published; an `environment` report about a download is treated as one, since agents have no network and a repair could not download it either. `Category: environment` stops the run (the supervisor repairs it). `Category: issue` (code of another issue that is not on the base branch yet, named `#n`) stops it as `waiting-issue` until that issue is closed; the supervisor then resumes the stage on the merged base branch (when the issue is closed already, the stage runs again at once). `Category: dependency` (a package the project does not have, or another version) stops it for the owner, who adds it on the base branch: dependency manifests are never the agents'. `Category: base-branch` makes the factory run the whole suite on the base branch in a separate worktree: if it passes there, the failures come from the change; if it fails there too, the factory opens a `base-bug` issue (labelled for the factory), and waits for it.
- A feature path step the verifier cannot run with its tools (`not-runnable` in `verify.json`, or an implement `blocked.md` with `Category: feature-path`) stops for the owner as `feature-path`, naming the feature path as what has to change; it never goes back to implementation. The spec stage is told what the verifier can run.
- Stops: `factory:needs-input` (questions, an agent that reached its turn limit or budget (`agent-limit`, not retried: the same session would reach it again), a feature path the verifier cannot run, a declined request, the pull request's checks failing again or never finishing, failed gate, test problem again, verify again, too many rounds), `factory:needs-human` (a missing dependency, sensitive files, one-way door, merge conflict, failed merge), `factory:blocked` (environment), `factory:waiting` (a base bug), `factory:waiting-limit` (usage limit), `factory:failed` (any other error). Every stop comment carries `<!-- factory-stop {"reason": …, "stage": …, "round": …} -->` for the supervisor.
- Only trusted authors (`FACTORY_TRUSTED_ACTORS`, by default the repository owner) give instructions. The body of an issue by anyone else is dropped from `issue.md`; their comments, the factory's own comments, review comments, logs and code are data. This includes bots: an issue opened by a workflow (author `github-actions[bot]`) is never launched and gives no instructions. Create such issues with the owner's token, as `factory tickets` does (factory-tickets.yml), or add the bot to `FACTORY_TRUSTED_ACTORS` knowing that whatever writes those issues then instructs the agents.
- Splitting a request: the owner labels it `factory:tickets` (`FACTORY_TICKETS_LABEL`), and factory-tickets.yml runs `factory tickets <request>`. An agent with no GitHub token writes the use cases to `.factory-tickets/tickets.json` (or questions, posted on the request); the script publishes them with `FACTORY_TOKEN`: titled `[#<request>] …`, labelled `type:use-case`, `Part of #<request>`, a `Blocked by` section, sub-issues of the request. A token that is not a trusted author's stops it before the agent runs, and nothing is created. A request with sub-issues already is not split again.
- Small changes: an issue labelled `factory:small` (`FACTORY_SMALL_LABEL`) skips `usecases` and `techspec` (with components, only `usecases`); the factory reads the label at the start of each run.
- Monorepos (`FACTORY_COMPONENTS`, see `config.example.sh`): before `techspec` a change has no component, and the agents see every component's stack. From `techspec` on it is bound to the components whose roots its technical specification names; a component without `project_start` has no `verify` stage (a log line says so). A component's sub-issue of a split change cannot edit the contract (deny rule, and the factory restores it); its test cases must include contract tests (`testcases` gate), and a gap in the contract is a `blocked.md` with `Category: contract`: the run stops as `contract` for the owner and reports the gap on the parent issue.
- To move a change back by hand, edit `stage` in its `state.json`, commit and push, and run the factory again.

## Run log

- In GitHub Actions (`GITHUB_ACTIONS=true`), the `Factory` step's log holds one collapsible group per stage attempt, in the order they ran, named `<stage> · attempt <a> · round <r>` (for example `implement · attempt 2 · round 1`). The group in progress grows live.
- A group holds everything of its attempt: the stage's preparation (merging the base branch, resetting paths), the project's hooks, the agent's output and the gate. A failed gate is the last line of its group; a retried stage has one group per attempt.
- Attempts: for `spec`, `usecases`, `testcases`, `techspec` and `tests`, up to `FACTORY_STAGE_ATTEMPTS`; for `implement`, up to `FACTORY_MAX_ATTEMPTS`, from 1 again each time the stage runs; every other stage is attempt 1 (a reviewer run again stays in the `review` group). Round `N` is the work up to and including the `N`-th review and its triage.
- Outside any group: the start of the run, skipped stages, the line saying why the run stopped, and the end of the run. A skipped stage has no group.
- To find a stage, open the `Factory` step and expand the group named after it. A local run prints the same names as header lines, `=== <stage> · attempt <a> · round <r> ===`, and no group marker.

## The progress comment

- Every `factory run` of an issue keeps one progress comment on it: the first run posts it, and every later change of a stage's state is edited into that comment, in this run and in every later one (resumed, relaunched by the supervisor, started by hand). The factory never posts a second progress comment on an issue, and never touches the issue body. The comment carries the factory marker and its state as a `<!-- factory-progress {…} -->` line, so it never starts a run; deleting it only makes the next update post a new one.
- It lists the stages of the change in workflow order (`split` only with `FACTORY_COMPONENTS`), each in one of six states: pending `⬜ <stage>`; running `🔄 **<stage>** attempt <a> · round <r>`, with the numbers of its log group; passed `✅ <stage>`; failed `❌ <stage> <reason>` (`gate failed` for a gate or the security scan, `blocked` for a blocked report, `usage limit`, `error` for a crash or an agent at its turn limit or budget); stopped waiting for the owner `⏸ <stage>` (every other stop); skipped `~~<stage>~~ <reason>`. At most one stage is running, and none once the run stops or ends.
- The skips come from the rules the run itself uses (`skip_reason` in `lib.sh`): `small change`, `skipped by configuration`, `no split`, `no system to verify`, `no feature path`, `in the split change #<parent>`, `built in the sub-issues`. A skip not known yet (the components before `techspec`, the feature path before `spec` passes) stays pending.
- A stage failed by its gate shows, under its line, a closed `<details>` block with the last 30 lines of the gate's output, the lines the stop comment quotes. The stop comment is still posted, after the progress comment is updated. When a later run resumes the stage, it is running again and loses its reason and block.
- Links: in GitHub Actions each stage that ran links its name to the run that ran it (the run's page, whose `Factory` step holds the stage's group; for several attempts, the latest). A stage keeps the link of its run across later runs. Pending and skipped stages have no link, nor do the stages a local run updates.
- Going back to an earlier stage (triage, a test problem, verify, the pull request's checks, or the owner editing `stage` by hand) starts a new section below the others, headed `Round <r> · back to <stage>` and the cause (`after triage`, `after a test problem`, `after verify`, `after the pull request's checks`). A stop that sends the change back (verify failing again, a test problem reported again, the last review round, the checks failing again) leaves its stage `⏸` in the current section and records the cause; the run that resumes starts the new section with it. The earlier sections keep their states and links; their stages that had not run read `not reached`.
- A `--no-push` run keeps no progress comment. A failure to read, post or edit it is logged on one line, `progress comment: could not update it (…)`, and never stops the run; the next update tries again.

## Security model

- Agents run without `GH_TOKEN`/`GITHUB_TOKEN` and with `CLAUDE_CODE_SUBPROCESS_ENV_SCRUB=1`; tests, builds and the system under verification run with every credential removed. Only the scripts use the token, to push, comment, open and merge.
- Agents are denied reading `/proc`, `/sys`, `.git/config` and the login files of gh, git and Claude Code. The workflows check out with `persist-credentials: false`, so `.git/config` holds no token; git authenticates through `gh auth setup-git`. Threat model and residual risks: `docs/SECURITY.md` in the factory's repository.
- Tool profiles: `spec`/`docs` edit only the documentation root and the API contract (only `spec` may write the glossary and the decision records: deny rules for the others, and the script restores those files after any other stage); `code` edits only `FACTORY_CODE_PATHS`, the specifications and the change folder, and runs only `FACTORY_CODE_COMMANDS`; `review` and `triage` write only the change folder; `verify` writes only the change folder and runs only `FACTORY_VERIFY_COMMANDS`; `merge` edits only the conflicted files.
- No profile can delete a file. An agent lists the files in `<change>/delete.txt`; the script deletes those its profile may edit and that are not sensitive, and keeps the others.
- `tests.lock` is read from the test reference commit (the TDD red commit, or the factory's later merge of the base branch); any test file changed after it fails the green gate, and the implement stage restores test files before each attempt.
- **Never merged by the factory** (`is_sensitive` in `lib.sh`): CI (`.github/`), the factory (`.factory/`), agent instructions and skills (`.claude/`, `.agents/`, every `FACTORY_SKILL_DIRS` folder, `AGENTS.md`, `CLAUDE.md`), dependency manifests, `.gitignore`, plus the project's `FACTORY_SENSITIVE_PATTERN`. **One-way doors** (`FACTORY_ONE_WAY_PATHS`, `FACTORY_ONE_WAY_PATTERN`: migrations, schema statements) also wait for a human.
- The workflows copy `.factory/` from the base branch before switching to the work branch, so a change cannot alter its own pipeline, configuration or extensions.
- Every factory comment starts with `<!-- agent-factory -->`, and the factory workflow ignores comments that contain it, so the factory cannot restart itself.

## Supervisor and repair

`factory-supervisor.yml` runs `supervisor.mjs` whenever a factory or repair run ends and about every 15 minutes. It resumes runs that stopped for a reason that goes away without the owner (a usage limit after its reset; an error or a crash after 15, 30 and 45 minutes; a base bug once its issue is closed; an owner comment that started no run), and starts a **repair** for technical stops that a relaunch does not cure (a failed gate, a blocked environment, spent retries). Everything else waits for the owner. Before relaunching, a probe agent checks that the runner can run agents; when it cannot, one `factory-infra` issue says so.

A repair (`factory-repair.yml`, `repair.sh`, prompt `repair.md`) is an agent that reads the stop, the logs and the agents' refused tool calls, reproduces the cause and fixes it on the base branch. It may change this project's code, tests, documentation and `.factory/local/` (a recurring agent mistake becomes one rule in `.factory/local/prompts/<stage>.md`). It may not change CI, dependencies, `.factory/core/`, `.factory/config.sh`, `AGENTS.md`, `CLAUDE.md` or any skill: those need the owner, and a bug in the core is fixed in the factory's own repository. The fix must pass the whole suite; then it is merged and the issue relaunched. At most 2 repairs per stage and round.

The supervisor also feeds the factory: while fewer than `FACTORY_MAX_ACTIVE` issues (1 by default) are in development, it launches the next open issue that is ready for it, ordered by the owner's `priority:high`/`priority:low` labels and then by a ranking agent (blocking bugs, dependencies, size, age). An issue is ready when:

- a trusted author opened it, and it has never been in the factory (no factory label and no `factory:*` label: that prefix belongs to the factory's stage labels; do not use it for your own labels);
- no label excludes it: `factory-hold`, `factory-infra`, `factory-update` (the update notices of `factory-update.yml`), `type:request` (a request is the parent of its use cases, which are developed instead), `question`, `wontfix`, `duplicate`, `invalid`, the triage labels `ready-for-human`, `needs-info` and `needs-triage`, and the repository variable `FACTORY_QUEUE_SKIP_LABELS` (comma-separated); when the variable `FACTORY_QUEUE_LABEL` is set (for example `ready-for-agent`), the issue must carry it;
- **nothing it waits for is open**: neither the issues GitHub records as blocking it (issue dependencies) nor those its body names in a `Blocked by` or `Depends on` section, or on a line that starts with those words.

**One request at a time.** The request in focus is the lowest-numbered one with an issue in the factory (open, factory label, no `factory-hold`), else the lowest-numbered request among the candidates. Use cases of other requests wait until it has none left in the factory, so they are not launched while one of its use cases waits for the owner either. Its own use cases go in the order of its sub-issue list, after the `priority:` labels and before the ranking agent. Technical tasks count for the request of their use case. Issues of no request (base bugs, loose issues) are never held. Repository variable `FACTORY_QUEUE_BY_REQUEST=off` turns it off.

The supervisor's summary lists every issue it left out and why (`blocked by #12`, `label ready-for-human`). Off switch: repository variable `FACTORY_SUPERVISOR=off`; `FACTORY_SUPERVISOR_LOOP=off` keeps it on events and the schedule without the job that dispatches the next run (that job costs Actions minutes on a private repository); `FACTORY_MAX_ACTIVE=0` stops only the launches; the label `factory-hold` excludes one issue; `factory supervise --dry-run` prints the decisions.

## Account limits

When the AI behind the agents refuses work because an account limit is reached (a subscription's 5-hour or weekly limit, an API rate limit, an exhausted quota or credit balance, an overloaded service), the run **pauses** instead of failing:

1. The failed agent's output matches one of the patterns of `.factory/core/limits.tsv`. An agent counts as failed when `claude` exits with an error *or* returns an error result (`is_error`), as Claude Code does for usage limits.
2. The run stops with reason `usage-limit` and, when the message names it, the reset time (`resets_at`: a time of day, or a date and time, in the time zone the message gives). The issue gets the label `factory:waiting-limit`.
3. The supervisor relaunches it 5 minutes after the reset, at the same stage, and relaunches no other issue meanwhile, since the limit belongs to the account. Without a reset time, it relaunches as soon as its probe agent runs again. Before any relaunch the probe checks that the account answers; a probe that hits a limit waits too.

The patterns that come with the factory, one or more per provider:

| Provider | Patterns (extended regex, case-insensitive) |
|---|---|
| Claude Code (subscription) | `hit your [^.]*limit`; `usage limit reached` |
| Anthropic API | `rate_limit_error`; `overloaded_error`; `credit balance is too low` |
| OpenAI API, Codex CLI | `rate limit reached\|rate_limit_exceeded`; `insufficient_quota\|exceeded your current quota` |
| OpenAI Codex CLI (subscription) | `you've hit your usage limit` |
| Azure OpenAI | `exceeded (the )?(token \|call )?rate limit` |
| Google Gemini, Vertex AI | `resource_exhausted\|quota exceeded` |
| Amazon Bedrock | `throttlingexception\|too many tokens` |
| Mistral AI | `requests rate limit exceeded` |
| DeepSeek | `insufficient balance` |
| GitHub Copilot | `quota exceeded\|rate limited` |
| Any HTTP API | `\b429\b\|too many requests` |

Each line of `limits.tsv` also carries an example message, and the tests check that every example is recognised. To add a message of your own provider or gateway, set `FACTORY_LIMIT_PATTERN` (an extended regex) in `.factory/config.sh` and, for the supervisor, as a repository variable: it is added to the table. Only the output of an agent that failed is matched, so a word that also appears in ordinary work (an agent implementing an HTTP 429 response, for example) does not pause a successful run; at worst, a failed agent whose last message mentions one is relaunched after the probe instead of retried with back-off.

## Settings

Environment: `FACTORY_CHECKS` (1), `FACTORY_CHECKS_TIMEOUT` (30 minutes), `FACTORY_CHECKS_GRACE` (60 seconds for checks to appear; none appearing means the project has no CI on pull requests), `FACTORY_CHECKS_POLL` (30 seconds), `FACTORY_MAX_CHECKS` (2), `FACTORY_MODEL` (one model for every agent; unset: each agent's default, see `docs/CONFIGURATION.md`) and `FACTORY_MODEL_<AGENT>`, `FACTORY_EFFORT` (`medium`, every agent's reasoning effort) and `FACTORY_EFFORT_<AGENT>` (one agent's, overriding it: `SPEC`, `USECASES`, `TESTCASES`, `TECHSPEC`, `TESTS`, `IMPLEMENT`, `VERIFY`, `REVIEW_SPEC`, `REVIEW_STANDARDS`, `TRIAGE`, `MERGE`, `REPAIR`; see `docs/CONFIGURATION.md` of the factory), `FACTORY_MAX_TURNS` (150), `FACTORY_MAX_BUDGET_USD` (unset: no cap; the most one agent session may spend), `FACTORY_MAX_ROUNDS` (3), `FACTORY_MAX_ATTEMPTS` (3), `FACTORY_STAGE_ATTEMPTS` (2), `FACTORY_MAX_VERIFY` (2), `FACTORY_VERIFY_WAIT` (60 checks of `project_ready`, 2 s apart), `FACTORY_SECURITY` (1), `FACTORY_LOG_DIR`; for repairs `FACTORY_REPAIR_ATTEMPTS` (2) and `FACTORY_REPAIR_MAX_TURNS` (200); for the supervisor `FACTORY_WORKFLOW` (`factory.yml`, the workflow whose runs it reads) and `FACTORY_RANK_MODEL` (`claude-sonnet-5-5`, the queue's ranking agent). Project settings and commands: `.factory/config.sh` (reference: `.factory/config.example.sh`).

## Scope rules

- One issue, one PR. A request too large for one PR is split into several issues, ideally before the factory starts (`/factory-request`).
- Functional decisions belong to the owner: the spec stage asks and the run stops. Technical, API, refactoring and review decisions belong to the agents and are recorded in the specifications and the triage files.
- Refactoring, dependency updates and formatting unrelated to the issue are not part of the change; the spec reviewer flags them as `refactor-pr` and triage blocks them.
