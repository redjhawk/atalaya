# Updating the agent factory

This guide is for a repository that already uses the factory. It is installed with the factory as `.factory/core/docs/UPDATING.md`; the factory's repository keeps the same file in `core/docs/`.

## In short

1. A pull request titled **"Update the agent factory to vX.Y.Z"** appears (the `factory-update` workflow checks every day; with `FACTORY_UPDATES=auto` it also merges it), or you run `.factory/core/bin/factory update` yourself.
2. Read its upgrade notes, merge by hand any file it lists under "To merge by hand", let the checks run.
3. Merge it. Changes in flight resume with the new version on their next run.

The factory never merges its own update: it changes `.factory/` and possibly `.github/workflows/`, which a human reviews.

## Know when there is an update

```sh
.factory/core/bin/factory update --check
# installed 0.2.0, latest release v0.3.0 (https://github.com/redjhawk/customfactory)
# available v0.3.0
```

`factory doctor` shows the installed version and where it came from. The manifest (`.factory/manifest.tsv`) records both: `# version`, and `# repo` (or, for 0.1.0, the URL in `# source`).

## Update through a pull request (recommended)

The `factory-update` workflow (installed with the other workflows) runs every day at 06:17 UTC and on demand (Actions → factory-update → Run workflow, optionally with a tag). When the latest release is newer than the installed version it:

1. checks out the base branch with its whole history (the installed versions in it are the bases of the three-way merges);
2. runs `factory update`, which downloads the release, checks it against the release's `SHA256SUMS`, and runs **that release's** installer;
3. opens, or refreshes, an issue **"Agent factory vX.Y.Z is available"** (label `factory-update`) that tells you an update is coming and says whether a decision is yours: files to merge by hand, upgrade notes to act on, failing checks. Answer or act there; the update's pull request closes it when it merges. The supervisor never launches these issues into the factory;
4. commits the result on `factory/update-vX.Y.Z` and opens, or refreshes, a pull request with the `factory-update` label. Its description holds the versions, the upgrade notes and optional notes of every version in between, what the installer did, and the files left to merge by hand.

When it opens or refreshes a newer release's pull request, the workflow closes the older update pull requests that hold only its own update commit, with their notices, each after a comment "Superseded by the update to vX.Y.Z: #<pull request>, #<notice>". It keeps open an older update pull request that holds your commits (your work on files to merge by hand or on upgrade notes), with its notice, and the new notice names it: "#<n> holds your changes: carry them over to this branch or close it". It never deletes a branch.

Only the repository owner can run the workflow by hand; a manual run by anyone else is skipped. Its `ref` input, like `factory update --ref`, is a release tag `vX.Y.Z` (for example `v0.8.2`) or empty for the latest release. Any other value (a pre-release suffix, a missing `v`, spaces, quotes) fails at the check with a message naming it, and nothing is downloaded or created.

It needs `FACTORY_TOKEN` with **Workflows: read and write** when the update changes a workflow (GitHub refuses a push that touches `.github/workflows/` otherwise), on top of the permissions in `docs/GITHUB.md`. The repository variable `FACTORY_UPDATES` decides what happens to the pull request:

| Value | Effect |
|---|---|
| `pr` (default) | the pull request waits for you: review it and merge it |
| `auto` | the workflow merges it once its checks pass. It leaves it open for you, with a comment saying why, when files are left to merge by hand (`*.factory-new`), when a version in between has upgrade notes, or when the checks fail |
| `off` | the workflow does nothing |

With `auto`, only upgrade notes hold an update, not optional notes: upgrade notes are what you must do, optional notes what you may do or should know. Optional notes appear in the update pull request and its notice under their own heading, *Optional notes*, below the *Upgrade notes* of the same version.

`auto` lets a release change `.factory/` and the factory's workflows, which decide what the agents may do, without a human reading the change first. Turn it on only for a factory repository you trust, ideally one whose releases are pinned to a source you control.

## Update by hand

From a clean working tree:

```sh
git switch -c chore/update-factory
.factory/core/bin/factory update                 # the latest release; --ref v0.3.0 for a given one
git status                                       # what changed, and any *.factory-new left to merge
.factory/core/bin/factory doctor
git add -A && git commit -m "chore(factory): update the agent factory to v0.3.0"
```

Then open a pull request as for any change. `--dry-run` prints the installer's plan and writes nothing; `--summary <file>` writes the pull request description the workflow uses.

