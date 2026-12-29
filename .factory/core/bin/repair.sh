#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# Repair of the agent factory: fixes, on the base branch, the cause of a technical stop of an issue, then resumes it.
#
#   .factory/core/bin/repair.sh <issue>
#
# Started by factory-repair.yml when the supervisor posts a repair comment (supervisor.mjs, REPAIRED and spent
# retries): a failed gate, a blocked environment, an error that relaunches did not cure. A repair agent
# reads the stop, the factory's agent logs and the run log, and fixes the cause on a branch from the base
# branch: this project's factory extensions (.factory/local/), code, tests or documentation. The fix must
# pass the suite (run_suites); then this script merges it and relaunches the issue with a supervisor
# comment, which starts the factory workflow at the stage where it stopped. When the agent finds no fix, or
# the fix fails, the supervisor gives up on the issue (one comment and factory:needs-human).
#
# In a monorepo the repair works with the component recorded for the issue on its work branch: its code
# paths, commands and suite. Without one (the issue stopped before its technical specification) it edits
# only the shared paths and runs every component's suite. A fix touching a one-way path or content
# (one_way_changes) is not merged: its pull request waits for the owner, and the supervisor relaunches the
# issue once it is merged.
#
# Never changed by a repair: CI, dependencies, the factory core (.factory/core/, managed by the installer: a
# bug there is reported for the factory's own repository), the project's skills and agent instructions
# (AGENTS.md, CLAUDE.md, skill folders). A recurring agent mistake is fixed with a rule in
# .factory/local/prompts/<stage>.md, which adds to the core prompt and to the skills without removing anything.
set -euo pipefail

FACTORY_BIN="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source "$FACTORY_BIN/lib.sh"
source "$FACTORY_BIN/gates.sh"

