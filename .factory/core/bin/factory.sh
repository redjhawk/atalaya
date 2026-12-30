#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# Agent factory: takes one GitHub issue from specification to a merged pull request.
#
#   .factory/core/bin/factory.sh <issue> [--no-push] [--until <stage>]
#
# Stages (state in <docs>/changes/<change>/state.json on branch ai-dev/issue-<n>):
#   spec → usecases → testcases → techspec → tests (TDD red) → implement (green) → verify (feature path)
#   → pr → review (spec + standards) → triage ─ blocking ─► implement (max FACTORY_MAX_ROUNDS)
#                                            └ none ─────► merge → done
#
# Each agent stage is a fresh `claude -p` process with its own prompt and tools; deterministic gates
# (gates.sh) decide whether it may advance. Every stage is committed and pushed, so a later run resumes
# where the previous one stopped. The run stops, and asks on the issue, when it needs a functional answer.
# usecases, techspec and verify can be skipped (FACTORY_SKIP_STAGES); verify runs only when config.sh
# defines project_start. Runs the same locally and in the factory workflow.
set -euo pipefail

FACTORY_BIN="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source "$FACTORY_BIN/lib.sh"
source "$FACTORY_BIN/progress.sh"
source "$FACTORY_BIN/runsummary.sh"
source "$FACTORY_BIN/gates.sh"
source "$FACTORY_BIN/mergeboth.sh"

usage() { sed -n '2,4p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }

ISSUE="" UNTIL=""
while [ $# -gt 0 ]; do
  case "$1" in
    --no-push) export FACTORY_PUSH=0 ;;
    --until) UNTIL=$2; shift ;;
    -h|--help) usage ;;
    -?*) usage ;;
    *) [[ "$1" =~ ^[0-9]+$ ]] || { echo "factory: issue must be a number, not '$1'" >&2; exit 2; }; ISSUE=$1 ;;
  esac
  shift
done
[ -n "$ISSUE" ] || usage

cd "$(git rev-parse --show-toplevel)"
load_config
for cmd in claude gh git jq sha256sum ${FACTORY_REQUIRED_TOOLS[@]+"${FACTORY_REQUIRED_TOOLS[@]}"}; do
  command -v "$cmd" >/dev/null || die "$cmd is required"
done
# On Linux the Bash tool of the agents runs in Claude Code's sandbox, which needs bubblewrap and socat;
# without them no agent can run a test or a build, so the run stops before changing any stage.
if [ "$(uname -s)" = Linux ]; then
  for cmd in bwrap socat; do command -v "$cmd" >/dev/null || die "$cmd is required by the Claude Code sandbox"; done
fi