## The first update from 0.1.0

Version 0.1.0 has no `factory update` and no update workflow. Run the installer of the new release once, from the repository's root and a clean branch:

```sh
curl -fsSL https://raw.githubusercontent.com/redjhawk/customfactory/v0.2.0/install.sh |
  bash -s -- --ref v0.2.0 --repo https://github.com/redjhawk/customfactory
```

It checks the release's checksum, keeps your workflows up to date (they were installed before) and adds `factory-update.yml`. From then on, updates come as pull requests.

The installer does not print the upgrade notes (`factory update` does, from then on): read those of 0.2.0 in the factory's `CHANGELOG.md`. In short, before merging the update:

- give `FACTORY_TOKEN` **Actions: read and write**, **Commit statuses: read** and **Workflows: read and write** (`docs/GITHUB.md` of the factory says what needs each);
- on a private repository, set the variable `FACTORY_SUPERVISOR_LOOP=off`;
- run `factory doctor`, and merge by hand any `*.factory-new` it lists.

## From 0.2 to 0.3

The update pull request is enough: no token permission or `state.json` change, and changes in flight resume as they are. Before merging it:

- **Effort.** The agents now run at `medium` effort by default (0.2 ran them all at `high`). To keep `high`, set the repository variable `FACTORY_EFFORT=high`; to tune one agent, `FACTORY_EFFORT_IMPLEMENT=high` and the like (`docs/CONFIGURATION.md` of the factory lists them). If you edited `factory.yml` or `factory-repair.yml`, merge their new `env:` lines by hand, or the repository variables do not reach the agents.

- **A label of your own named `type:request`?** The queue now leaves those issues out: rename the label first.
- **Edited `factory-request` skill?** Its "Publish" section changed: merge the `*.factory-new` by hand.

What changes after the merge: `/factory-request` creates a `type:request` issue and its use cases as `type:use-case` sub-issues; the factory opens its review follow-ups as `type:technical` sub-issues of the use case in development, and labels `base-bug` issues `type:technical`. It creates the three labels when they are missing and leaves existing ones as they are.

Issues opened before 0.3.0 keep working without labels: an unlabelled issue is launched as before. To label them anyway (optional, once, from the repository):

```sh
for l in type:request:5319E7 type:use-case:1D76DB type:technical:C5DEF5; do
  gh label create "${l%:*}" --color "${l##*:}" 2>/dev/null || true
done
# review follow-ups and base bugs opened by 0.2 are technical tasks
{ gh issue list --state open --search '"From review finding" in:body' --json number -q '.[].number'
  gh issue list --state open --label base-bug --json number -q '.[].number'; } |
  sort -u | xargs -r -I{} gh issue edit {} --add-label type:technical
```

Older use cases are best labelled by hand (`gh issue edit <n> --add-label type:use-case`), since 0.2 did not record which issues came from one request. To group them under a request afterwards, create the request and link each use case: `gh api -X POST repos/{owner}/{repo}/issues/<request>/sub_issues -F sub_issue_id=$(gh api repos/{owner}/{repo}/issues/<use case> -q .id)`.

## From 0.3 to 0.4

The update pull request is enough. After it is merged, new issues get titles that say where they come from: `[#<request>] …` for a use case, `[#<request> › #<use case>] …` for a technical task. To give the existing issues the same titles, run once, from the repository with `gh` authenticated:

```sh
.factory/core/bin/factory migrate titles            # the plan: each title, before and after; changes nothing
.factory/core/bin/factory migrate titles --apply    # retitle them
.factory/core/bin/factory migrate titles --all --apply   # closed issues too
```

It retitles every issue that has a parent (a GitHub sub-issue), with the prefix of that parent. A review follow-up opened by 0.2, which is not a sub-issue, is found through the change folder its body names (`…-issue-<n>-…`); `--apply` also makes it a sub-issue of that issue. Requests, base bugs and other issues without a parent keep their titles, and so do titles that already start with `[#`, so running it again changes nothing. Issues opened by 0.2's `/factory-request` have no parent: group them under a request first (see "From 0.2 to 0.3"), then run it.

Also new: a test author who cannot write the tests for a reason outside the change reports it (`blocked.md`), as the developer could, and `Category: issue` makes a run wait for another issue's change (`waiting-issue`, resumed when that issue is closed). Nothing to do for it.