ISSUE=${1:-}
[[ "$ISSUE" =~ ^[0-9]+$ ]] || { sed -n '2,4p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
cd "$(git rev-parse --show-toplevel)"
load_config
for cmd in claude gh git jq ${FACTORY_REQUIRED_TOOLS[@]+"${FACTORY_REQUIRED_TOOLS[@]}"}; do command -v "$cmd" >/dev/null || die "$cmd is required"; done

MODEL=$(model_for repair)
efforts=$(check_efforts) || die "$efforts"
models=$(check_models) || die "$models"
EFFORT=$(effort_for repair)
MAX_TURNS=${FACTORY_REPAIR_MAX_TURNS:-200}
ATTEMPTS=${FACTORY_REPAIR_ATTEMPTS:-2}
REPO=$(gh repo view --json nameWithOwner -q .nameWithOwner)
TRUSTED_ACTORS=${FACTORY_TRUSTED_ACTORS:-${REPO%%/*}}
LOG_DIR=${FACTORY_LOG_DIR:-$(mktemp -d)}; mkdir -p "$LOG_DIR"
CTX=.factory-repair # context for the agent and its summary; never committed (.gitignore)
# Everything sensitive except this project's own factory extensions, which are where a repair belongs.
forbidden() { local p; while IFS= read -r p; do case $p in .factory/local/*) continue ;; esac; ! is_sensitive "$p" || echo "$p"; done; }
FAIL_REASON=error FAIL_DETAIL=''
export ISSUE FACTORY_BASE_BRANCH LOG_DIR

[ -z "$(git status --porcelain)" ] || die "the working tree is not clean"
git var GIT_COMMITTER_IDENT >/dev/null 2>&1 || die "git has no identity to commit with: set user.name and user.email"

# The repair being answered: the last supervisor repair comment on the issue.
REPAIR=$(gh api --paginate "repos/$REPO/issues/$ISSUE/comments?per_page=100" | jq -s -c --arg t "$TRUSTED_ACTORS" '
  ($t | split(",")) as $trusted | [.[][] | select(.user.login as $a | $trusted | index($a)) |
  .body | capture("<!-- factory-supervisor (?<m>\\{\"action\":\"repair\".*?\\}) -->").m | fromjson] | last // {}')
PROGRESS=$(jq -r '.progress // ""' <<<"$REPAIR")
REASON=$(jq -r '.reason // ""' <<<"$REPAIR")
log "repair of #$ISSUE: stop $REASON at ${PROGRESS:-?}, logs $LOG_DIR"

supervisor_comment() { # supervisor_comment <marker JSON> <with factory marker: 0|1> < body
  { [ "$2" = 0 ] || printf '%s\n' "$FACTORY_MARKER"
    printf '<!-- factory-supervisor %s -->\n' "$1"; cat
    [ -z "${GITHUB_RUN_ID:-}" ] || printf '\nRepair run: %s/%s/actions/runs/%s\n' "$GITHUB_SERVER_URL" "$GITHUB_REPOSITORY" "$GITHUB_RUN_ID"
  } | gh issue comment "$ISSUE" --body-file - >/dev/null
}

give_up() { # give_up <why>: the supervisor stops on this issue until the owner answers
  local meta
  meta=$(jq -cn --arg p "$PROGRESS" '{action: "give-up", reason: "repair-failed", progress: $p}')
  printf '%s\n\nAnswer in a comment to resume the factory.\n' "The repair could not fix the stop above: $1" | supervisor_comment "$meta" 1
  set_stage_label needs-human
  log "gave up: $1"
}

# Any unexpected failure ends the repair as a give-up, so the supervisor does not wait for it.
on_exit() {
  local code=$?
  [ "$code" -ne 0 ] || return 0
  set +e
  # A usage limit is no reason to give up: the supervisor starts another repair once this one has timed out.
  [ "$FAIL_REASON" != usage-limit ] || { log "stopped by the usage limit"; return 0; }
  give_up "${FAIL_DETAIL:-the repair script failed (exit status $code)}"
}
trap on_exit EXIT
trap 'trap - EXIT; exit 130' INT TERM

# ---- context for the agent ----

gather_context() {
  local run branch="ai-dev/issue-$ISSUE"
  rm -rf "$CTX"; mkdir -p "$CTX/agent-logs"
  gh issue view "$ISSUE" --json number,title,body,author,comments | jq -r --arg t "$TRUSTED_ACTORS" '
    ($t | split(",")) as $trusted |
    "# Issue #\(.number) \(.title)\n\n" +
    (if (.author.login as $a | $trusted | index($a)) then .body else "_Body by an untrusted author, not shown._" end) +
    "\n\n## Last comments by trusted authors (factory stops, supervisor decisions, owner answers)\n" +
    ([.comments[] | select(.author.login as $a | $trusted | index($a))] | .[-12:] |
      map("\n### \(.author.login) at \(.createdAt)\n\n\(.body)\n") | join(""))' >"$CTX/issue.md"
  run=$(gh run list --workflow "${FACTORY_WORKFLOW:-factory.yml}" --limit 200 --json databaseId,displayTitle,conclusion |
    jq -r --arg t "factory #$ISSUE" '[.[] | select(.displayTitle == $t and .conclusion != "skipped")][0].databaseId // empty')
  if [ -n "$run" ]; then
    echo "$run" >"$CTX/run-id"
    gh run download "$run" -D "$CTX/agent-logs" >/dev/null 2>&1 || true
    gh run view "$run" --log 2>/dev/null | gate_log | tail -800 >"$CTX/run.log" || true
  fi
  if git fetch -q origin "$branch" 2>/dev/null; then
    {
      echo "# Branch $branch"
      echo; echo "## Commits not in $FACTORY_BASE_BRANCH"; git log --oneline "origin/$FACTORY_BASE_BRANCH..origin/$branch" | head -40
      echo; echo "## Files changed against $FACTORY_BASE_BRANCH"; git diff --stat "origin/$FACTORY_BASE_BRANCH...origin/$branch" | tail -60
      echo; echo "## state.json"; git show "origin/$branch:$(git ls-tree -r --name-only "origin/$branch" -- "$CHANGES_DIR" |
        grep -E "issue-$ISSUE-[^/]*/state\.json$" | head -1)" 2>/dev/null || echo "(none)"
    } >"$CTX/branch.md"
  fi
}

# issue_component: the one declared component that the issue's state.json on its work branch records, or nothing
# (no work branch, no state, no record, several components, or a name FACTORY_COMPONENTS no longer declares).
issue_component() {
  local branch="origin/ai-dev/issue-$ISSUE" file name
  git rev-parse -q --verify "$branch" >/dev/null || return 0
  file=$(git ls-tree -r --name-only "$branch" -- "$CHANGES_DIR" | grep -E "issue-$ISSUE-[^/]*/state\.json$" | head -1 || true)
  [ -n "$file" ] || return 0
  name=$(git show "$branch:$file" 2>/dev/null | jq -r '.components // [] | if length == 1 then .[0] else empty end' 2>/dev/null || true)
  if [ -n "$name" ] && component_root "$name" >/dev/null; then printf '%s\n' "$name"; fi
}

# bind_component: the settings, edit paths and commands of the repair. Flat: the configuration's. Monorepo: those of
# the issue's component, or no code path and no command when none is bound.
bind_component() {
  REPAIR_COMPONENT="" REPAIR_CODE_PATHS=() REPAIR_CODE_COMMANDS=()
  if components_declared; then
    REPAIR_COMPONENT=$(issue_component)
    [ -n "$REPAIR_COMPONENT" ] || return 0
    activate_component "$REPAIR_COMPONENT"
  fi
  REPAIR_CODE_PATHS=(${FACTORY_CODE_PATHS[@]+"${FACTORY_CODE_PATHS[@]}"})
  REPAIR_CODE_COMMANDS=(${FACTORY_CODE_COMMANDS[@]+"${FACTORY_CODE_COMMANDS[@]}"})
}

unbound() { components_declared && [ -z "$REPAIR_COMPONENT" ]; }

# component_context <tools>: the run context lines about the component, stack and tests.
component_context() {
  if ! unbound; then
    [ -z "$REPAIR_COMPONENT" ] || printf -- '- Component: %s (root %s)\n' "$REPAIR_COMPONENT" "$(component_root "$REPAIR_COMPONENT")"
    printf -- '- Stack: %s; tests: %s\n' "$FACTORY_STACK" "$FACTORY_TEST_HINT"
    return 0
  fi
  printf -- '- Component: none is bound to this issue (it stopped before its technical specification named one). You may edit only: %s. You have no command to run a component'"'"'s tests. When the fix needs a change in component code, answer `Result: cannot-fix` and say in the summary that the fix is in component code, naming the files when you know them.\n' \
    "$(tr ',' '\n' <<<"$1" | sed -n 's/^Edit(\(.*\))$/`\1`/p' | paste -sd, - | sed 's/,/, /g')"
  printf -- '- Components of the project, for information:\n%s\n' "$(components_summary)"
}

run_repair_agent() { # run_repair_agent <attempt> <feedback>
  local tools prompt rc=0
  # shellcheck disable=SC2034 # read by apply_deletions in lib.sh
  CHANGE_DIR=$CTX # deletions listed by the repair agent go through apply_deletions like any stage's
  tools="Read,Glob,Grep$(edit_rules "$CTX/**" ".factory/local/**" "$FACTORY_DOCS/**" ${REPAIR_CODE_PATHS[@]+"${REPAIR_CODE_PATHS[@]}"})"
  [ -z "$FACTORY_API_CONTRACT" ] || tools+=$(edit_rules "$FACTORY_API_CONTRACT")
  [ "${#REPAIR_CODE_COMMANDS[@]}" -eq 0 ] || tools+=$(join_rules "${REPAIR_CODE_COMMANDS[@]}")
  tools+=",Bash(bash -n:*),Bash(git diff:*),Bash(git status:*),Bash(git log:*),Bash(git show:*),Bash(date -u:*)"
  prompt="$(cat "$FACTORY_BIN/../prompts/repair.md")
$( [ ! -s "$FACTORY_HOME/local/prompts/repair.md" ] || printf '\n## Project rules for repairs\n\n%s\n' "$(cat "$FACTORY_HOME/local/prompts/repair.md")")

## Run context
- Issue: #$ISSUE, stopped with \`$REASON\` at stage/round \`$PROGRESS\`
- Context folder: $CTX (issue.md, branch.md, run.log, agent-logs/)
- Work branch of the issue: ai-dev/issue-$ISSUE (read it with \`git show origin/ai-dev/issue-$ISSUE:<path>\`)
- Base branch, checked out here: $FACTORY_BASE_BRANCH
- Factory core (read-only for you): .factory/core/ (workflow reference: .factory/core/docs/WORKFLOW.md)
$(component_context "$tools")
- Write your summary to $CTX/summary.md
$(bash_rules "$tools")
- Attempt $1 of $ATTEMPTS
$2"
  log "repair agent, attempt $1, effort $EFFORT"
  env -u GH_TOKEN -u GITHUB_TOKEN -u FACTORY_GH_TOKEN CLAUDE_CODE_SUBPROCESS_ENV_SCRUB=1 \
    CLAUDE_CODE_PROMPT_CACHE_TTL="$PROMPT_CACHE_TTL" \
  claude -p "$prompt" \
    --model "$MODEL" --effort "$EFFORT" --max-turns "$MAX_TURNS" \
    --tools "$(tool_names "$tools")" --strict-mcp-config \
    --allowedTools "$tools" --disallowedTools "$SECRET_READS" \
    --output-format json >"$LOG_DIR/repair.json" 2>"$LOG_DIR/repair.err" || rc=$?
  drop_placeholders # before check_fix and the commit of the fix
  [ "$rc" -eq 0 ] || { agent_log repair; agent_failed repair; }
  agent_log repair
  if jq -e 'type == "object" and .is_error == true' "$LOG_DIR/repair.json" >/dev/null 2>&1; then agent_failed repair; fi
  apply_deletions "$tools"
}

gate_log() { if [ -n "${FACTORY_LOG_NOISE:-}" ]; then grep -vE "$FACTORY_LOG_NOISE" || true; else cat; fi; }

changed() { git status --porcelain --untracked-files=all | cut -c4- | sed 's/.* -> //' | grep -v "^$CTX/" || true; }

# check_fix: prints why the fix cannot be merged, and fails; succeeds when it passes everything.
check_fix() {
  local files bad out rc
  files=$(changed)
  [ -n "$files" ] || { echo "the agent changed no file"; return 1; }
  bad=$(forbidden <<<"$files")
  [ -z "$bad" ] || { echo "a repair may not change these files: $bad"; return 1; }
  for f in $(grep -E '\.sh$' <<<"$files" || true); do [ ! -f "$f" ] || bash -n "$f" || { echo "$f has a syntax error"; return 1; }; done
  # Outside any `if`/`||`, so run_suites gets errexit for the components' suites.
  set +e
  out=$(set -e; run_suites 2>&1)
  rc=$?
  set -e
  if [ "$rc" -ne 0 ]; then
    printf 'the suite fails with the fix:\n%s\n' "$(gate_log <<<"$out" | tail -60)"
    return 1
  fi
}

# run_suites: the bound suite (flat, or the issue's component), with the exit status of project_tests as before; with
# no component bound, every component's suite in declaration order, each with its own settings and errexit on (the
# pattern of setup_project), naming the first one that fails. Called with errexit on and outside any `if`/`||`.
run_suites() {
  unbound || { set +e; run_all_tests; return; }
  local c rc
  for c in $(component_names); do
    echo "==> suite: $c"
    set +e
    ( set -e; activate_component "$c"; run_all_tests )
    rc=$?
    set -e
    [ "$rc" -eq 0 ] || { echo "the suite of component $c fails (status $rc)"; return 1; }
  done
}

summary() { if [ -s "$CTX/summary.md" ]; then cat "$CTX/summary.md"; else tail -40 "$LOG_DIR/repair.log"; fi; }

# ---- repair ----

git fetch -q origin "$FACTORY_BASE_BRANCH"
BRANCH="factory-repair/issue-$ISSUE-$(date -u +%Y%m%d-%H%M)"
git switch -q -C "$BRANCH" "origin/$FACTORY_BASE_BRANCH"
gather_context
bind_component

feedback="" fixed=""
for attempt in $(seq 1 "$ATTEMPTS"); do
  run_repair_agent "$attempt" "$feedback"
  if grep -qiE '^Result:[[:space:]]*cannot-fix' "$CTX/summary.md" 2>/dev/null; then
    break
  fi
  # Outside any `if`/`||`: an `if` would turn errexit off in run_suites (check_fix).
  set +e
  why=$(check_fix)
  rc=$?
  set -e
  if [ "$rc" -eq 0 ]; then fixed=1; break; fi
  log "attempt $attempt: $(tail -1 <<<"$why")"
  feedback="- The previous attempt cannot be merged; keep what is right and fix this:
\`\`\`
$why
\`\`\`"
done

if [ -z "$fixed" ]; then
  give_up "$( [ -n "${why:-}" ] && printf '%s\n\n' "Last check: ${why%%$'\n'*}")$(summary)"
  exit 0
fi

SUMMARY=$(summary)
rm -rf "$CTX"
git add -A
git commit -q -m "fix(factory): repair the stop of #$ISSUE ($REASON at $PROGRESS)" -m "$SUMMARY" -m "Refs: #$ISSUE"
# One-way changes (same rule as a factory pull request), listed "- `path` (by path|content)".
ONEWAY=$(one_way_changes | sed -E 's/^(.*) \((path|content)\)$/- `\1` (by \2)/')
git push -q -u origin "$BRANCH"
if [ -n "$ONEWAY" ]; then
  NOTE="The repair passed the suite. This pull request changes something the project reserves for a human (FACTORY_ONE_WAY_PATHS / FACTORY_ONE_WAY_PATTERN):
$ONEWAY

Review it and merge it yourself; the factory does not merge it. Merging it resumes #$ISSUE."
else
  NOTE="The repair passed the suite. Merged by the factory's repair (\`.factory/core/bin/repair.sh\`)."
fi
PR_URL=$(gh pr create --base "$FACTORY_BASE_BRANCH" --head "$BRANCH" --title "fix(factory): repair the stop of #$ISSUE ($REASON at $PROGRESS)" \
  --body "$SUMMARY

$NOTE

Refs: #$ISSUE

🤖 Generated with [Claude Code](https://claude.com/claude-code)")
PR=${PR_URL##*/}
[[ "$PR" =~ ^[0-9]+$ ]] || die "gh pr create returned no pull request URL: $PR_URL"

if [ -n "$ONEWAY" ]; then
  # Left to the owner: the supervisor relaunches the issue once this pull request is merged (supervisor.mjs).
  meta=$(jq -cn --arg p "$PROGRESS" --argjson pr "$PR" '{action: "one-way", reason: "repair-one-way", progress: $p, pr: $pr}')
  printf 'The repair fixed the cause of the stop in %s, but the fix changes something the project reserves for a human:\n%s\n\nReview and merge it yourself. Merging it resumes the factory at stage `%s`.\n\n%s\n' \
    "$PR_URL" "$ONEWAY" "${PROGRESS%%/*}" "$SUMMARY" | supervisor_comment "$meta" 1
  set_stage_label needs-human
  log "repair PR #$PR left to the owner (one-way changes)"
  exit 0
fi

out=$(gh pr merge "$PR" --merge --delete-branch --match-head-commit "$(git rev-parse HEAD)" 2>&1) ||
  die "the repair PR #$PR passed the suite but could not be merged: $out"
log "repair PR #$PR merged"

meta=$(jq -cn --arg p "$PROGRESS" '{action: "relaunch", reason: "repaired", progress: $p, counted: false, attempt: 0}')
# Without the factory marker: this comment starts the factory workflow, which resumes at the stage where it stopped.
printf 'The supervisor repaired the cause of the stop in #%s and resumes the factory.\n\n%s\n' "$PR" "$SUMMARY" | supervisor_comment "$meta" 0