# MAX_TURNS and TRUSTED_ACTORS are read by lib.sh (run_agent, refresh_issue_context); the model and the effort
# are resolved per agent there (model_for, effort_for).
efforts=$(check_efforts) || die "$efforts"
models=$(check_models) || die "$models"
# shellcheck disable=SC2034
MAX_TURNS=${FACTORY_MAX_TURNS:-150}
MAX_ROUNDS=${FACTORY_MAX_ROUNDS:-3}         # review → fix rounds before asking the owner
MAX_ATTEMPTS=${FACTORY_MAX_ATTEMPTS:-3}     # implementation attempts against the green gate per round
STAGE_ATTEMPTS=${FACTORY_STAGE_ATTEMPTS:-2} # attempts of the other agent stages against their gate
MAX_VERIFY=${FACTORY_MAX_VERIFY:-2}         # verify failures sent back to implementation before asking
REPO=$(gh repo view --json nameWithOwner -q .nameWithOwner)
# shellcheck disable=SC2034
TRUSTED_ACTORS=${FACTORY_TRUSTED_ACTORS:-${REPO%%/*}}
LOG_DIR=${FACTORY_LOG_DIR:-$(mktemp -d)}; mkdir -p "$LOG_DIR"
BRANCH="ai-dev/issue-$ISSUE"
# A comment resumes only an issue in the factory; a dispatch or a local run starts any issue (FACTORY_EVENT is the
# event of the factory workflow, unset locally).
if [ "${FACTORY_EVENT:-}" = issue_comment ] && ! in_factory "$ISSUE"; then
  log "#$ISSUE is not in the factory: the comment starts no run"
  exit 0
fi
STAGES=(spec usecases testcases techspec split tests implement verify pr review triage merge)

# ---- branch and change folder ----

# A sub-issue that a split opened for one component (stage_split) carries a marker in its body, written by the
# factory with the owner's token. Its change starts at the test cases: the specifications and the contract are on
# the base branch already. Only a trusted author's marker counts.
COMPONENT_MARKER='<!-- factory-component '
start_component_change() {
  local spec
  spec=$(gh issue view "$ISSUE" --json body,author | jq -c --arg t "$TRUSTED_ACTORS" '
    select(.author.login as $a | $t | split(",") | index($a)) | .body |
    capture("<!-- factory-component (?<m>\\{.*?\\}) -->").m | fromjson' 2>/dev/null || true)
  [ -n "$spec" ] || return 0
  components_declared || die "#$ISSUE is the part of a split change for one component, but .factory/config.sh declares no FACTORY_COMPONENTS"
  jq --argjson m "$spec" '. + {stage: "testcases", components: [$m.component], split_parent: $m.parent, contract: $m.contract, parent_change: $m.change}' \
    "$STATE" >"$STATE.tmp" && mv "$STATE.tmp" "$STATE"
  # The parent's feature path needs every component running together; each side is proved by its own tests,
  # contract tests included.
  printf 'Part of the split change #%s for component `%s`: its feature path needs every component running together. This side is proved by its tests, contract tests included.\n' \
    "$(jq -r .parent <<<"$spec")" "$(jq -r .component <<<"$spec")" >"$CHANGE_DIR/no-feature-path.md"
  log "#$ISSUE: component $(jq -r .component <<<"$spec") of the split change #$(jq -r .parent <<<"$spec"); starting at the test cases"
}

[ -z "$(git status --porcelain)" ] || die "the working tree is not clean"
git var GIT_COMMITTER_IDENT >/dev/null 2>&1 || die "git has no identity to commit with: set user.name and user.email (the workflows set them from FACTORY_GIT_NAME and FACTORY_GIT_EMAIL)"
git fetch -q origin "$FACTORY_BASE_BRANCH"
if git ls-remote --exit-code --heads origin "$BRANCH" >/dev/null; then
  git fetch -q origin "$BRANCH"
  git switch -q -C "$BRANCH" "origin/$BRANCH"
else
  git switch -q -C "$BRANCH" "origin/$FACTORY_BASE_BRANCH"
fi

CHANGE_DIR=$( { find "$CHANGES_DIR" -maxdepth 1 -type d -name "*-issue-$ISSUE-*" 2>/dev/null || true; } | sort | head -1)
if [ -z "$CHANGE_DIR" ]; then
  slug=$(gh issue view "$ISSUE" --json title -q .title | iconv -t ascii//TRANSLIT |
    tr '[:upper:]' '[:lower:]' | tr -cs 'a-z0-9' '-' | cut -c1-40 | sed 's/^-//;s/-$//')
  CHANGE_DIR="$CHANGES_DIR/$(date -u +%Y-%m-%d-%H%M)-issue-$ISSUE-$slug"
  mkdir -p "$CHANGE_DIR"
  jq -n --argjson i "$ISSUE" '{issue: $i, stage: "spec", round: 0, series_start: 0, pr: ""}' >"$CHANGE_DIR/state.json"
  STATE="$CHANGE_DIR/state.json"
  start_component_change
fi
STATE="$CHANGE_DIR/state.json"
# The component this change is bound to (named by its technical specification, or by its split sub-issue).
if [ "$(jq '.components // [] | length' "$STATE")" = 1 ]; then
  activate_component "$(jq -r '.components[0]' "$STATE")"
  for cmd in ${FACTORY_REQUIRED_TOOLS[@]+"${FACTORY_REQUIRED_TOOLS[@]}"}; do
    command -v "$cmd" >/dev/null || die "$cmd is required (component $COMPONENT)"
  done
fi
CONTRACT_FILE=$(state_get contract)
export ISSUE CHANGE_DIR FACTORY_BASE_BRANCH LOG_DIR
log "issue #$ISSUE, branch $BRANCH, change $CHANGE_DIR, stage $(state_get stage), logs $LOG_DIR"

# ---- unexpected stops ----

# die, a failed command or a usage limit end the run with a non-zero status. The EXIT trap reports it on the
# issue with a stop marker, so that supervisor.mjs resumes the run once the cause is gone.
# A --no-push run keeps its state local and reports nothing; neither does a cancelled run (a signal).
FAIL_REASON=error FAIL_EXTRA='{}' FAIL_DETAIL='' FAIL_COMMAND=''
report_failure() {
  local code=$? detail
  set +e
  group_close # a crash or an abort never leaves the stage's group open
  # The run summary, however the run ends (a stop by stop_for_user has closed its row already).
  [ "$code" -eq 0 ] || runsum_stop_reason "$FAIL_REASON"
  runsum_write
  [ -z "${SYSTEM_PID:-}" ] || stop_system # a run that dies during verify leaves no system behind
  [ "$code" -ne 0 ] && [ "${FACTORY_PUSH:-1}" = 1 ] || return 0
  progress_stop "$FAIL_REASON"
  detail=${FAIL_DETAIL:-"\`${FAIL_COMMAND:-?}\` failed with exit status $code"}
  if [ "$FAIL_REASON" = usage-limit ]; then
    printf '%s\n\n_Agent factory, stage `%s`. The supervisor relaunches it after the reset; it resumes at this stage._\n%s\n' \
      "The run stopped: $detail" "$(state_get stage)" "$(run_link)" | issue_comment "$(stop_marker usage-limit "$FAIL_EXTRA")"
    set_stage_label waiting-limit
  elif [ "$FAIL_REASON" = agent-limit ]; then
    # Not retried: the same session would reach the same limit again. The owner splits the issue or raises it.
    printf '%s\n\n%s\n\n_Agent factory, stage `%s`. Answer in a comment to resume it at this stage._\n%s\n' \
      "The run stopped: $detail" \
      "Split the issue into smaller ones, or raise the limit (\`FACTORY_MAX_TURNS\`, \`FACTORY_MAX_BUDGET_USD\` in \`.factory/config.sh\`; \`FACTORY_MAX_BUDGET_USD\` also as a repository variable), then answer here." \
      "$(state_get stage)" "$(run_link)" | issue_comment "$(stop_marker agent-limit)"
    set_stage_label needs-input
  else
    printf '%s\n\n_Agent factory, stage `%s`. The supervisor retries it._\n%s\n' \
      "The run failed: $detail" "$(state_get stage)" "$(run_link)" | issue_comment "$(stop_marker error)"
    set_stage_label failed
  fi
}
run_link() { [ -z "${GITHUB_RUN_ID:-}" ] || echo "Run: $GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"; }
set -E # the ERR trap also runs in functions
trap 'FAIL_COMMAND=$BASH_COMMAND' ERR
trap report_failure EXIT
trap 'trap - EXIT; group_close; progress_settle; runsum_end "❌ error"; runsum_write; [ -z "${SYSTEM_PID:-}" ] || stop_system; exit 130' INT TERM

# ---- stage transitions ----

# run_skips <stage>: the run moves past this stage without running it (skip_reason in lib.sh, the rules the progress
# comment shows too). Two exceptions: a missing feature path, which stage_verify records itself, and split, which
# the run skips whenever state.json records no more than one component, as it always has, even where the comment
# does not know yet.
run_skips() {
  local reason
  if [ "$1" = split ]; then [ "$(jq '.components // [] | length' "$STATE")" -le 1 ]; return; fi
  reason=$(skip_reason "$1") && [ "$reason" != "no feature path" ]
}

next_stage() { # next_stage <stage>: the following stage that is not skipped
  local found=0 s
  for s in "${STAGES[@]}"; do
    if [ $found = 1 ]; then
      case $s in
        usecases|techspec|split|verify)
          if run_skips "$s"; then
            [ "$s" != verify ] || [ -z "$COMPONENT" ] || declare -F project_start >/dev/null || log "verify: component $COMPONENT has no project_start; no live verify stage"
            continue
          fi ;;
      esac
      echo "$s"; return
    fi
    [ "$s" != "$1" ] || found=1
  done
  echo "done"
}

advance() { # advance <commit message>: move to the next stage
  local next; next=$(next_stage "$(state_get stage)")
  state_set stage "$next"
  checkpoint "$1"
  set_stage_label "$next"
}

# goto_stage <stage> <commit message> [cause]: jump back (blocking findings, test problems); the cause (triage,
# test-problem, verify, checks) names the new section of the progress comment.
goto_stage() {
  state_set stage "$1"
  checkpoint "$2"
  set_stage_label "$1"
  progress_back "$1" "${3:-}"
}

# stop_back <stage> <cause>: before stop_for_user, a stop that moves the change back to <stage>. The stopped stage
# stays in the progress comment's current section; the resumed run starts the new one, named with the cause.
stop_back() {
  state_set stage "$1"
  progress_back_later "$1" "$2"
}

# stop_for_user <label> <reason> <message for the issue> [extra JSON for the stop marker]
# The reason (see stop_marker in lib.sh) tells the supervisor whether it may resume the run on its own.
stop_for_user() {
  local next
  case "$2" in
    base-bug|waiting-issue) next="The supervisor resumes it when that issue is closed." ;;
    blocked-env|merge-failed) next="The supervisor retries it; you can also answer in a comment." ;;
    dependency) next="Answer in a comment once the dependency is on the base branch." ;;
    usage-limit) next="The supervisor relaunches it after the reset; it resumes at this stage." ;;
    *) next="Answer in a comment to resume it." ;;
  esac
  group_close # the reason the run stops is outside the stage's group
  progress_stop "$2" # before the stop comment, which the owner reads after it
  printf '%s\n\n_Agent factory, stage `%s`. %s_\n' "$3" "$(state_get stage)" "$next" | issue_comment "$(stop_marker "$2" "${4:-}")"
  checkpoint "chore(factory): stop at $(state_get stage) ($2)"
  set_stage_label "$1"
  log "stopped: $1 ($2)"
  exit 0
}

# Gate output for humans: filter lines a project marks as noise (FACTORY_LOG_NOISE, a regex).
gate_log() { if [ -n "${FACTORY_LOG_NOISE:-}" ]; then grep -vE "$FACTORY_LOG_NOISE" || true; else cat; fi; }

gate_failed() { # gate_failed <gate function> <its output>; a gate prints its reason as its last line
  printf '%s\n' "$2" >&2
  PROGRESS_DETAIL=$(gate_log <<<"$2" | tail -30)
  stop_for_user needs-input gate "The \`$1\` gate failed after the agent finished: **$(gate_log <<<"$2" | tail -1)**

Last lines of its output:
\`\`\`
$(gate_log <<<"$2" | tail -30)
\`\`\`" "$(jq -cn --arg g "$1" '{gate: $g}')"
}

# run_stage <prompt> <tool profile> <gate function> [extra context]
# An agent stage, run again with the gate's output while the gate fails (STAGE_ATTEMPTS): agents sometimes
# miss one item that a gate checks, such as a requirement without a test case.
run_stage() {
  local name=$1 profile=$2 gate=$3 extra=${4:-} attempt out feedback="" refused
  for attempt in $(seq 1 "$STAGE_ATTEMPTS"); do
    [ "$attempt" = 1 ] || group_open "$name" "$attempt" # the main loop opened attempt 1
    run_agent "$name" "$profile" "$extra$feedback"
    # Every stage but implement (which handles it in its own loop) may report a block outside the change; for a
    # specification stage it is above all another issue whose change is not on the base branch yet.
    if [ -s "$CHANGE_DIR/blocked.md" ]; then
      handle_blocked "$name" "$(stage_author "$name")" "$([ "$name" = tests ] && echo "the same specifications" || echo "the issue as it is")"
      feedback="
$BLOCKED_FEEDBACK"
      continue
    fi
    [ "$name" != spec ] || { stop_if_declined; stop_if_questions; }
    [ "$name" != techspec ] || stop_if_questions # a contract gap that only the owner can settle
    if out=$(run_gate "$gate" 2>&1); then return 0; fi
    log "attempt $attempt of $name failed $gate: $(gate_log <<<"$out" | tail -1)"
    feedback="
- Attempt $((attempt + 1)) of $STAGE_ATTEMPTS. The previous attempt failed the \`$gate\` gate. Keep its work and fix what the gate reports:
\`\`\`
$(gate_log <<<"$out" | tail -40)
\`\`\`"
    refused=$(refused_calls "$name")
    [ -z "$refused" ] || feedback+="
- These tool calls of the previous attempt were refused by its permissions. Use the paths and commands your stage is allowed, with paths relative to the repository root:
\`\`\`
$refused
\`\`\`"
  done
  gate_failed "$gate" "$out"
}

stage_author() {
  case $1 in
    spec) echo "the functional specifier" ;; usecases) echo "the use-case writer" ;; testcases) echo "the test designer" ;;
    techspec) echo "the technical specifier" ;; tests) echo "the test author" ;; *) echo "the $1 agent" ;;
  esac
}

stop_if_declined() {
  [ -s "$CHANGE_DIR/declined.md" ] || return 0
  stop_for_user needs-input declined "## The specification stage declines this request

$(cat "$CHANGE_DIR/declined.md")

Answer in a comment (for example with the change that makes it buildable, or to confirm it should be built anyway) to resume it."
}

stop_if_questions() {
  [ -s "$CHANGE_DIR/questions.md" ] || return 0
  stop_for_user needs-input questions "## Functional questions

$(cat "$CHANGE_DIR/questions.md")"
}

# ---- stages ----

stage_spec() {
  local extra
  if verify_enabled; then
    extra="- The verify stage is enabled: write $CHANGE_DIR/feature-path.md. The verifier drives the system that project_start started once, with its default configuration, and runs only these commands: ${FACTORY_VERIFY_COMMANDS[*]}. It cannot restart or reconfigure the system, nor wait for time to pass."
  else
    extra="- The verify stage is disabled: no feature path is needed."
  fi
  run_stage spec spec gate_spec "$extra"
  advance "docs(spec): functional specification for #$ISSUE"
}

stage_usecases() {
  run_stage usecases docs gate_usecases
  advance "docs(use-cases): use cases for #$ISSUE"
}

stage_testcases() {
  # The exact list gate_testcases checks: new requirements and existing ones whose definition line changed.
  local extra
  extra="- Requirements to cover (each must appear in testcases.md): $(requirement_ids | tr '\n' ' ')"
  [ -z "$(state_get split_parent)" ] || extra="- This change is the part of the split change #$(state_get split_parent) that belongs to the component \`$COMPONENT\`. Its specifications are on the base branch already: write the test cases of this component's part of $(state_get parent_change)/testcases.md (keep their FR- and UC- IDs), and contract tests derived from the examples of $CONTRACT_FILE, each saying \"contract\"."
  run_stage testcases docs gate_testcases "$extra"
  advance "docs(test-cases): test cases for #$ISSUE"
}

stage_techspec() {
  run_stage techspec docs gate_techspec
  if components_declared; then
    state_set components "$(change_components | jq -R . | jq -sc .)"
    log "components of #$ISSUE: $(change_components | tr '\n' ' ')"
    if [ "$(jq '.components | length' "$STATE")" = 1 ]; then activate_component "$(jq -r '.components[0]' "$STATE")"; fi
  fi
  advance "docs(tech): technical specification for #$ISSUE"
}

# Split: a change that spans several components. Its specifications and contract are merged on their own first (a
# pull request with documentation only), then each component gets a sub-issue: an ordinary one-component run that
# starts at the test cases. The sub-issues do not wait for each other; the contract is what they share.
stage_split() {
  local pr contracts c n url subs
  [ "${FACTORY_PUSH:-1}" = 1 ] || { checkpoint "chore(factory): ready to split"; log "--no-push: stopping before the split"; exit 0; }
  contracts=$(contract_files | tr '\n' ' ')
  [ -n "$(state_get contract)" ] || state_set contract "$(contract_files | head -1)"
  checkpoint "chore(factory): split #$ISSUE by component"
  pr=$(state_get pr)
  if [ -z "$pr" ]; then
    pr=$(gh pr list --head "$BRANCH" --state all --json number -q '.[0].number')
    [ -n "$pr" ] || pr=$(gh pr create --base "$FACTORY_BASE_BRANCH" --head "$BRANCH" \
      --title "ai-dev #$ISSUE: specification and contract" --body "$(split_pr_body "$contracts")" | grep -oE '[0-9]+$')
    state_set pr "$pr"; checkpoint "chore(factory): pull request #$pr (specification and contract)"
  fi
  if [ "$(gh pr view "$pr" --json state -q .state)" != MERGED ]; then
    local failed rc=0 out
    [ -z "$(production_paths)" ] || die "the split pull request #$pr holds more than documentation: $(production_paths | tr '\n' ' ')"
    if [ "${FACTORY_CHECKS:-1}" = 1 ]; then
      failed=$(pr_checks "$pr") || rc=$?
      [ "$rc" = 0 ] || stop_for_user needs-input checks "The checks of the specification and contract PR #$pr fail or never finish:

$(format_checks "$failed")
Fix them on the branch \`$BRANCH\` and answer here."
    fi
    out=$(gh pr merge "$pr" --squash --match-head-commit "$(git rev-parse HEAD)" 2>&1) ||
      stop_for_user needs-human merge-failed "Merging the specification and contract PR #$pr failed:
\`\`\`
$out
\`\`\`
Fix the cause, or merge it by hand, then run the factory again."
  fi
  ensure_type_label "$TYPE_TECHNICAL"
  for c in $(jq -r '.components[]' "$STATE"); do
    [ -z "$(jq -r --arg c "$c" '.subs[$c] // empty' "$STATE")" ] || continue
    url=$(gh issue create --title "$(origin_prefix "$ISSUE") $(gh issue view "$ISSUE" --json title -q .title) ($c)" \
      --label "$TYPE_TECHNICAL" --body "$(component_issue_body "$c" "$pr")") || die "could not open the sub-issue of component $c: $url"
    n=${url##*/}
    state_set subs "$(jq -c --arg c "$c" --argjson n "$n" '(.subs // {}) + {($c): $n}' "$STATE")"
    checkpoint "chore(factory): sub-issue #$n for component $c"
    link_sub_issue "$ISSUE" "$n" || log "could not make #$n a sub-issue of #$ISSUE"
  done
  subs=$(jq -r '.subs | to_entries[] | "- #\(.value): component `\(.key)`"' "$STATE")
  state_set stage "done"
  checkpoint "chore(factory): #$ISSUE split by component"
  git push -q origin --delete "$BRANCH" >/dev/null 2>&1 || true
  set_stage_label split
  printf '%s\n' "This change spans several components. Its specification and contract are on \`$FACTORY_BASE_BRANCH\` (PR #$pr), and each component is built in its own sub-issue, in parallel:

$subs

This issue is closed when they all are merged. A sub-issue that finds the contract wrong stops and reports it here.

The sub-issues are launched by the supervisor's queue, or one by one by a dispatch of the factory workflow with the issue number or \`factory run <n>\`." | issue_comment
}

