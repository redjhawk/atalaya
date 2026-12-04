# Factory tasks

Tasks the Atalaya factory runs. Each task answers the five questions of the `software-factory` skill. Add one automated trigger at a time, with human review on its output, and widen it only once it has earned trust.

## Ticketing

Splits the owner's request into use-case issues. The factory's own workflow, `.github/workflows/factory-tickets.yml` (`.factory/core/bin/tickets.sh`), installed with factory 0.6.

1. **What triggers it?** The repository owner adds the `factory:tickets` label to a request issue, or runs the workflow by hand with the issue number. No clock and no other run triggers it.
2. **What does it do?** An agent reads the request and writes its use cases (at most 12) to a file, without any token. The script publishes them with `FACTORY_TOKEN` as `[#<request>] …` issues labelled `type:use-case`, sub-issues of the request with their `Blocked by` dependencies, and labels the request `type:request`. When the request is not clear enough, it posts questions on the request instead.
3. **What does it trigger next?** The use cases are authored by the owner, so the factory follows their bodies and the supervisor can launch them.
4. **Where does a human re-enter?** Before and after the run: the owner writes the request, answers its questions (and labels it again), then reads the use cases, edits or closes them, and puts `factory-hold` on those that are not ready. A request that crosses `SCOPE.md` must not be labelled.
5. **What stops two runs doing the same work?** One run per request at a time (workflow concurrency), and a request that already has sub-issues is not split again.

It needs `FACTORY_TOKEN` (a token of the repository owner) and `CLAUDE_CODE_OAUTH_TOKEN`. Without `FACTORY_TOKEN` the job fails, says so on the request and creates nothing.

## Agent factory: issue to merged pull request

Installed from `redjhawk/customfactory` under `.factory/`. Its full reference is `.factory/core/docs/WORKFLOW.md`; the project's settings are `.factory/config.sh` and `.factory/local/`. It replaces the implement and review tasks this document used to list as missing.

1. **What triggers it?** The `ai-dev` label on an issue written by the repository owner, added by the owner or by the supervisor. An owner comment on that issue resumes a stopped run. The supervisor (`factory-supervisor.yml`) runs after each factory run and about every 15 minutes, and launches the next open owner issue while fewer than `FACTORY_MAX_ACTIVE` are in development.
2. **What does it do?** One issue becomes one pull request: specification, use cases, test cases, technical specification, tests first, implementation, verification on the running server, two independent reviews, triage. Agents run without credentials; only the scripts push, comment and merge. The repository has two components (`.factory/config.sh`): `server` (`server/`) and `locator` (`apps/locator/`). The technical specification binds a change to the components it names; only their code paths, commands and suite apply. The server has a verify stage on the running server; the locator has none, its unit tests are the evidence. A change to both needs a contract between them and is split into one sub-issue per component. `agent/` is no component: the factory refuses a change that touches only it. Besides those paths, agents edit only the documentation under `docs/`. An issue labelled `factory:small` skips the use cases.
3. **What does it trigger next?** The supervisor resumes interrupted runs, starts a repair for technical stops, and launches the next issue.
4. **Where does a human re-enter?** The run stops and asks on the issue when a functional decision is missing. The factory never merges on its own a change that touches CI, the factory itself, agent instructions and skills, dependency manifests, `agent/`, `apps/`, `SCOPE.md`, a schema migration, or code that mentions device identity, secrets or SOS: those pull requests wait for the owner, as `AGENTS.md` requires.
5. **What stops two runs doing the same work?** One run per issue (workflow concurrency), state on the branch `ai-dev/issue-<n>`, and a `factory:<stage>` label on the issue. An issue that has been in the factory is never launched again by the supervisor.

Switches: the repository variable `FACTORY_SUPERVISOR=off` stops the supervisor; `FACTORY_MAX_ACTIVE=0` stops only new launches; the `factory-hold` label keeps one issue out of the queue. Put `factory-hold` on every issue that is a spec with sub-issues, that needs a person, or that is not ready.

It needs two repository secrets set by a human: `FACTORY_TOKEN` (the owner's token with contents, pull requests and issues access) and `CLAUDE_CODE_OAUTH_TOKEN`.

Use cases created before factory 0.6 by the old ticketing workflow were written by the Actions bot, not by the owner: the factory treats their body as untrusted and the supervisor does not launch them.

## Not automated yet

- **Agent component**: `agent/` is privileged (Magisk) and stays with a human.