## From 0.5 to 0.6

The update pull request is enough for a repository that keeps using the factory as before: no new token permission, no `state.json` change, and changes in flight resume as they are. A flat `config.sh` works unchanged. Two features are new, each with something to do only if you adopt it.

### Splitting a request into use cases from GitHub (`factory-tickets.yml`)

The update installs `.github/workflows/factory-tickets.yml` when the factory's workflows are installed already (as they are with `--with-github`). To use it:

1. **Check `FACTORY_TOKEN`.** The workflow publishes the use cases with it, so that they are authored by the owner and the factory follows their bodies. It needs nothing beyond what `docs/GITHUB.md` already asks (*Issues: read and write*), but it must be the token of a trusted author (`FACTORY_TRUSTED_ACTORS`, by default the repository owner). Without it, or with someone else's token, the job fails, comments on the request naming the secret, and creates nothing.
2. **Create the trigger label once** (nothing else creates it):
   ```sh
   gh label create factory:tickets --color 5319E7 --description "Split this request into use cases (agent factory)"
   ```
   Another name: set the repository variable `FACTORY_TICKETS_LABEL` and create that label instead.
3. **Use it.** On a request issue you opened, add the label. The agent writes the use cases (or questions, posted on the request: answer them and label the request again); the script creates them as `[#<request>] …` issues labelled `type:use-case`, sub-issues of the request, with their `Blocked by` dependencies, and labels the request `type:request`. A request that has sub-issues already is not split again. Locally: `.factory/core/bin/factory tickets <request>`.

Optional settings, in `.factory/config.sh`: `FACTORY_TICKETS_MAX` (default 12 use cases), `FACTORY_TICKETS_MAX_TURNS` (default 60); and the repository variable `FACTORY_EFFORT_TICKETS`.

**If your repository has its own workflow that creates use-case issues** with the workflow's `GITHUB_TOKEN`: those issues are authored by `github-actions[bot]`, so the factory never launches them and drops their bodies. Either replace that workflow with `factory-tickets.yml` (delete it, and create the label above), or keep it and give its issue-creating steps `GH_TOKEN: ${{ secrets.FACTORY_TOKEN }}`.

**Use cases created that way before the update** stay untrusted: the factory never launches an issue whose author is not trusted, and the update does not change them. Recreate them with the owner's token, either way:

- **split the request again**: close the old use cases, remove them from the request's sub-issues (the issue's sidebar, or `gh api -X DELETE repos/{owner}/{repo}/issues/<request>/sub_issue -F sub_issue_id=$(gh api repos/{owner}/{repo}/issues/<use case> -q .id)`), since a request with sub-issues is not split again, and label the request `factory:tickets`;
- **or copy each one** as the owner, keeping its body: `gh issue view <n> --json title,body -q .body > body.md`, then `gh issue create --title "<title>" --label type:use-case --body-file body.md`, link it as a sub-issue of the request (see "From 0.2 to 0.3"), and close the old one.

To list them:

```sh
gh issue list --state open --label type:use-case --limit 500 --json number,title,author \
  -q '.[] | select(.author.is_bot) | "#\(.number) \(.title)"'
```

### Monorepos (`FACTORY_COMPONENTS`)

Step by step, for a new monorepo as well: `docs/MONOREPOS.md` of the factory. Nothing to do unless the repository holds several independently built parts (for example a Rust server, a Kotlin app and scripts) and you want each change to run only the suite, tools and live system of the part it touches. Then, in `.factory/config.sh`:

1. Declare the components: `FACTORY_COMPONENTS=("server=server/" "app=apps/android/" "scripts=scripts/")` (`<name>=<root>`).
2. Move each part's settings and `project_*` functions into a `component_<name>` function (`-` in a name becomes `_`): `FACTORY_STACK`, `FACTORY_TEST_HINT`, `FACTORY_REQUIRED_TOOLS`, `FACTORY_CODE_PATHS`, `FACTORY_CODE_COMMANDS`, `FACTORY_TEST_FILE_PATTERN`, `FACTORY_LOCKED_EXTRA`, `FACTORY_VERIFY_URL`, `FACTORY_VERIFY_COMMANDS`, `project_setup`, `project_tests` (required), `project_red_checks`, `project_start`, `project_ready`, `project_stop`. Once components are declared, these values outside the functions are ignored; shared settings (sensitive paths, documentation layout, effort, labels, `project_security_scan`) stay where they are. `config.example.sh` and `docs/CONFIGURATION.md` of the factory have a complete example.
3. Remove `techspec` from `FACTORY_SKIP_STAGES` if it is there: with components, the technical specification is what binds a change to its components, and the factory refuses to skip it.
4. Run `.factory/core/bin/factory doctor`: it checks each component (its function, root, tools, and code paths outside its root).