split_pr_body() { # split_pr_body <contract files>
  cat <<EOF
Specification and contract of #$ISSUE, which spans the components $(jq -r '.components | map("`" + . + "`") | join(", ")' "$STATE"). Merged before any code, so that each component is built against the same contract, in its own sub-issue.

- Functional specification: $(functional_files | tr '\n' ' ')
- Technical specification: $(technical_files | tr '\n' ' ')
- Contract: $1
- Test cases: \`$CHANGE_DIR/testcases.md\`

Part of #$ISSUE

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
}

component_issue_body() { # component_issue_body <component> <split pr>
  local marker
  marker=$(jq -cn --arg c "$1" --argjson p "$ISSUE" --arg k "$(state_get contract)" --arg ch "$CHANGE_DIR" \
    '{component: $c, parent: $p, contract: $k, change: $ch}')
  cat <<EOF
$COMPONENT_MARKER$marker -->
Part of #$ISSUE

Build the part of #$ISSUE that belongs to the component \`$1\` (root \`$(component_root "$1")\`), against the contract fixed in PR #$2.

- Contract: \`$(state_get contract)\`. Build exactly what it says. When it is wrong or incomplete, the run stops and reports it: it is never changed on one side only.
- Functional specification: $(functional_files | tr '\n' ' ')
- Technical specification: $(technical_files | tr '\n' ' ')
- Test cases of the whole change: \`$CHANGE_DIR/testcases.md\`. This component's test cases cover its part of them, plus contract tests derived from the contract's examples: as a provider it answers them, as a consumer it produces and parses them.

_Opened by the agent factory when it split #$ISSUE by component. The other components' sub-issues do not block this one._
EOF
}

# handle_blocked <stage> <who> <what it resumes with>: acts on $CHANGE_DIR/blocked.md, which an agent writes when it
# cannot finish for a reason outside this change. The first line names the category:
#   dependency   a package or third-party files from outside the repository: stops for the owner; an environment
#                report about a download is one (DOWNLOAD_PATTERN), since no agent has network;
#   conflict     (implement only) a requirement contradicts a project rule: the specifications are put back as they
#                were when the stage started (restore_specifications), and the run stops for the owner;
#   feature-path a verify step the verifier's tools cannot run: stops for the owner to change the feature path;
#   issue        code of another issue that is not on the base branch yet (the report names it, #n): waits for
#                that issue to be closed, then the supervisor resumes this one; when it is closed already, the
#                stage runs again on the merged base branch;
#   base-branch  tests outside this change fail: the base check runs (base_suite: the suite on the base branch);
#                failing there too, a base-bug issue is opened and waited for; passing, the stage runs again with
#                that verdict;
#   environment  a problem of the runner: the base check runs too; failing there, the issue waits for a base bug
#                as for base-branch; passing, or when the check cannot run, a blocked-env stop;
#   anything else: a blocked-env stop, which the supervisor repairs.
# Returns only when the stage should run again, with the feedback for its agent in BLOCKED_FEEDBACK.
BLOCKED_FEEDBACK=""
# restore_specifications: the specification files the agent changed or deleted since the implement stage started
# (implement_start in gates.sh), put back as they were then; files it added are kept. Only the owner removes or
# changes a requirement.
restore_specifications() {
  local ref f
  ref=$(implement_start)
  [ -n "$ref" ] || return 0
  for f in $(git diff --name-only "$ref" -- "$SPEC_DIR"); do
    ! git cat-file -e "$ref:$f" 2>/dev/null || git checkout -q "$ref" -- "$f"
  done
}
DOWNLOAD_PATTERN='download|no network|offline|internet access|package registry|\b(npm (pack|install|i)|pip (download|install)|cargo (add|fetch)|go get|git clone)\b'
handle_blocked() {
  local stage=$1 who=$2 resumes=$3 blocked out rc waits state
  blocked=$(cat "$CHANGE_DIR/blocked.md")
  rm -f "$CHANGE_DIR/blocked.md"
  # Agents have no network: an environment report about a download asks for a dependency, which only the owner can
  # add. A repair, offline too, would fail the same way.
  if grep -qiE '^Category:[[:space:]]*environment' <<<"$blocked" && grep -qiE "$DOWNLOAD_PATTERN" <<<"$blocked"; then
    log "$stage stage: the environment report is about a download, so it is a dependency"
    blocked=$(sed -E '0,/^Category:[[:space:]]*environment/I s//Category: dependency (reported as environment: a download)/' <<<"$blocked")
  fi
  if grep -qiE '^Category:[[:space:]]*dependency' <<<"$blocked"; then
    stop_for_user needs-human dependency "${who^} needs something from outside the repository: a package or third-party files, which only the owner adds (agents have no network, and dependency manifests are the owner's):

$blocked

Add it on \`$FACTORY_BASE_BRANCH\` (or say in a comment how to do without it), then answer here: the run resumes at \`$stage\` with $resumes."
  fi
  if [ "$stage" = implement ] && grep -qiE '^Category:[[:space:]]*conflict' <<<"$blocked"; then
    restore_specifications
    stop_for_user needs-input conflict "${who^} reports that a requirement of the change contradicts a project rule. Only the owner can change one or the other:

$blocked

Change the requirement or the rule on \`$FACTORY_BASE_BRANCH\`, then answer here: the run resumes at \`$stage\`."
  fi
  if grep -qiE '^Category:[[:space:]]*contract' <<<"$blocked"; then
    local parent
    parent=$(state_get split_parent)
    [ -z "$parent" ] || printf '%s\n%s\n\n%s\n' "$FACTORY_MARKER" "The component \`$COMPONENT\` (#$ISSUE) finds the contract \`$CONTRACT_FILE\` wrong or incomplete:" "$blocked" |
      gh issue comment "$parent" --body-file - >/dev/null 2>&1 || true
    stop_for_user needs-input contract "${who^} finds the contract \`${CONTRACT_FILE:-?}\` wrong or incomplete. A component never changes it on its own: every side must see the same change.

$blocked

Fix the contract on \`$FACTORY_BASE_BRANCH\`${parent:+ (it belongs to #$parent, whose other components must follow it)}, then answer here: the run resumes at \`$stage\`."
  fi
  if grep -qiE '^Category:[[:space:]]*feature-path' <<<"$blocked"; then
    stop_for_user needs-input feature-path "${who^} reports that the feature path asks for steps the verify stage cannot run, which no code change fixes:

$blocked

Edit \`$CHANGE_DIR/feature-path.md\` on the branch \`$BRANCH\` so every step can be driven on the running system, or say in a comment which steps to skip; then answer here: the run resumes at \`$stage\`."
  fi
  if grep -qiE '^Category:[[:space:]]*issue' <<<"$blocked"; then
    waits=$(grep -oE '#[0-9]+' <<<"$blocked" | tr -d '#' | grep -vx "$ISSUE" | head -1 || true)
    if [ -n "$waits" ]; then
      state=$(gh issue view "$waits" --json state -q .state 2>/dev/null || true)
      if [ "$state" = CLOSED ]; then
        sync_base
        BLOCKED_FEEDBACK="The previous attempt reported that this change needs #$waits, which is closed: its change is on \`$FACTORY_BASE_BRANCH\`, merged into this branch now. Build on it. That report:
$blocked"
        log "$stage stage: #$waits is closed; running again on the merged base branch"
        return 0
      fi
      stop_for_user waiting waiting-issue "${who^} needs the change of #$waits, which is not on \`$FACTORY_BASE_BRANCH\` yet:

$blocked

The run resumes at \`$stage\` once #$waits is closed (its pull request merged)." "{\"waiting_on\": $waits}"
    fi
  fi
  if grep -qiE '^Category:[[:space:]]*base-branch' <<<"$blocked"; then
    rc=0; out=$(base_suite 2>&1) || rc=$?
    case $rc in
      0) log "$stage stage: the suite passes on $FACTORY_BASE_BRANCH, so the reported failures come from this change"
         BLOCKED_FEEDBACK="The previous attempt wrote blocked.md about tests failing outside this change, but the whole suite passes on \`$FACTORY_BASE_BRANCH\`: this change causes those failures. Fix them and do not report them as a base-branch problem again. That report:
$blocked"
         return 0 ;;
      1) wait_for_base_fix "$blocked" "$out" ;;
      *) die "could not prepare a worktree of $FACTORY_BASE_BRANCH to check the report: $(tail -5 <<<"$out")" ;;
    esac
  fi
  if grep -qiE '^Category:[[:space:]]*environment' <<<"$blocked"; then
    log "$stage stage: checking $FACTORY_BASE_BRANCH for an environment report"
    rc=0; out=$(base_suite 2>&1) || rc=$?
    case $rc in
      0) log "$stage stage: the suite passes on $FACTORY_BASE_BRANCH, so the environment report goes to repair" ;;
      1) wait_for_base_fix "$blocked" "$out" ;;
      *) log "$stage stage: the base check could not run: $(tail -5 <<<"$out")" ;;
    esac
  fi
  stop_for_user blocked blocked-env "${who^} cannot finish for a reason outside this change:

$blocked

Fix it on the runner and run the factory again, or let the supervisor retry: it resumes at \`$stage\` with $resumes."
}

stage_tests() {
  prepare_tests
  run_stage tests code gate_red
  rm -f "$CHANGE_DIR/test-problem.md" "$CHANGE_DIR/test-findings.md" # answered by this stage
  advance "test: failing tests for #$ISSUE (TDD red)"
}

# resolve_conflicts any|no-tests: after a merge of the base branch that stopped on conflicts, a merge agent
# resolves them, with Edit on exactly the conflicted files. In no-tests mode (after the TDD red commit, where the
# merge commit becomes the test reference) the conflicted locked files are never given to the agent: each is
# merged keeping both sides when both only added lines (mergeboth.sh), and the merge stops for the owner when a
# side changed existing test lines (MERGE_STOP_FILES). Fails, leaving the merge to abort, when the merge failed
# for another reason, when a conflicted file is sensitive, or when conflict markers remain. The resolved files are
# staged; the gates that follow check the result as usual. Sets AGENT_FILES (the files given to the merge agent) and,
# where it fails on a conflict the factory may not resolve, MERGE_STOP_KIND (sensitive, locked, markers) and
# MERGE_STOP_NAMES (those files).
resolve_conflicts() {
  local files f locked="" others=""
  MERGE_STOP_FILES="" BOTH_FILES="" AGENT_FILES="" MERGE_STOP_KIND="" MERGE_STOP_NAMES=""
  git rev-parse -q --verify MERGE_HEAD >/dev/null || return 1
  files=$(git diff --name-only --diff-filter=U | sort)
  [ -n "$files" ] || return 1
  for f in $files; do
    if is_sensitive "$f"; then
      log "merge conflict in sensitive file $f, left to the owner"
      MERGE_STOP_KIND=sensitive MERGE_STOP_NAMES=$f
      return 1
    fi
  done
  if [ "$1" = no-tests ]; then
    for f in $files; do
      if is_locked_path "$f"; then locked+="$f"$'\n'; else others+="$f"$'\n'; fi
    done
    # shellcheck disable=SC2086
    if [ -n "$locked" ] && ! keep_both_locked $locked; then
      log "merge conflict in locked test files where a side changed existing test lines, left to the owner: $MERGE_STOP_FILES"
      [ -n "$MERGE_STOP_FILES" ] || MERGE_STOP_FILES=$(tr '\n' ' ' <<<"${locked%$'\n'}")
      MERGE_STOP_KIND=locked MERGE_STOP_NAMES=$MERGE_STOP_FILES
      return 1
    fi
    files=${others%$'\n'}
  fi
  if [ -n "$files" ]; then
    MERGE_FILES=$(tr '\n' ' ' <<<"$files")
    AGENT_FILES=${MERGE_FILES% }
    log "merge conflict in: $MERGE_FILES; the merge agent resolves it"
    local record=""
    [ "${MERGE_RECORD:-}" != 1 ] || record="
- Write your account to $CHANGE_DIR/merge-resolution.md"
    run_agent merge merge "- Merging origin/$FACTORY_BASE_BRANCH into $BRANCH stopped on conflicts in: $MERGE_FILES$record"
    # shellcheck disable=SC2086
    if git grep -n -E '^(<<<<<<<|=======$|>>>>>>>)' -- $files >&2; then
      log "conflict markers remain after the merge agent"
      # shellcheck disable=SC2086
      MERGE_STOP_KIND=markers MERGE_STOP_NAMES=$(git grep -l -E '^(<<<<<<<|=======$|>>>>>>>)' -- $files | tr '\n' ' ')
      MERGE_STOP_NAMES=${MERGE_STOP_NAMES% }
      return 1
    fi
    # shellcheck disable=SC2086
    git add -- $files
  fi
  [ -z "$BOTH_FILES" ] || progress_note "merged keeping both sides: $(backticked "$BOTH_FILES")"
}

merge_conflict_stop() { # merge_conflict_stop <when> <merge output>
  local why="failed, and the merge agent could not resolve it:"
  git merge --abort >/dev/null 2>&1 || true
  [ -z "${MERGE_STOP_FILES:-}" ] ||
    why="stopped on a conflict in the locked test files $(backticked "$MERGE_STOP_FILES"): a side changed existing test lines, so the owner decides."
  stop_for_user needs-human merge-conflict "Merging \`$FACTORY_BASE_BRANCH\` into \`$BRANCH\` $1 $why
\`\`\`
$(tail -30 <<<"$2")
\`\`\`
Resolve it on the branch and run the factory again."
}

# The red gate needs the code without this change. Bring in the base branch, so the tests are written
# against current code (including test fixes made there), and drop any implementation left on the branch:
# a test problem sends the change back here after the developer has written code, and with that code
# the new tests would pass and the red gate could never succeed. The tests stage writes its stubs anew.
prepare_tests() {
  local out p
  if ! out=$(git merge --no-edit "origin/$FACTORY_BASE_BRANCH" 2>&1) && ! { resolve_conflicts any && git commit -q --no-edit; }; then
    merge_conflict_stop "before writing the tests" "$out"
  fi
  for p in $(production_paths); do
    if git cat-file -e "origin/$FACTORY_BASE_BRANCH:$p" 2>/dev/null; then
      git checkout -q "origin/$FACTORY_BASE_BRANCH" -- "$p"
    else
      git rm -q -f --ignore-unmatch -- "$p"; rm -f -- "$p"
    fi
    log "tests stage: $p reset to $FACTORY_BASE_BRANCH"
  done
}

# The developer may not add or change test files, not even throw-away ones. The factory restores every test
# file to the test reference commit, so such a file never fails the green gate or reaches a commit.
discard_test_edits() {
  local commit f
  commit=$(test_ref)
  [ -n "$commit" ] || return 0
  for f in $({ git diff --name-only "$commit" --; git ls-files -o --exclude-standard; } | grep -E "$FACTORY_TEST_FILE_PATTERN" | sort -u); do
    if git cat-file -e "$commit:$f" 2>/dev/null; then
      git checkout -q "$commit" -- "$f"
    else
      git rm -q -f --ignore-unmatch -- "$f"; rm -f -- "$f"
    fi
    log "implement stage: $f restored to the test reference commit"
  done
}

# Each implementation round starts by merging the base branch, so fixes made there reach the change. After the
# TDD red commit, test files may change only through this merge: its commit becomes the test reference
# (test_ref in gates.sh) and tests.lock is computed again from it.
sync_base() {
  local out
  ! git merge-base --is-ancestor "origin/$FACTORY_BASE_BRANCH" HEAD || return 0
  if [ -n "$(git status --porcelain)" ]; then # test files just restored by discard_test_edits
    git add -A
    git commit -q -m "chore(factory): restore test files before merging $FACTORY_BASE_BRANCH" -m "Refs: #$ISSUE"
  fi
  if ! out=$(git merge --no-ff --no-commit "origin/$FACTORY_BASE_BRANCH" 2>&1) && ! resolve_conflicts no-tests; then
    merge_conflict_stop "before the implementation" "$out"
  fi
  commit_base_merge
  log "implement stage: merged $FACTORY_BASE_BRANCH; test files now refer to $(git rev-parse --short HEAD)"
}

# commit_base_merge: commits a merge of the base branch after the TDD red commit, tests.lock computed again; its
# subject makes it the test reference (test_ref in gates.sh).
commit_base_merge() {
  if [ -s "$CHANGE_DIR/tests.lock" ]; then relock_tests; git add "$CHANGE_DIR/tests.lock"; fi
  git commit -q -m "chore(factory): merge $FACTORY_BASE_BRANCH into #$ISSUE (tests relocked)" -m "Refs: #$ISSUE"
}

# base_suite: the base check, the suite on the base branch in a separate worktree. It checks a report that tests
# outside this change already fail there (base-branch), or that the runner is broken (environment). The suite is
# the bound component's; with components declared and none bound yet, every component's in declaration order;
# without components, the whole suite. Prints the output. Exit status 1 when a suite fails, 2 when the worktree
# or a setup cannot be prepared.
base_suite() {
  local dir rc=0 c crc
  dir=$(mktemp -d)
  git worktree add -q --detach "$dir" "origin/$FACTORY_BASE_BRANCH" || return 2
  if components_declared && [ -z "${COMPONENT:-}" ]; then
    for c in $(component_names); do
      crc=0
      (cd "$dir" && activate_component "$c" && suite_in_worktree) || crc=$?
      if [ "$crc" = 2 ]; then rc=2; elif [ "$crc" != 0 ] && [ "$rc" = 0 ]; then rc=1; fi
    done
  else
    (cd "$dir" && suite_in_worktree) || rc=$?
  fi
  git worktree remove --force "$dir" >/dev/null 2>&1 || rm -rf "$dir"
  return $rc
}

suite_in_worktree() { # the project's setup, then its suite, in the current directory: 0 passes, 1 fails, 2 setup fails
  project_setup >/dev/null 2>&1 || return 2
  run_all_tests || return 1
}

BASE_BUG_LABEL="base-bug" # no factory: prefix, which set_stage_label replaces on the bug's own issue

# wait_for_base_fix <developer report> <base suite output>
# A confirmed bug on the base branch blocks this change: open an issue for the factory to fix it on the base
# branch, then stop until that issue is closed; the supervisor resumes this one then. Base bugs are fixed one
# at a time: while a base-bug issue is open, other blocked changes wait for it instead of opening a duplicate.
# A new base bug is the work of an AI request with priority:must, opened first so the bug's body can name it. An AI
# request left empty by a base bug whose creation failed is reused (retitled), never opened twice.
wait_for_base_fix() {
  local bug url ai title reused=""
  bug=$(gh issue list --state open --label "$BASE_BUG_LABEL" --json number -q 'map(.number) | min // empty')
  if [ -z "$bug" ]; then
    title="Tests fail on $FACTORY_BASE_BRANCH (blocks #$ISSUE)"
    ai=$(find_empty_base_ai_request)
    if [ -n "$ai" ]; then
      reused=$title
    else
      ai=$(open_ai_request must "a base bug blocks #$ISSUE in the factory" \
        "the whole test suite fails on \`$FACTORY_BASE_BRANCH\`, which blocks #$ISSUE; its work is the base bug that fixes it" "$title") ||
        die "could not open the AI request for the base bug: $ai"
      ai=${ai##*/}
    fi
    gh label create "$BASE_BUG_LABEL" --color D93F0B --description "Tests fail on the base branch; blocks agent factory runs" --force >/dev/null 2>&1 || true
    ensure_type_label "$TYPE_TECHNICAL"
    url=$(gh issue create --title "$title" --label "$BASE_BUG_LABEL" --label "$TYPE_TECHNICAL" --body "$(base_bug_body "$1" "$2")

Part of #$ai.") || die "could not open the base-bug issue: $url"
    bug=${url##*/}
    # Name and link the bug right after its creation, before any other write that can fail or stop the run
    # (FR-AIREQ-020): a rerun finds the open base bug and never comes back here to link it.
    finish_ai_request "$ai" "$bug" "$reused"
  fi
  stop_for_user waiting base-bug "The developer reports tests that fail outside this change, and the factory confirmed that the whole suite fails on \`$FACTORY_BASE_BRANCH\` too ($(git rev-parse --short "origin/$FACTORY_BASE_BRANCH")). The fix goes to \`$FACTORY_BASE_BRANCH\` first, in #$bug.

Output on \`$FACTORY_BASE_BRANCH\`:
~~~
$(gate_log <<<"$2" | tail -30)
~~~" "{\"waiting_on\": $bug}"
}

base_bug_body() { # base_bug_body <developer report> <base suite output>
  cat <<EOF
The whole test suite must pass on \`$FACTORY_BASE_BRANCH\`, and today it fails. This blocks the agent factory on #$ISSUE: its developer reported the failures and the factory reproduced them on \`$FACTORY_BASE_BRANCH\` at $(git rev-parse --short "origin/$FACTORY_BASE_BRANCH").

Fix the code or the tests on \`$FACTORY_BASE_BRANCH\` so that the whole suite passes ($FACTORY_TEST_HINT), keeping the behaviour that the functional specifications define.

## Output on $FACTORY_BASE_BRANCH

~~~
$(gate_log <<<"$2" | tail -80)
~~~

## Report of the developer of #$ISSUE

$1

_Opened by the agent factory. When this issue is closed, the supervisor resumes #$ISSUE._
EOF
}

stage_implement() {
  local attempt feedback="" out blocked rc returns refused
  discard_test_edits
  sync_base
  # The specifications as the stage starts, owner's commits after the TDD red commit included: the green gate keeps
  # their requirements (requirements_kept) and a conflict stop puts them back (restore_specifications).
  IMPLEMENT_START=$(git rev-parse HEAD)
  [ ! -s "$CHANGE_DIR/blocking.md" ] || feedback="Fix the blocking findings in $CHANGE_DIR/blocking.md."
  # The tests stage reset the code (new tests after a test problem or review findings): point at what was built.
  local earlier
  earlier=$(git log -1 --format=%h --grep="^feat: implement #$ISSUE " HEAD 2>/dev/null || true)
  if [ -n "$earlier" ] && ! git merge-base --is-ancestor "$earlier" "$(test_ref)" 2>/dev/null; then earlier=""; fi
  if [ -n "$earlier" ] && [ -n "$(git diff --name-only "$earlier" HEAD -- . ":(exclude)$FACTORY_DOCS" | grep -Ev "$FACTORY_TEST_FILE_PATTERN" || true)" ]; then
    feedback+="
- An earlier implementation of this change is in commit $earlier: the tests stage reset the code to write new tests. Start from it (\`git show $earlier\`)."
  fi
  for attempt in $(seq 1 "$MAX_ATTEMPTS"); do
    [ "$attempt" = 1 ] || group_open implement "$attempt" # the main loop opened attempt 1
    discard_test_edits
    run_agent implement code "- Attempt $attempt of $MAX_ATTEMPTS
$feedback"
    discard_test_edits
    if [ -s "$CHANGE_DIR/blocked.md" ]; then
      handle_blocked implement "the developer" "the same tests"
      feedback=$BLOCKED_FEEDBACK
      [ ! -s "$CHANGE_DIR/blocking.md" ] || feedback+="
Also fix the blocking findings in $CHANGE_DIR/blocking.md."
      continue
    fi
    if [ -s "$CHANGE_DIR/test-problem.md" ]; then
      # A locked test is wrong: back to the test stage. The test author, an independent agent, checks the
      # report against the specifications. The first time per issue without asking, then once the owner answers.
      rm -f "$CHANGE_DIR/tests.lock"
      returns=$(state_get test_problem_returns)
      if [ "${returns:-0}" -lt 1 ]; then
        state_set test_problem_returns $(( ${returns:-0} + 1 ))
        printf '%s\n\n%s\n\n_%s_\n' "The developer reports a problem in the locked tests:" "$(cat "$CHANGE_DIR/test-problem.md")" \
          "Agent factory: back to the \`tests\` stage without asking, once per issue. The test author checks the report against the specifications." | issue_comment
        goto_stage tests "chore(factory): locked tests reported wrong, back to the tests stage" test-problem
        return
      fi
      stop_back tests test-problem
      stop_for_user needs-input test-problem "The developer reports a problem in the locked tests, again:

$(cat "$CHANGE_DIR/test-problem.md")

The next run rewrites the tests (stage \`tests\`)."
    fi
    if out=$(run_gate gate_green 2>&1); then
      rm -f "$CHANGE_DIR/blocking.md"
      advance "feat: implement #$ISSUE (round $(state_get round))"
      return
    fi
    gate_log <<<"$out" | tail -60 >"$LOG_DIR/green-gate.txt"
    feedback="The previous attempt failed the green gate (locked tests unchanged, the whole suite, no requirement removed). Its output:
\`\`\`
$(cat "$LOG_DIR/green-gate.txt")
\`\`\`
"
    refused=$(refused_calls implement)
    [ -z "$refused" ] || feedback+="These tool calls of the previous attempt were refused by its permissions; use the commands and paths your stage is allowed (run context), with paths relative to the repository root:
\`\`\`
$refused
\`\`\`
"
    [ ! -s "$CHANGE_DIR/blocking.md" ] || feedback+="Also fix the blocking findings in $CHANGE_DIR/blocking.md."
  done
  PROGRESS_DETAIL=$(tail -30 "$LOG_DIR/green-gate.txt")
  stop_for_user needs-input gate "The implementation did not pass the tests after $MAX_ATTEMPTS attempts. Last gate output:
\`\`\`
$(cat "$LOG_DIR/green-gate.txt")
\`\`\`
If a locked test is wrong, say how it should change." '{"gate": "gate_green"}'
}

# start_system: project_start in the background, without credentials, in its own process group (job control), and
# wait until project_ready says it serves. project_start may keep running (a server in the foreground) or return
# once the system runs elsewhere (docker compose up -d); then project_ready decides, and project_stop stops it.
# Without project_ready, the system is taken as up when project_start is still running after a few seconds.
SYSTEM_PID=""
start_system() {
  local ready=0 rc
  set -m
  ( unset -v GH_TOKEN GITHUB_TOKEN FACTORY_GH_TOKEN CLAUDE_CODE_OAUTH_TOKEN ANTHROPIC_API_KEY DEV_TOKEN
    project_start ) >"$LOG_DIR/system.log" 2>&1 &
  SYSTEM_PID=$!
  set +m
  for _ in $(seq 1 "${FACTORY_VERIFY_WAIT:-60}"); do
    if declare -F project_ready >/dev/null; then
      if project_ready >/dev/null 2>&1; then ready=1; break; fi
      if ! kill -0 "$SYSTEM_PID" 2>/dev/null; then
        rc=0; wait "$SYSTEM_PID" || rc=$?
        [ "$rc" = 0 ] || break # project_start failed; a start that returned 0 may have started the system elsewhere
      fi
    else
      sleep 3
      kill -0 "$SYSTEM_PID" 2>/dev/null && ready=1
      break
    fi
    sleep 2
  done
  [ $ready = 1 ] && return 0
  stop_system
  stop_for_user blocked blocked-env "The system did not start for the verify stage (project_start / project_ready in .factory/config.sh). Last lines of its log:
\`\`\`
$(tail -30 "$LOG_DIR/system.log")
\`\`\`"
}

stop_system() {
  if declare -F project_stop >/dev/null; then
    ( unset -v GH_TOKEN GITHUB_TOKEN FACTORY_GH_TOKEN CLAUDE_CODE_OAUTH_TOKEN ANTHROPIC_API_KEY DEV_TOKEN
      project_stop ) >>"$LOG_DIR/system.log" 2>&1 || log "project_stop failed (see $LOG_DIR/system.log)"
  fi
  [ -z "$SYSTEM_PID" ] || kill -- -"$SYSTEM_PID" 2>/dev/null || kill "$SYSTEM_PID" 2>/dev/null || true
  SYSTEM_PID=""
}

# Verify: the system really runs, and an agent drives the change's feature path through its primary surface
# (the UI, the CLI, the API). It catches what tests with mocks cannot: the tiers that never met.
stage_verify() {
  local returns
  if [ -s "$CHANGE_DIR/no-feature-path.md" ]; then
    log "verify: skipped ($CHANGE_DIR/no-feature-path.md)"
    advance "chore(factory): no feature path for #$ISSUE"
    return
  fi
  rm -f "$CHANGE_DIR/verify.json"
  start_system
  run_agent verify verify "- System under test: ${FACTORY_VERIFY_URL:-started by project_start; see the stack description}
- System log (its output since it started): $LOG_DIR/system.log
- Feature path: $CHANGE_DIR/feature-path.md
- Write your report to $CHANGE_DIR/verify.json"
  stop_system
  json_from_log verify "$CHANGE_DIR/verify.json"
  if run_gate gate_verify >"$LOG_DIR/verify-gate.txt" 2>&1; then
    advance "test(verify): feature path passes for #$ISSUE"
    return
  fi
  jq -e . "$CHANGE_DIR/verify.json" >/dev/null 2>&1 || gate_failed gate_verify "$(cat "$LOG_DIR/verify-gate.txt")"
  # Steps the verifier's tools cannot run are a problem of the feature path, not of the code: implementation could
  # not change them, so they go to the owner. Real failures, when there are any too, go back to implementation first.
  if ! jq -e 'any(.steps[]; .status != "pass" and .status != "not-runnable") or any(.findings[]; .blocking)' "$CHANGE_DIR/verify.json" >/dev/null; then
    stop_for_user needs-input feature-path "The feature path asks for steps the verify stage cannot run with its tools (FACTORY_VERIFY_COMMANDS, the system started once by project_start). The code is not what has to change: the feature path is.

$(jq -r '.steps[] | select(.status == "not-runnable") | "- \(.step): \(.observed // "")"' "$CHANGE_DIR/verify.json")

Edit \`$CHANGE_DIR/feature-path.md\` on the branch \`$BRANCH\` so every step can be driven on the running system (behaviour that needs a restart, another configuration or time passing belongs to the automated tests), or say in a comment which steps to skip. The run resumes at \`verify\`."
  fi
  jq -r '"# Blocking findings of the verify stage\n" +
    ([.steps[] | select(.status != "pass" and .status != "not-runnable") | "\n## Step failed: \(.step)\n\n\(.observed // "")\n"] | join("")) +
    ([.findings[] | select(.blocking) | "\n## Finding\n\n\(.body)\n"] | join(""))' "$CHANGE_DIR/verify.json" >"$CHANGE_DIR/blocking.md"
  returns=$(state_get verify_returns)
  if [ "${returns:-0}" -ge "$MAX_VERIFY" ]; then
    stop_back implement verify # verify waits for the owner (⏸); the resumed run starts the new section
    stop_for_user needs-input verify "The feature path still fails after $MAX_VERIFY returns to implementation:

$(cat "$CHANGE_DIR/blocking.md")

Answer with how to proceed; the next run returns to implementation with these findings."
  fi
  state_set verify_returns $(( ${returns:-0} + 1 ))
  goto_stage implement "chore(factory): feature path fails, back to implementation (#$ISSUE)" verify
}

stage_pr() {
  [ "${FACTORY_PUSH:-1}" = 1 ] || { checkpoint "chore(factory): ready for pull request"; log "--no-push: stopping before the pull request"; exit 0; }
  checkpoint "chore(factory): open pull request"
  local pr title
  pr=$(gh pr list --head "$BRANCH" --state open --json number -q '.[0].number')
  if [ -z "$pr" ]; then
    title="ai-dev #$ISSUE: $(gh issue view "$ISSUE" --json title -q .title)"
    pr=$(gh pr create --base "$FACTORY_BASE_BRANCH" --head "$BRANCH" --title "$title" --body "$(pr_body)" | grep -oE '[0-9]+$')
  fi
  state_set pr "$pr"
  advance "chore(factory): pull request #$pr"
}

pr_body() {
  local door oneway areas
  oneway=$(one_way_changes)
  if [ -n "$oneway" ]; then door="one-way: a human merges it ($(tr '\n' ' ' <<<"$oneway"))"; else door="two-way"; fi
  areas=$(changed_paths | grep -Ev "^$CHANGES_DIR/" | awk -F/ '{print (NF > 1 ? $1 "/" : $1)}' | sort -u | tr '\n' ' ')
  cat <<EOF
Implements #$ISSUE through the agent factory (\`.factory/core/bin/factory.sh\`).

## Evidence

- Functional specification: $(functional_files | tr '\n' ' ')
- Test cases: \`$CHANGE_DIR/testcases.md\`; tests written first and locked: \`$CHANGE_DIR/tests.lock\`
- Gates passed: functional spec, FR→TC coverage, TDD red, TDD green (whole suite)$(verify_enabled && [ -s "$CHANGE_DIR/verify.json" ] && echo ", feature path driven on the running system (\`$CHANGE_DIR/verify.json\`)")

## Merge danger

- **Door:** $door
- **Blast radius:** $areas

Closes #$ISSUE

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
}

# Review on two independent axes, in parallel: spec (does it do what was asked?) and standards (is it written
# the way this repository writes code?). Separate agents, so one axis cannot mask the other.
stage_review() {
  local pr round review a pids=()
  pr=$(state_get pr); round=$(( $(state_get round) + 1 ))
  review="$CHANGE_DIR/review-r$round.json"
  # From the second round on, the reviewers read what changed since the last review: the rest was reviewed already,
  # and reading the whole pull request again costs a full review per round and raises the same findings again.
  local last
  last=$(state_get reviewed_head)
  { [ -n "$last" ] && git cat-file -e "$last^{commit}" 2>/dev/null; } || last=""
  review_context() { # review_context <axis> [note]
    printf '%s\n' "- Pull request: #$pr, head $(git rev-parse HEAD)" "- Diff: git diff origin/$FACTORY_BASE_BRANCH...HEAD" \
      "- Write your findings to $CHANGE_DIR/review-r$round-$1.json"
    [ -z "$last" ] || printf '%s\n' "- Review round $round. Round $((round - 1)) reviewed the pull request up to $last; its findings and their triage are in $CHANGE_DIR/review-r$((round - 1)).json and triage-r$((round - 1)).json. Review the changes since then (git diff $last HEAD, leaving out what a merge of $FACTORY_BASE_BRANCH brought): whether they fix the blocking findings, and what they break or add. Read the rest of the diff only as context: do not report again what round $((round - 1)) found or let pass."
    [ -z "${2:-}" ] || printf '%s\n' "$2"
  }
  for a in spec standards; do
    run_agent "review-$a" review "$(review_context "$a")" &
    pids+=($!)
  done
  local failed=0
  for a in "${pids[@]}"; do wait "$a" || failed=1; done
  if [ $failed = 1 ]; then
    die_if_usage_limit review-spec review-standards
    die_if_agent_limit review-spec review-standards
    die "a review agent failed (logs in $LOG_DIR: review-spec.log, review-standards.log)"
  fi
  local attempt
  for a in spec standards; do
    json_from_log "review-$a" "$CHANGE_DIR/review-r$round-$a.json"
    # A reviewer that left no array (its write refused, an answer without the JSON block) runs again, alone.
    for attempt in $(seq 2 "$STAGE_ATTEMPTS"); do
      ! jq -e 'type == "array"' "$CHANGE_DIR/review-r$round-$a.json" >/dev/null 2>&1 || break
      log "review-$a wrote no JSON array: attempt $attempt of $STAGE_ATTEMPTS"
      cp "$LOG_DIR/review-$a.log" "$LOG_DIR/review-$a.attempt$((attempt - 1)).log" 2>/dev/null || true
      rm -f "$CHANGE_DIR/review-r$round-$a.json"
      run_agent "review-$a" review "$(review_context "$a" "- Attempt $attempt of $STAGE_ATTEMPTS: the previous attempt left no JSON array in that file. Write it with the Write tool; if the write is refused, end your answer with the findings in a \`\`\`json block.")"
      json_from_log "review-$a" "$CHANGE_DIR/review-r$round-$a.json"
    done
    jq -e 'type == "array"' "$CHANGE_DIR/review-r$round-$a.json" >/dev/null 2>&1 || die "review-$a did not write a JSON array"
    jq --arg a "$a" 'map(. + {axis: $a})' "$CHANGE_DIR/review-r$round-$a.json" >"$CHANGE_DIR/review-r$round-$a.json.tmp"
    mv "$CHANGE_DIR/review-r$round-$a.json.tmp" "$CHANGE_DIR/review-r$round-$a.json"
  done
  merge_reviews "$round" "$review" "$CHANGE_DIR/review-r$round-spec.json" "$CHANGE_DIR/review-r$round-standards.json"
  rm -f "$CHANGE_DIR/review-r$round-spec.json" "$CHANGE_DIR/review-r$round-standards.json"
  post_review "$pr" "$review" "$round"
  state_set round "$round"
  state_set reviewed_head "$(git rev-parse HEAD)"
  advance "chore(factory): review round $round of #$pr"
}

post_review() { # one inline GitHub review; falls back to a plain comment when a line is outside the diff
  local pr=$1 review=$2 round=$3 payload
  [ "$(jq length "$review")" -gt 0 ] || { gh pr comment "$pr" --body "Review round $round: no findings on either axis." >/dev/null; return; }
  payload=$(jq --arg sha "$(git rev-parse HEAD)" '{commit_id: $sha, event: "COMMENT",
    body: "Agent factory review: \([.[] | select(.axis == "spec")] | length) spec and \([.[] | select(.axis == "standards")] | length) standards finding(s).",
    comments: [.[] | {path: .file, line: .line, side: "RIGHT", body: "**\(.id)** [\(.axis)/\(.category)] \(.body)"}]}' "$review")
  gh api "repos/$REPO/pulls/$pr/reviews" --method POST --input - <<<"$payload" >/dev/null 2>&1 ||
    jq -r '"Agent factory review:\n" + ([.[] | "- **\(.id)** [\(.axis)/\(.category)] `\(.file):\(.line)` \(.body)"] | join("\n"))' "$review" |
      gh pr comment "$pr" --body-file - >/dev/null
}

stage_triage() {
  local pr round review triage series_start
  pr=$(state_get pr); round=$(state_get round)
  review="$CHANGE_DIR/review-r$round.json"; triage="$CHANGE_DIR/triage-r$round.json"
  if [ "$(jq length "$review")" -eq 0 ]; then
    echo '[]' >"$triage"
  else
    local oos=""
    [ ! -s "$FACTORY_HOME/local/out-of-scope.md" ] || oos="- Kinds of finding this project rejected before: $FACTORY_HOME/local/out-of-scope.md"
    run_agent triage review "- Pull request: #$pr
- Review to triage: $review
$oos
- Write your decisions to $triage"
    json_from_log triage "$triage"
    validate_triage "$review" "$triage" || die "invalid triage in $triage (see above)"
  fi
  create_followups "$pr" "$triage"
  jq -r '"Triage of review round '"$round"':\n" + ([.[] | "- **\(.id)** \(if .blocking then "🚫 blocking" else (.followup // "none") end): \(.reason)"] | join("\n"))' "$triage" |
    gh pr comment "$pr" --body-file - >/dev/null

  if jq -e 'any(.[]; .blocking)' "$triage" >/dev/null; then
    # blocking.md for the developer, test-findings.md for the test author: test files are locked for the developer.
    findings_md() { # findings_md <code|tests> <title>
      jq -r --arg fix "$1" --arg title "$2" --slurpfile r "$review" '"# \($title) (round '"$round"')\n" +
        ([.[] | select(.blocking and ((.fix // "code") == $fix)) | .id as $id | ($r[0][] | select(.id == $id)) as $c |
          "\n## \($id) [\($c.axis)] `\($c.file):\($c.line)`\n\n\($c.body)\n\nTriage: \(.reason)\n"] | join(""))' "$triage" |
        sed 's/[[:space:]]*$//'
    }
    rm -f "$CHANGE_DIR/blocking.md" "$CHANGE_DIR/test-findings.md"
    if jq -e 'any(.[]; .blocking and (.fix // "code") == "code")' "$triage" >/dev/null; then
      findings_md code "Blocking review findings" >"$CHANGE_DIR/blocking.md"
    fi
    if jq -e 'any(.[]; .blocking and .fix == "tests")' "$triage" >/dev/null; then
      findings_md tests "Blocking review findings about the tests" >"$CHANGE_DIR/test-findings.md"
    fi
    # `round` counts every review and never resets (review ids R<round>-NN and file names stay unique);
    # `series_start` is the round at which the current series of MAX_ROUNDS rounds began.
    local series extra_series
    series_start=$(state_get series_start); series=$(( round - ${series_start:-0} ))
    if [ "$series" -ge "$MAX_ROUNDS" ]; then
      state_set series_start "$round"
      extra_series=$(state_get extra_series)
      if [ "${extra_series:-0}" -ge 1 ]; then
        stop_back implement triage
        stop_for_user needs-input max-rounds "After $series more review rounds, PR #$pr still has blocking findings:

$(cat "$CHANGE_DIR/blocking.md")

Answer with how to resolve them; the next run returns to implementation with $MAX_ROUNDS new review rounds."
      fi
      state_set extra_series $(( ${extra_series:-0} + 1 ))
      printf '%s\n' "After $series review rounds, PR #$pr still has blocking findings. _Agent factory: $MAX_ROUNDS more rounds start without asking, once per issue._" | issue_comment
    fi
    if [ -s "$CHANGE_DIR/test-findings.md" ]; then
      goto_stage tests "chore(factory): blocking findings about the tests return to the tests stage (round $round)" triage
    else
      goto_stage implement "chore(factory): blocking findings return to development (round $round)" triage
    fi
  else
    advance "chore(factory): triage round $round, nothing blocks"
  fi
}

# Non-blocking findings: an issue only when the triage named the concrete consequence of leaving it; a note in
# the change's followups.md otherwise. An issue of an open request is a sub-issue of the issue in development; one of
# no open request is the work of a new AI request, its priority from the triage's kind. followups.md also records
# the issues opened (and an AI request before its work), so resuming never duplicates one.
create_followups() {
  local pr=$1 triage=$2 file="$CHANGE_DIR/followups.md" id title body url section ai kind priority parent
  [ -f "$file" ] || printf '# Follow-ups of #%s\n\nNon-blocking review findings. Issues were opened only for those with a named consequence.\n' "$ISSUE" >"$file"
  # Lines of the files the factory writes never end with whitespace: a project's lint would fail on them.
  local prefix="" placed=""
  for id in $(jq -r '.[] | select((.blocking | not) and .followup != "none") | .id' "$triage"); do
    [[ "$id" =~ ^R[0-9]+-[0-9]+$ ]] || die "unsafe review id: $id"
    section=$(followup_section "$file" "$id")
    if [ -n "$section" ]; then # done by an earlier run, unless it opened the AI request and not its work
      grep -q '^AI request: ' <<<"$section" && ! grep -qE '^Issue( creation failed)?: ' <<<"$section" || continue
    fi
    # A title is never empty: the triage's, else the first line of its todo, else "Note".
    title=$(jq -r --arg id "$id" '.[] | select(.id == $id) | [(.title // ""), ((.todo // "") | split("\n")[])] |
      map(gsub("^[\\s#>*-]+|\\s+$"; "")) | map(select(length > 0)) | (first // "Note") | .[0:90] | sub("\\s+$"; "")' "$triage")
    body=$(jq -r --arg id "$id" '.[] | select(.id == $id) | .todo' "$triage" | sed 's/[[:space:]]*$//')
    if [ "$(jq -r --arg id "$id" '.[] | select(.id == $id) | .followup' "$triage")" = issue ]; then
      body+=$'\n\n'"**If left as is:** $(jq -r --arg id "$id" '.[] | select(.id == $id) | .consequence' "$triage" | sed 's/[[:space:]]*$//')"
      ensure_type_label "$TYPE_TECHNICAL"
      [ -n "$prefix" ] || prefix=$(origin_prefix "$ISSUE")
      [ -n "$placed" ] || { if in_open_request "$ISSUE"; then placed=request; else placed=ai; fi; }
      parent=$ISSUE ai=""
      if [ -n "$section" ]; then
        ai=$(sed -n 's/^AI request: //p' <<<"$section" | head -1)
        ai=${ai##*/}
        parent=$ai
      elif [ "$placed" = ai ]; then
        kind=$(jq -r --arg id "$id" '.[] | select(.id == $id) | .kind // "" | tostring' "$triage")
        priority=$(priority_for_kind "$kind")
        if ! ai=$(open_ai_request "$priority" "$(kind_rule "$kind" "$priority")" \
          "review finding $id on pull request #$pr of #$ISSUE, which belongs to no open request, asks for this work" "$prefix $title"); then
          printf '\n## %s %s\n\nIssue creation failed: could not open the AI request: %s\n\n%s\n' "$id" "$title" "$ai" "$body" >>"$file"
          log "could not open the AI request for $id: $ai"
          continue
        fi
        printf '\n## %s %s\n\nAI request: %s\n\n%s\n' "$id" "$title" "$ai" "$body" >>"$file"
        ai=${ai##*/}
        parent=$ai
      fi
      if url=$(gh issue create --title "$prefix $title" --label "$TYPE_TECHNICAL" --body "$body

Part of #$parent. From review finding $id on #$pr (\`$file\`)." 2>&1); then
        if [ -n "$ai" ]; then
          record_after_ai_request "$file" "$id" "Issue: $url"
          finish_ai_request "$ai" "${url##*/}"
        else
          printf '\n## %s %s\n\nIssue: %s\n\n%s\n' "$id" "$title" "$url" "$body" >>"$file"
          link_sub_issue "$ISSUE" "${url##*/}" || log "could not make ${url##*/} a sub-issue of #$ISSUE"
        fi
      else
        if [ -n "$ai" ]; then record_after_ai_request "$file" "$id" "Issue creation failed: $url"
        else printf '\n## %s %s\n\nIssue creation failed: %s\n\n%s\n' "$id" "$title" "$url" "$body" >>"$file"; fi
        log "could not create the issue for $id: $url"
      fi
    else
      printf '\n## %s %s\n\n%s\n' "$id" "$title" "$body" >>"$file"
    fi
  done
}

# followup_section <followups.md> <id>: the record of a finding, from its "## <id> " heading to the next heading.
followup_section() {
  awk -v id="$2" 'index($0, "## " id " ") == 1 {on = 1; print; next} on && /^## / {exit} on' "$1"
}

# record_after_ai_request <followups.md> <id> <line>: adds the line (made one line) after the AI request of a record.
record_after_ai_request() {
  local file=$1
  LINE=${3//$'\n'/ } awk -v id="$2" 'index($0, "## " id " ") == 1 {on = 1} on && !done && /^AI request: / {print; print ENVIRON["LINE"]; done = 1; next}
    /^## / && index($0, "## " id " ") != 1 {on = 0} {print}' "$file" >"$file.tmp" && mv "$file.tmp" "$file"
}

# kind_rule <kind> <priority>: why an AI request of a follow-up got its priority, for its body.
kind_rule() {
  case $1 in
    bug) printf 'the triage judges the finding a bug (behaviour that will go wrong), which gets %s' "$2" ;;
    improvement) printf 'the triage judges the finding an improvement, which gets %s' "$2" ;;
    documentation) printf 'the triage judges the finding documentation, which gets %s' "$2" ;;
    *) printf 'the triage did not judge the finding a bug, an improvement or documentation, which gets %s' "$2" ;;
  esac
}

# pr_checks <pr>: wait for the pull request's checks on its head commit and print the unsuccessful ones (failed or
# cancelled; skipped after a cancellation counts as cancelled), one record each: kind<TAB>name<TAB>log file<TAB>link.
# The kind comes from classify_check; the log file holds the job's log (timestamps and group lines stripped), or is
# `-` when none was fetched. Exit status 0 when every check passed or none exists, 1 when one is unsuccessful,
# 2 when they are still running after FACTORY_CHECKS_TIMEOUT minutes. Checks that do not appear within
# FACTORY_CHECKS_GRACE seconds (no CI on pull requests) count as none.
pr_checks() {
  local pr=$1 started out
  started=$(date +%s)
  while :; do
    out=$(gh pr checks "$pr" --json name,bucket,state,link 2>/dev/null) || out='[]'
    jq -e 'type == "array"' <<<"$out" >/dev/null 2>&1 || out='[]'
    if jq -e 'length == 0' <<<"$out" >/dev/null; then
      [ $(( $(date +%s) - started )) -lt "${FACTORY_CHECKS_GRACE:-60}" ] || return 0
    elif ! jq -e 'any(.[]; .bucket == "pending")' <<<"$out" >/dev/null; then
      out=$(jq -c 'map(if .bucket == "skipping" and .state == "CANCELLED" then .bucket = "cancel" else . end)
        | map(select(.bucket == "fail" or .bucket == "cancel"))' <<<"$out")
      jq -e 'length > 0' <<<"$out" >/dev/null || return 0
      jq -r '.[] | [.bucket, .name, (.link // "")] | @tsv' <<<"$out" |
        while IFS=$'\t' read -r bucket name link; do check_record "$bucket" "$name" "$link"; done
      return 1
    fi
    [ $(( $(date +%s) - started )) -lt $(( ${FACTORY_CHECKS_TIMEOUT:-30} * 60 )) ] || return 2
    sleep "${FACTORY_CHECKS_POLL:-30}"
  done
}

# check_record <bucket> <name> <link>: fetches the log of a failed check's job and prints the check's record.
check_record() {
  local bucket=$1 name=$2 link=$3 job file=- fetched=0
  job=$(grep -oE '/job/[0-9]+' <<<"$link" | grep -oE '[0-9]+' || true)
  if [ "$bucket" = fail ] && [ -n "$job" ]; then
    mkdir -p "$LOG_DIR/checks"; file="$LOG_DIR/checks/$job.log"
    retry_attempts fetch_check_log "$name" "$job" "$file" || fetched=1
  fi
  printf '%s\t%s\t%s\t%s\n' "$(classify_check "$bucket" "$file" "$fetched")" "$name" "$file" "$link"
}

# fetch_check_log <name> <job> <file>: one attempt at the log of a check's job, cleaned into <file>. A failed fetch or
# a log without a non-blank line fails the attempt: its error, on one line, goes to ${file%.log}.err and the run's log.
# A recent gh refuses a log with terminal escape sequences (colours) unless told otherwise, and an older one does not
# know the option: it is passed only when gh asks for it. The sequences are removed from the log.
fetch_check_log() {
  local name=$1 file=$3 err=${3%.log}.err error path="repos/$REPO/actions/jobs/$2/logs"
  if gh api "$path" >"$file.raw" 2>"$err" ||
    { grep -qF -e '--allow-escape-sequences' "$err" && gh api "$path" --allow-escape-sequences >"$file.raw" 2>"$err"; }; then
    sed -E 's/\x1b\[[0-9;?]*[[:alpha:]]//g; s/^[0-9T:.-]+Z //' "$file.raw" | gate_log | { grep -vE '^##\[(group|endgroup)\]' || true; } >"$file"
    if grep -q '[^[:space:]]' "$file"; then rm -f "$err"; return 0; fi
    error='the log was empty'
  else
    error=$(cat "$err")
    [ -n "$error" ] || error=$(cat "$file.raw")
  fi
  error=$(tr '\n' ' ' <<<"$error" | tr -s '[:space:]' ' ' | sed -E 's/^ +//; s/ +$//')
  printf '%s\n' "$error" >"$err"
  log "log of check $name: attempt $RETRY_ATTEMPT failed: $error"
  return 1
}

# check_records <records> <kind>: the records of one kind.
check_records() { awk -F'\t' -v k="$2" '$1 == k' <<<"$1"; }

# format_checks <records>: name, link and end of the log of each check, one block each.
format_checks() {
  local kind name file link
  while IFS=$'\t' read -r kind name file link; do
    [ -n "$kind" ] || continue
    printf '### %s\n\n%s\n\n' "$name" "$link"
    [ "$file" = - ] || [ ! -f "$file" ] || { printf '```\n'; tail -40 "$file"; printf '```\n\n'; }
  done <<<"$1"
}

# list_checks <records>: one line per check, its name and its link.
list_checks() {
  local kind name file link
  while IFS=$'\t' read -r kind name file link; do
    [ -n "$kind" ] || continue
    printf -- '- `%s`: %s\n' "$name" "${link:-it has no link}"
  done <<<"$1"
}

# rerun_checks <pr> <records>: re-runs the failed and cancelled jobs of each workflow run of these checks, once per
# run. A cancelled check without a workflow run, or a refused re-run, stops the run for the owner; a failed check
# without one is skipped.
rerun_checks() {
  local pr=$1 kind name file link run out
  local -A done_runs=()
  while IFS=$'\t' read -r kind name file link; do
    [ -n "$kind" ] || continue
    run=$(grep -oE '/runs/[0-9]+' <<<"$link" | grep -oE '[0-9]+' || true)
    # A failed check without a workflow run (an external status) is left to the next read of the checks.
    [ -n "$run" ] || [ "$kind" = cancelled ] || continue
    [ -n "$run" ] || stop_for_user needs-input checks "The factory could not re-run the check \`$name\` of PR #$pr (${link:-it has no link}): no workflow run to re-run.
Re-run it (or fix the cause), then answer here; the next run reads the checks again."
    [ -z "${done_runs[$run]:-}" ] || continue
    done_runs[$run]=1
    out=$(gh run rerun "$run" --failed 2>&1) || stop_for_user needs-input checks "The factory could not re-run the check \`$name\` of PR #$pr ($link):
\`\`\`
$out
\`\`\`
Re-run it (or fix the cause), then answer here; the next run reads the checks again."
    log "re-ran the failed and cancelled checks of run $run"
  done <<<"$2"
  sleep "${FACTORY_CHECKS_POLL:-30}" # GitHub shows the new attempt as pending after a moment
}

# code_head: the last commit that changes something outside the change folder. The factory's own commits (state,
# stops) do not change it, so consecutive runs on the same code see the same head.
code_head() { git log -1 --format=%H -- . ":(exclude)$CHANGE_DIR"; }

# checks_limit_stop <pr> <records>: stops the run until the usage limit resets, the checks to re-run then. After
# three consecutive stops on the same code, stops for the owner instead.
checks_limit_stop() {
  local pr=$1 limited head stops=0 resets extra logs
  limited=$(check_records "$2" usage-limited)
  mapfile -t logs < <(cut -f3 <<<"$limited")
  head=$(code_head)
  [ "$(state_get checks_limit_head)" != "$head" ] || stops=$(state_get checks_limit_stops)
  if [ "${stops:-0}" -ge 3 ]; then
    state_set checks_limit_stops 0
    stop_for_user needs-input checks "The checks of PR #$pr stopped on the account's usage limit ${stops} times in a row on the same commit:

$(list_checks "$limited")

Look at their logs: if they are failures of the change, say so; otherwise answer once the limit allows them to run. The next run reads the checks again."
  fi
  state_set checks_limit_head "$head"
  state_set checks_limit_stops $(( ${stops:-0} + 1 ))
  state_set checks_rerun 1
  resets=$(check_resets_at "${logs[@]}")
  extra=$(jq -cn --arg r "$resets" 'if $r == "" then {} else {resets_at: $r} end')
  stop_for_user waiting-limit usage-limit "The checks of PR #$pr stopped on the account's usage limit, not on a failure of the change:

$(list_checks "$limited")

${resets:+The limit resets at $resets. }After the reset the run resumes at the merge stage and re-runs the failed and cancelled checks." "$extra"
}

# checks_unreadable_stop <pr> <records>: failed checks whose log the factory cannot read; only the owner can tell.
checks_unreadable_stop() {
  local pr=$1 kind name file link lines="" runlink error
  while IFS=$'\t' read -r kind name file link; do
    [ "$kind" = unreadable ] || continue
    if [ -n "$link" ] && [ "$file" = - ]; then lines+="- \`$name\`: its log could not be read. Check: $link"$'\n'
    elif [ -n "$link" ]; then
      error=$(cat "${file%.log}.err" 2>/dev/null || true)
      [ -n "${error//[[:space:]]/}" ] || error='the log was empty'
      lines+="- \`$name\`: its log could not be read ($error). Check: $link"$'\n'
    else lines+="- \`$name\`: its log could not be read, and it has no link."$'\n'; fi
  done <<<"$2"
  runlink=$(run_link)
  stop_for_user needs-input checks "The checks of PR #$pr failed, but the factory could not read their logs, so it cannot tell whether the change is at fault:

$lines${runlink:+
Factory $runlink
}
Look at these checks (re-run or fix them), then answer here; the next run reads the checks again."
}

# checks_real_failure <pr> <records>: back to implementation with the real failures as blocking findings
# (FACTORY_MAX_CHECKS times), then the run stops for the owner.
checks_real_failure() {
  local pr=$1 failed returns
  failed=$(format_checks "$(check_records "$2" real)")
  printf '# Failed checks of PR #%s\n\nThe project'"'"'s own CI fails on this change. Fix the cause in the code (or in the change folder, for a file the factory wrote):\n\n%s\n' "$pr" "$failed" |
    sed 's/[[:space:]]*$//' >"$CHANGE_DIR/blocking.md"
  returns=$(state_get checks_returns)
  if [ "${returns:-0}" -ge "${FACTORY_MAX_CHECKS:-2}" ]; then
    stop_back implement checks
    stop_for_user needs-input checks "The checks of PR #$pr still fail after ${FACTORY_MAX_CHECKS:-2} returns to implementation:

$failed
Answer with how to proceed; the next run returns to implementation with these checks."
  fi
  state_set checks_returns $(( ${returns:-0} + 1 ))
  goto_stage implement "chore(factory): the checks of #$pr fail, back to implementation" checks
}

# checks_gate <pr>: the project's own CI on the pull request. A real failure goes back to implementation with its
# log (returns 1, and the run goes on from implement). Checks stopped by the usage limit stop the run until the reset;
# failed checks whose log cannot be read stop it for the owner; cancelled checks are re-run once. Checks that never
# finish stop the run too. A run relaunched after a usage limit re-runs the failed and cancelled checks first.
checks_gate() {
  local pr=$1 rc records reran=0
  [ "${FACTORY_CHECKS:-1}" = 1 ] || return 0
  if [ "$(state_get checks_rerun)" = 1 ]; then
    state_set checks_rerun 0
    rc=0; records=$(pr_checks "$pr") || rc=$?
    if [ "$rc" = 1 ]; then rerun_checks "$pr" "$records"; reran=1; fi
  fi
  while :; do
    rc=0; records=$(pr_checks "$pr") || rc=$?
    if [ "$rc" = 2 ]; then
      stop_for_user needs-input checks "The checks of PR #$pr were still running after ${FACTORY_CHECKS_TIMEOUT:-30} minutes. Answer in a comment once they finish; the next run checks them again."
    fi
    if [ "$rc" = 0 ]; then clear_limit_stops; return 0; fi
    if [ -n "$(check_records "$records" real)" ]; then clear_limit_stops; checks_real_failure "$pr" "$records"; return 1; fi
    [ -z "$(check_records "$records" usage-limited)" ] || checks_limit_stop "$pr" "$records"
    clear_limit_stops
    [ -z "$(check_records "$records" unreadable)" ] || checks_unreadable_stop "$pr" "$records"
    if [ "$reran" = 1 ]; then
      stop_for_user needs-input checks "The checks of PR #$pr were cancelled again after the factory re-ran them:

$(list_checks "$(check_records "$records" cancelled)")

Re-run them (or find what cancels them), then answer here; the next run reads the checks again."
    fi
    rerun_checks "$pr" "$(check_records "$records" cancelled)"
    reran=1
  done
}

clear_limit_stops() { [ -z "$(state_get checks_limit_stops)" ] || state_set checks_limit_stops 0; }

# ---- the update of a ready branch from the base branch, at the merge stage (#108) ----

MERGE_RECORD_FILE=merge-resolution.md # in the change folder: the merge agent's account of its resolution

# update_branch: when the branch is behind the base branch, merges the base branch into it, resolves the conflicts
# under the rules of the merges after the TDD red commit, commits and pushes; BRANCH_UPDATED=1 then. A branch that is
# not behind is left as it is (BRANCH_UPDATED=0). A third conflict, or one the factory may not resolve, stops the run
# with nothing of the merge committed. state.json: conflict_resolutions counts the resolved conflicted updates;
# update_suite_pending and update_review_pending keep the checks still due on an update across runs.
update_branch() {
  local out files count
  BRANCH_UPDATED=0
  git fetch -q origin "$FACTORY_BASE_BRANCH"
  ! git merge-base --is-ancestor "origin/$FACTORY_BASE_BRANCH" HEAD || return 0
  if out=$(git merge --no-ff --no-commit "origin/$FACTORY_BASE_BRANCH" 2>&1); then
    commit_base_merge
    state_set update_suite_pending 1
    checkpoint "chore(factory): state after updating #$ISSUE from $FACTORY_BASE_BRANCH"
    log "merge stage: updated from $FACTORY_BASE_BRANCH, without conflict"
    BRANCH_UPDATED=1
    return 0
  fi
  files=$(git diff --name-only --diff-filter=U | sort)
  [ -n "$files" ] || merge_conflict_stop "at the merge stage" "$out"
  # shellcheck disable=SC2086
  CONFLICT_CAUSES=$(conflict_causes $files)
  count=$(state_get conflict_resolutions)
  if [ "${count:-0}" -ge 2 ]; then
    git merge --abort
    stop_for_user needs-human merge-conflict "Updating \`$BRANCH\` from \`$FACTORY_BASE_BRANCH\` at the merge stage stopped on a conflict, and the factory resolved 2 conflicts of this change already: the third is left to the owner. The conflicting files and the base commits that changed them:

$(causes_list)

Resolve it on the branch and run the factory again."
  fi
  MERGE_RECORD=1
  rm -f "$CHANGE_DIR/$MERGE_RECORD_FILE"
  if ! resolve_conflicts no-tests; then update_conflict_stop "$out"; fi
  MERGE_RECORD=""
  commit_base_merge
  count=$(( ${count:-0} + 1 ))
  state_set conflict_resolutions "$count"
  state_set update_suite_pending 1
  [ -z "$AGENT_FILES" ] || state_set update_review_pending 1
  checkpoint "chore(factory): state after updating #$ISSUE from $FACTORY_BASE_BRANCH (conflict resolution $count)"
  log "merge stage: updated from $FACTORY_BASE_BRANCH; conflict resolution $count of 2"
  post_resolution_comment "$count"
  BRANCH_UPDATED=1
}

# conflict_causes <file>...: one line per conflicted file, "<file><TAB><its causing base commits>", the base commits
# not in the branch yet that changed it, each `<short hash> <subject>`. Read while HEAD is the branch's old head.
conflict_causes() {
  local f causes
  for f in "$@"; do
    causes=$(git log --format='%h %s' "HEAD..origin/$FACTORY_BASE_BRANCH" -- "$f" |
      awk 'NR > 1 {printf ", "} {printf "`%s`", $0}')
    printf '%s\t%s\n' "$f" "${causes:-no base commit found}"
  done
}

causes_list() { # the conflicted files of CONFLICT_CAUSES, one list item each with its causing base commits
  local f causes
  while IFS=$'\t' read -r f causes; do printf -- '- `%s`: %s\n' "$f" "$causes"; done <<<"$CONFLICT_CAUSES"
}

# update_conflict_stop <merge output>: a conflict of the update that the factory may not resolve (resolve_conflicts
# set its kind); nothing of the merge is kept.
update_conflict_stop() {
  local kind why
  git merge --abort >/dev/null 2>&1 || true
  restore_merge_record
  case ${MERGE_STOP_KIND:-} in
    locked) kind="locked test" why="a side changed existing lines of this locked test file, or the conflict is not a three-way text conflict (deleted, added on both sides, renamed or binary)" ;;
    sensitive) kind="sensitive file" why="the factory never resolves a conflict in a sensitive file" ;;
    markers) kind="markers left" why="conflict markers remain after the merge agent" ;;
    *) merge_conflict_stop "at the merge stage" "$1" ;;
  esac
  stop_for_user needs-human merge-conflict "Updating \`$BRANCH\` from \`$FACTORY_BASE_BRANCH\` at the merge stage stopped on a conflict that the factory may not resolve: $kind $(backticked "$MERGE_STOP_NAMES") ($why). Nothing of that merge is committed.
\`\`\`
$(tail -30 <<<"$1")
\`\`\`
Resolve it on the branch and run the factory again."
}

# restore_merge_record: the merge agent's account as the branch has it, after an aborted update.
restore_merge_record() {
  local f="$CHANGE_DIR/$MERGE_RECORD_FILE"
  MERGE_RECORD=""
  git checkout -q HEAD -- "$f" 2>/dev/null || rm -f -- "$f"
}

# post_resolution_comment <n>: after conflict resolution n, one comment on the issue and one on the pull request:
# each conflicted file, its causing base commits, how it was resolved, and each block where the merge agent kept the
# base branch's side. A failed comment is logged; the run goes on.
post_resolution_comment() {
  local body f causes section resolution pr
  body="Agent factory: updated \`$BRANCH\` from \`$FACTORY_BASE_BRANCH\` at the merge stage; conflict resolution $1 of 2."
  while IFS=$'\t' read -r f causes; do
    body+=$'\n\n'"### \`$f\`"$'\n'"Caused by: $causes"$'\n'
    if [[ " $BOTH_FILES " == *" $f "* ]]; then
      body+="Resolved: kept both sides (the change's lines, then the base's)."
      continue
    fi
    section=$(awk -v h="## $f" '$0 == h {p = 1; next} /^## / {p = 0} p' "$CHANGE_DIR/$MERGE_RECORD_FILE" 2>/dev/null || true)
    resolution=$(sed -n 's/^Resolution:[[:space:]]*//p' <<<"$section" | head -1)
    body+="Resolved: ${resolution:-the merge agent wrote no account}"
    while IFS= read -r f; do
      [ -z "$f" ] || body+=$'\n'"⚠️ Base side kept, please review: $f"
    done < <(sed -n 's/^Base side kept:[[:space:]]*//p' <<<"$section")
  done <<<"$CONFLICT_CAUSES"
  issue_comment <<<"$body" || log "could not comment the conflict resolution on #$ISSUE"
  pr=$(state_get pr)
  gh pr comment "$pr" --body-file - <<<"$body" >/dev/null 2>&1 || log "could not comment the conflict resolution on PR #$pr"
}

# suite_failed_after_update <suite output>: back to implementation with the end of the output as blocking findings.
suite_failed_after_update() {
  printf '# Suite failure after updating from %s\n\n```\n%s\n```\n' "$FACTORY_BASE_BRANCH" "$(gate_log <<<"$1" | tail -60)" |
    sed 's/[[:space:]]*$//' >"$CHANGE_DIR/blocking.md"
  state_set update_suite_pending 0
  # The review round after implement covers the changes since reviewed_head, merge commit included (FR-019).
  state_set update_review_pending 0
  goto_stage implement "chore(factory): the suite fails after updating from $FACTORY_BASE_BRANCH, back to implementation" merge-update
}

# review_after_update: one review round on the update whose conflicts the merge agent resolved, counted in the current
# series of rounds; with none left, the run stops for the owner without merging.
review_after_update() {
  local round series_start series files
  round=$(state_get round); series_start=$(state_get series_start)
  series=$(( ${round:-0} - ${series_start:-0} ))
  state_set update_review_pending 0
  if [ "$series" -ge "$MAX_ROUNDS" ]; then
    files=${AGENT_FILES:+ in $(backticked "$AGENT_FILES")}
    state_set series_start "${round:-0}"
    stop_back review max-rounds
    stop_for_user needs-input max-rounds "The factory updated \`$BRANCH\` from \`$FACTORY_BASE_BRANCH\` and the merge agent resolved a conflict$files. That resolution needs a review round, and the $MAX_ROUNDS review rounds of this series are used. The update is pushed; PR #$(state_get pr) is not merged.

Answer in a comment to resume: the next run starts that review round with a new series of rounds."
  fi
  goto_stage review "chore(factory): review of the update from $FACTORY_BASE_BRANCH (#$ISSUE)" merge-update
}

# wait_pr_head <pr>: waits until the pull request's head is the pushed commit, so the checks read next are those of the
# updated head. An empty answer, an error or FACTORY_CHECKS_GRACE seconds go on.
wait_pr_head() {
  local started head
  started=$(date +%s)
  while :; do
    head=$(gh pr view "$1" --json headRefOid -q .headRefOid 2>/dev/null || true)
    { [ -n "$head" ] && [ "$head" != "$(git rev-parse HEAD)" ]; } || return 0
    [ $(( $(date +%s) - started )) -lt "${FACTORY_CHECKS_GRACE:-60}" ] || return 0
    sleep "${FACTORY_CHECKS_POLL:-30}"
  done
}

stage_merge() {
  local pr sensitive oneway
  pr=$(state_get pr)
  # CI first: a PR whose checks fail goes back to implementation, even one that will need a human merge.
  if [ "${FACTORY_SECURITY:-1}" = 1 ]; then
    local scan
    if ! scan=$(project_security_scan 2>&1); then
      PROGRESS_DETAIL=$(tail -30 <<<"$scan")
      stop_for_user needs-input security "The security scan (project_security_scan) failed on PR #$pr:
\`\`\`
$PROGRESS_DETAIL
\`\`\`"
    fi
  fi
  [ "${FACTORY_PUSH:-1}" = 1 ] || { log "--no-push: not merging"; exit 0; }
  checkpoint "chore(factory): ready to merge #$pr"
  # A branch behind the base branch is updated first; the main loop then runs this stage again on the new head, so
  # the suite, the review round and the checks below see the updated branch.
  update_branch
  [ "$BRANCH_UPDATED" = 0 ] || return 0
  local updated=0 suite
  if [ "$(state_get update_suite_pending)" = 1 ]; then
    if ! suite=$(run_all_tests 2>&1); then
      suite_failed_after_update "$suite"
      return 0
    fi
    state_set update_suite_pending 0
    checkpoint "chore(factory): the suite passes after updating from $FACTORY_BASE_BRANCH (#$ISSUE)"
    updated=1
  fi
  if [ "$(state_get update_review_pending)" = 1 ]; then
    review_after_update
    return 0
  fi
  [ "$updated" = 0 ] || wait_pr_head "$pr"
  checks_gate "$pr" || return 0
  sensitive=$(sensitive_files)
  if [ -n "$sensitive" ]; then
    stop_for_user needs-human sensitive "PR #$pr is ready and its checks pass, but it changes files the factory never merges on its own:
\`\`\`
$sensitive
\`\`\`
Review and merge it by hand."
  fi
  oneway=$(one_way_changes)
  if [ -n "$oneway" ]; then
    stop_for_user needs-human one-way "PR #$pr is ready and its checks pass, but it contains changes that are hard to undo after the merge (FACTORY_ONE_WAY_PATHS / FACTORY_ONE_WAY_PATTERN):
\`\`\`
$oneway
\`\`\`
Review these changes and how to undo them (for a migration, its rollback), then merge it by hand."
  fi
  if [ "$(gh pr view "$pr" --json state -q .state)" != MERGED ]; then
    local out
    if ! out=$(gh pr merge "$pr" --squash --match-head-commit "$(git rev-parse HEAD)" 2>&1); then
      # The base moved meanwhile: update the branch, and the main loop runs this stage again.
      update_branch
      [ "$BRANCH_UPDATED" = 0 ] || return 0
      # stage stays `merge`: the next run retries. Typical cause: branch protection.
      stop_for_user needs-human merge-failed "Merging PR #$pr failed:
\`\`\`
$out
\`\`\`
Fix the cause (branch protection, a required review or check) and run the factory again, or merge it by hand."
    fi
  fi
  # Merged: the branch is kept only until done is recorded on it, then removed.
  state_set stage "done"
  git add "$STATE"; git commit -q -m "chore(factory): #$pr merged" -m "Refs: #$ISSUE"
  git push -q origin --delete "$BRANCH" >/dev/null 2>&1 || true
  set_stage_label "done"
  echo "PR #$pr merged into \`$FACTORY_BASE_BRANCH\`." | issue_comment
  close_split_parent
}

# close_split_parent: the last component of a split change to be merged closes the parent issue.
close_split_parent() {
  local parent open
  parent=$(state_get split_parent)
  [ -n "$parent" ] || return 0
  open=$(gh api "repos/$REPO/issues/$parent/sub_issues?per_page=100" 2>/dev/null |
    jq -r --argjson me "$ISSUE" '[.[] | select(.state == "open" and .number != $me) | "#\(.number)"] | join(" ")') || return 0
  if [ -z "$open" ]; then
    printf '%s\n%s\n' "$FACTORY_MARKER" "Every component of this change is merged; the last one was #$ISSUE." | gh issue comment "$parent" --body-file - >/dev/null 2>&1 || true
    gh issue close "$parent" >/dev/null 2>&1 || log "could not close #$parent"
  else
    log "#$parent still has open components: $open"
  fi
}

# ---- main loop ----

# run_before_hook <stage>: the project's hook before a stage, inside the first attempt's group but not part of its
# duration: the attempt's start is unknown while the hook runs (a failing hook ends the run with no duration) and is
# the time the hook returns.
run_before_hook() {
  declare -F "hook_before_$1" >/dev/null || return 0
  runsum_restart -
  progress_restart "$1" hold
  run_hook before "$1"
  runsum_restart
  progress_restart "$1"
}

# A stage this version does not know (renamed by an update, or edited by hand) stops the run before it changes
# anything, with what to do.
stage=$(state_get stage)
if [ "$stage" != "done" ] && [[ " ${STAGES[*]} " != *" $stage "* ]]; then
  die "state.json records the stage '$stage', which this version of the factory does not have (stages: ${STAGES[*]}). Set stage in $STATE to one of them, commit and push it, then run the factory again"
fi
refresh_issue_context
# A small change (the owner's label FACTORY_SMALL_LABEL) skips the use cases and the technical specification.
if gh issue view "$ISSUE" --json labels -q '.labels[].name' 2>/dev/null | grep -qxF "$FACTORY_SMALL_LABEL"; then
  SMALL_CHANGE=1; log "#$ISSUE is labelled $FACTORY_SMALL_LABEL: no use cases$(components_declared || echo ' and no technical specification')"
fi
progress_start
while :; do
  stage=$(state_get stage)
  [ "$stage" != "done" ] || { progress_finish; log "issue #$ISSUE is done"; break; }
  # A skipped or disabled stage recorded by an older configuration: move past it.
  case $stage in
    usecases|techspec|split|verify)
      if run_skips "$stage"; then
        case $stage in split) advance "chore(factory): one component, no split" ;; *) advance "chore(factory): skip $stage" ;; esac
        continue
      fi ;;
  esac
  set_stage_label "$stage"
  group_open "$stage" 1 # its retries open their own groups (run_stage, stage_implement); each marks it running
  run_before_hook "$stage"
  "stage_$stage"
  RUNSUM_AT=$(runsum_now) # the end of the stage's gate: the hooks after it are not part of its duration
  run_hook after "$stage"
  progress_stage_end "$stage"
  runsum_end ✅ # only now: a crash in the after hook or the comment leaves the row open, and the EXIT trap closes it ❌ error
  RUNSUM_AT=""
  group_close
  [ "$stage" != "$UNTIL" ] || { progress_refresh; log "stopped after --until $UNTIL"; break; }
done
