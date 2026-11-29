# Updating the agent factory

This guide is for a repository that already uses the factory. It is installed with the factory as `.factory/core/docs/UPDATING.md`; the factory's repository keeps the same file in `core/docs/`.

## In short

1. A pull request titled **"Update the agent factory to vX.Y.Z"** appears (the `factory-update` workflow checks every Monday), or you run `.factory/core/bin/factory update` yourself.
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

The `factory-update` workflow (installed with the other workflows) runs every Monday at 06:17 UTC and on demand (Actions → factory-update → Run workflow, optionally with a tag). When the latest release is newer than the installed version it:

1. checks out the base branch with its whole history (the installed versions in it are the bases of the three-way merges);
2. runs `factory update`, which downloads the release, checks it against the release's `SHA256SUMS`, and runs **that release's** installer;
3. commits the result on `factory/update-vX.Y.Z` and opens, or refreshes, a pull request with the `factory-update` label. Its description holds the versions, the upgrade notes of every version in between, what the installer did, and the files left to merge by hand.

It needs `FACTORY_TOKEN` with **Workflows: read and write** when the update changes a workflow (GitHub refuses a push that touches `.github/workflows/` otherwise), on top of the permissions in `docs/GITHUB.md`. Turn it off with the repository variable `FACTORY_UPDATES=off`.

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

## What an update changes, and what it never does

| Files | On update |
|---|---|
| `.factory/core/`, `.factory/config.example.sh`, the `factory-*` skills, the `factory*.yml` workflows | replaced by the new version when you did not edit them |
| any of those that you **edited** | **merged**: with the installed version as the base, a three-way merge keeps your edits and adds the factory's changes, and the file is updated. When both changed the same lines, your file stays as it is and the merge, with conflict markers, goes beside it as `<file>.factory-new`. The new upstream version is kept in `.factory/base/` as the base of the next merge |
| a managed file you **deleted** | stays deleted |
| a file the new version no longer ships | removed if you never edited it; kept (and now yours) if you did |
| the marked blocks in `AGENTS.md`, `CLAUDE.md`, `.gitignore` | the block only; the rest of each file never changes. An edited block is kept and the new file proposed as `<file>.factory-new` |
| `.factory/config.sh`, `.factory/local/` | **never touched**: new settings appear in `config.example.sh`, and `factory doctor` lists those your `config.sh` leaves at their default |
| your skills, rules, code and documentation | never touched |

To resolve a `.factory-new`: open it beside the file, take what you want into the file (the conflict markers show both sides), delete the `.factory-new`, and commit. `factory doctor` lists those left. The installer refuses to run on a dirty working tree, so an unresolved `.factory-new` blocks the next update until you deal with it.

## Changes in flight

The workflows copy `.factory/` from the base branch at the start of each run, so a run that is going on when the update merges finishes with the old version, and its next run uses the new one. Within a major version the new version resumes any change the old one left: same stage names, the same `state.json` (new fields are optional), the same files in the change folder. A stage name the version does not know stops the run at once, saying how to fix `state.json`.

## Versions and what they promise

Releases follow [semantic versioning](https://semver.org):

- **Patch** (0.2.1): fixes. Nothing to do.
- **Minor** (0.3.0): new features and settings, all off or backward compatible by default. A renamed setting keeps working under its old name with a warning in `factory doctor` until the next major version.
- **Major** (1.0.0): something you must act on; its upgrade notes say what.

Every release's entry in `CHANGELOG.md` has **Upgrade notes** when there is something to do. Before 1.0.0, minor versions may also need an action: always read the notes.

## Going back

An update is one commit on one branch: to undo it after the merge, revert that merge commit (`git revert -m 1 <merge>`). The manifest goes back with it, so the next update starts from the version you returned to. To stay on a version, set `FACTORY_UPDATES=off`, or close the update pull request: the workflow refreshes it each week, and opens a new one only for a newer release.

## When it goes wrong

| Message | What to do |
|---|---|
| `checksum mismatch` | the downloaded release is not the one published: do not install it; try again, and report it if it persists |
| `the working tree ... has uncommitted changes` | commit, stash or resolve (including `*.factory-new`) first: an update is one reviewable diff |
| `the manifest does not say where the factory comes from` | pass `--repo https://github.com/<owner>/<repo>` once (or set `FACTORY_REPO_URL`); the manifest records it |
| the update pull request fails to push (`refusing to allow ... workflow`) | give `FACTORY_TOKEN` *Workflows: read and write* |
| a run stops after the update with an unknown stage | the change was started by a version with another stage: set `stage` in its `state.json` as the message says |