What changes after that: a change is bound to the components its technical specification names, with no label on the issue. A component without `project_start` has no verify stage. A change across components needs a complete contract between them (`contract.md`, or an OpenAPI or JSON Schema `contract.*`, in the change's specification folder); the new `split` stage merges the specifications and the contract in a pull request of their own, then opens one sub-issue per component. A gap in the contract stops a component as `contract` for the owner instead of being patched on one side; the last component merged closes the parent.

**Declare components when no change is in flight past `techspec`.** A change records its components at that stage; one that passed it before the declaration has none recorded, and would run its remaining stages without any component's settings. Let such changes finish (or move them back to `techspec` in their `state.json`) before merging the `config.sh` change.

## From 0.6 to 0.7

0.7 makes a run cheaper in tokens. The update pull request is enough: no token permission, no `state.json` change, and changes in flight resume as they are. Check the points below that apply to you.

### Each agent is sent less

An agent is now given only the tools its profile allows (`claude --tools`), and no MCP server (`--strict-mcp-config`); its prompt cache lasts 5 minutes instead of an hour (`FACTORY_PROMPT_CACHE_TTL`). Nothing to do, unless:

- **your agents used an MCP server** (a `.mcp.json` in the repository, with `mcp__…` rules in `FACTORY_CODE_COMMANDS` or `FACTORY_VERIFY_COMMANDS`): it is no longer loaded. Tell us in an issue what it was for; until then, stay on 0.6 for that repository.
- **your test suite or a build runs longer than 5 minutes inside one agent turn** (the `implement` or `tests` agent runs it): the cache expires while it runs and is written again on the next request, which can cost more than the hour did. Set `FACTORY_PROMPT_CACHE_TTL=1h` in `.factory/config.sh`.

`factory doctor` lists `FACTORY_PROMPT_CACHE_TTL` among the settings `config.sh` leaves at their default; that is expected.

### Some agents run on Sonnet

Six agents now run on Sonnet by default, at about half the cost: `usecases`, `testcases`, `techspec`, `review-standards`, `merge` and `tickets`, whose work a gate or a later agent checks. The others stay on Opus. `docs/CONFIGURATION.md` of the factory says why, with the evaluation results.

- **You set `FACTORY_MODEL`** (in `config.sh` or as a repository variable): nothing changes, every agent keeps that model.
- **To keep everything on Opus**: set `FACTORY_MODEL=claude-opus-5-5`, or one agent at a time: `FACTORY_MODEL_TECHSPEC=claude-opus-5-5`.
- **You edited `factory.yml`, `factory-repair.yml` or `factory-tickets.yml`**: merge their new `FACTORY_MODEL_<AGENT>` lines by hand (the update writes `<file>.factory-new`), or repository variables of those names do not reach the agents. `config.sh` works without them.

### Agent limits

An agent that reaches its turn limit now stops the run for you (`factory:needs-input`, reason `agent-limit`) instead of failing and being relaunched by the supervisor. Answer on the issue once you have split it or raised `FACTORY_MAX_TURNS` in `.factory/config.sh`. Optional: `FACTORY_MAX_BUDGET_USD`, in `config.sh` or as a repository variable, caps what one agent session may spend. If you edited `factory.yml`, `factory-repair.yml` or `factory-tickets.yml`, merge their new `FACTORY_MAX_BUDGET_USD` line by hand for the repository variable to reach the agents.

### After the merge

Run `.factory/core/bin/factory doctor`. It prints each agent's model and effort, and warns about the labels `factory:small` and `factory:tickets` when they do not exist yet. [docs/COSTS.md](../../docs/COSTS.md) of the factory (also linked from the factory's README) lists what 0.7 turns on by default and what is worth turning on.

### Review rounds

From the second review round on, the reviewers read the changes since the previous round. Nothing to do: a change in flight whose `state.json` has no `reviewed_head` (it was reviewed by 0.6) gets one full review more, then the shorter ones.

### Small changes

An issue labelled `factory:small` now skips the use cases and the technical specification. Nothing to do to keep the previous behaviour. To use it, create the label once:

```sh
gh label create factory:small --color C2E0C6 --description "Agent factory: no use cases or technical specification"
```

**A label of your own named `factory:small`?** Rename it before merging the update, or set `FACTORY_SMALL_LABEL` in `.factory/config.sh` to another name.

## From 1.1 to 1.2: migration to request priorities

Since 1.1 the supervisor launches only the use cases of a request with a priority, and every piece of the factory's own work belongs to a request. The update to 1.2 (from any earlier version) migrates the project's issues once, on GitHub, when `factory update` runs (by hand, or in the `factory-update` workflow), and prints what it decided in a section **Migration to request priorities** of its notice (in the update pull request's description, under "What the installer did"):

- **Priorities of open requests.** A request that has one priority label (`priority:must`, `priority:should`, `priority:could` or `priority:wont`) keeps it. `priority:high` becomes `priority:must` and `priority:low` becomes `priority:could`. A request with neither (or both) gets the priority the **ranking agent** proposes, `must`, `should` or `could`, listed with its one-line reason. The old labels are removed from requests. A request with two priority labels is listed as conflicting, for you to fix. AI requests, use cases and closed issues are not changed.
- **`ai-dev`.** The label is removed from every issue (open or closed) and every pull request (open, closed or merged) that carries it, and the notice gives one count for both; the label itself stays defined in the repository. Issues in the factory go on by their `factory:<stage>` label: no run is stopped, restarted or launched.
- **AI requests.** Each open `type:technical` or `base-bug` issue that belongs to no open request becomes the sub-issue of a new AI request (`type:ai-request`), labelled `priority:must` for a base bug and `priority:could` otherwise.
- **Loose issues.** Every other open issue outside a request is listed, and not changed.

The ranking agent runs `claude` (another command with the environment variable `FACTORY_PRIORITY_AGENT`) on the model `FACTORY_RANK_MODEL` (by default the supervisor's ranking model), with no tools; when it cannot run, those requests are listed `no priority` for you to label. Running the update again changes nothing it already migrated. `--dry-run` lists the plan without changing anything on GitHub or running the ranking agent.

**In the `factory-update` workflow** the ranking agent cannot run: the workflow installs neither `claude` nor its token. So when the migration runs there, every open request without a priority stays without a MoSCoW label and is listed `no priority`; this is expected, not a fault. To have those requests ranked, run `factory update` locally, with `claude` installed and signed in, before merging the update pull request (while the installed version on the base branch is still older than 1.2); the ranking agent then proposes their priorities. Otherwise label each request listed `no priority` by hand with one MoSCoW label (the `gh issue edit` commands below). Once the update pull request is merged, the migration does not run again, so labelling by hand is the only way left.

**Review afterwards:** the priorities the ranking agent proposed (change any label you disagree with), the AI requests opened (change or remove their priority, or close one you do not want), and the loose issues (turn each into a request, or the use case of one, since the supervisor ranks them after the work of every request). Lines marked `failed` or `no priority` are yours to do by hand.

**When the migration did not run** (the section says so and why: no `gh`, not authenticated, no GitHub repository), or to do part of it by hand, from the repository with `gh` authenticated:

```sh
# a request with priority:high (priority:low: --add-label priority:could --remove-label priority:low)
gh issue edit <n> --add-label priority:must --remove-label priority:high
# a request without a priority: choose must, should or could
gh issue edit <n> --add-label priority:should
# ai-dev, from every issue (open or closed) and every pull request (open, closed or merged) that carries it
gh issue list --state all -l ai-dev --limit 1000 --json number -q '.[].number' |
  xargs -r -I{} gh issue edit {} --remove-label ai-dev
gh pr list --state all -l ai-dev --limit 1000 --json number -q '.[].number' |
  xargs -r -I{} gh pr edit {} --remove-label ai-dev
```

For a `type:technical` or `base-bug` issue outside any request, open an issue labelled `type:ai-request` and a priority, and make the work its sub-issue: `gh api -X POST repos/{owner}/{repo}/issues/<ai request>/sub_issues -F sub_issue_id=$(gh api repos/{owner}/{repo}/issues/<work> -q .id) -F replace_parent=true`.

To undo a choice of the migration, relabel the request, or close the AI request it opened.

## What an update changes, and what it never does

| Files | On update |
|---|---|
| `.factory/core/`, `.factory/config.example.sh`, the `factory-*` skills, the `factory*.yml` workflows | replaced by the new version when you did not edit them |
| any of those that you **edited** | **merged**: with the installed version as the base, a three-way merge keeps your edits and adds the factory's changes, and the file is updated. When both changed the same lines, your file stays as it is and the merge, with conflict markers, goes beside it as `<file>.factory-new`. The new upstream version is kept in `.factory/base/` as the base of the next merge |
| a managed file you **deleted** | stays deleted |
| a file the new version no longer ships | removed if you never edited it; kept (and now yours) if you did |
| the marked blocks in `AGENTS.md`, `CLAUDE.md`, `.gitignore` | the block only; the rest of each file never changes. An edited block is kept and the new file proposed as `<file>.factory-new` |
| `.factory/config.sh` | **never touched, except that folder command rules are rewritten** (below): new settings appear in `config.example.sh`, and `factory doctor` lists those your `config.sh` leaves at their default |
| `.factory/local/` | **never touched** |
| your skills, rules, code and documentation | never touched |

**Folder command rules.** A Claude Code rule `Bash(<prefix>/:*)`, for example `Bash(bash tests/:*)`, matches no command under the folder, so agents are refused `bash tests/install.test.sh`; `Bash(<prefix>/*)` grants them. Every update rewrites each folder command rule of `.factory/config.sh` (in any command list, a component's or a commented-out line) into the working form, changes nothing else in the file, and lists each rewrite in its notice as `rewritten  Bash(bash tests/:*) → Bash(bash tests/*)`, in the printed output and the update pull request's description. `--dry-run` lists them without writing. Until then, `factory doctor` warns about each one, naming the setting and the rule to write instead.

To resolve a `.factory-new`: open it beside the file, take what you want into the file (the conflict markers show both sides), delete the `.factory-new`, and commit. `factory doctor` lists those left. The installer refuses to run on a dirty working tree, so an unresolved `.factory-new` blocks the next update until you deal with it.

## Changes in flight

The workflows copy `.factory/` from the base branch at the start of each run, so a run that is going on when the update merges finishes with the old version, and its next run uses the new one. Within a major version the new version resumes any change the old one left: same stage names, the same `state.json` (new fields are optional), the same files in the change folder. A stage name the version does not know stops the run at once, saying how to fix `state.json`.

The first supervisor passes after an update may resume issues the factory had stopped on: each issue it gave up on, or that stopped with a merge conflict, under an older version gets one more try with the new version, with a comment naming both versions. They take the free places before new issues. Stops that wait for your decision are not resumed.

## Versions and what they promise

Releases follow [semantic versioning](https://semver.org):

- **Patch** (0.2.1): fixes. Nothing to do.
- **Minor** (0.3.0): new features and settings, all off or backward compatible by default. A renamed setting keeps working under its old name with a warning in `factory doctor` until the next major version.
- **Major** (1.0.0): something you must act on; its upgrade notes say what.

Every release's entry in `CHANGELOG.md` has **Upgrade notes** when there is something to do. Before 1.0.0, minor versions may also need an action: always read the notes.

## Going back

An update is one commit on one branch: to undo it after the merge, revert that merge commit (`git revert -m 1 <merge>`). The manifest goes back with it, so the next update starts from the version you returned to. To stay on a version, set `FACTORY_UPDATES=off`, or close the update pull request: the workflow refreshes it each day, and opens a new one only for a newer release.

## When it goes wrong

| Message | What to do |
|---|---|
| `checksum mismatch` | the downloaded release is not the one published: do not install it; try again, and report it if it persists |
| `the working tree ... has uncommitted changes` | commit, stash or resolve (including `*.factory-new`) first: an update is one reviewable diff |
| `the manifest does not say where the factory comes from` | pass `--repo https://github.com/<owner>/<repo>` once (or set `FACTORY_REPO_URL`); the manifest records it |
| the update pull request fails to push (`refusing to allow ... workflow`) | give `FACTORY_TOKEN` *Workflows: read and write* |
| a run stops after the update with an unknown stage | the change was started by a version with another stage: set `stage` in its `state.json` as the message says |
