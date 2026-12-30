# Shared helpers of the agent factory. Sourced by factory.sh, repair.sh and doctor.sh; not executable alone.
# shellcheck shell=bash

# Account limits of the AI behind the agents (Claude Code's "You've hit your 5-hour limit · resets 4:40pm (UTC)",
# HTTP 429, the rate-limit and quota errors of the best-known providers): one pattern per line in core/limits.tsv,
# plus the project's own FACTORY_LIMIT_PATTERN. Only the output of a failed agent is matched against it.
limit_pattern() {
  local file
  file="$(dirname -- "${BASH_SOURCE[0]}")/../limits.tsv"
  { [ ! -f "$file" ] || awk -F'\t' '!/^#/ && NF >= 2 {print $2}' "$file"
    [ -z "${FACTORY_LIMIT_PATTERN:-}" ] || printf '%s\n' "$FACTORY_LIMIT_PATTERN"
  } | paste -sd '|'
}

log() { printf '\n[factory %s] %s\n' "$(date -u +%H:%M:%S)" "$*" >&2; }
# FAIL_DETAIL is read by the EXIT trap of factory.sh, which reports the stop on the issue.
# shellcheck disable=SC2034
die() { group_close; log "ERROR: $*"; FAIL_DETAIL=$*; exit 1; }

# ---- stage groups of the run log ----
#
# Each stage attempt of a run is a group of its own: a collapsible `::group::` in GitHub Actions (GITHUB_ACTIONS=true),
# a `=== <name> ===` header line elsewhere. Groups never nest. Only the process that opened a group closes it, so a
# die in a subshell (a command substitution, a reviewer in the background) never prints an unmatched ::endgroup::.
LOG_GROUP_OPEN=0 LOG_GROUP_PID=""

# stage_round <stage>: the round a stage belongs to. state.json's `round` counts the finished reviews: triage and
# merge belong to the review just counted, every other stage to the next one.
stage_round() {
  local round
  round=$(state_get round); round=${round:-0}
  case $1 in
    triage|merge) [ "$round" -ge 1 ] || round=1 ;;
    *) round=$((round + 1)) ;;
  esac
  printf '%s' "$round"
}

# group_name <stage> <attempt>: `<stage> · attempt <a> · round <r>`.
group_name() { printf '%s · attempt %s · round %s' "$1" "$2" "$(stage_round "$1")"; }

# group_open <stage> <attempt>: also starts the attempt's row of the run summary (runsummary.sh) and marks the stage
# running in the progress comment (progress.sh), when sourced, with the numbers of its group.
group_open() {
  local name
  group_close
  name=$(group_name "$1" "$2")
  if [ "${GITHUB_ACTIONS:-}" = true ]; then
    printf '::group::%s\n' "$name" >&2
    LOG_GROUP_OPEN=1 LOG_GROUP_PID=$BASHPID
  else
    printf '\n=== %s ===\n' "$name" >&2
  fi
  if declare -F runsum_begin >/dev/null; then runsum_begin "$1" "$2"; fi
  if declare -F progress_running >/dev/null; then progress_running "$1" "$2"; fi
}

# format_duration <seconds>: a stage's duration as the progress comment and the run summary show it (45s, 12m,
# 1h 05m); the jq definition `dur` of progress.sh, so there is one implementation.
format_duration() { jq -nr --argjson s "$1" "$PROGRESS_JQ"' $s | dur'; }

group_close() {
  [ "$LOG_GROUP_OPEN" = 1 ] && [ "$LOG_GROUP_PID" = "$BASHPID" ] || return 0
  printf '::endgroup::\n' >&2
  LOG_GROUP_OPEN=0
}

# ---- configuration ----
#
# Layout in the target repository:
#   .factory/core/      managed by the installer (never edit: updates replace it; local edits are kept and reported)
#   .factory/config.sh  this project's settings and commands (yours; updates never touch it)
#   .factory/local/     this project's extensions (yours): prompts/<stage>.md, gates.sh, hooks.sh, out-of-scope.md
#
# FACTORY_HOME is the .factory folder the running script belongs to. The workflows run a copy taken from the
# base branch, so a change cannot rewrite its own pipeline, its configuration or its extensions.

load_config() {
  FACTORY_HOME=${FACTORY_HOME:-$(cd -- "$FACTORY_BIN/../.." && pwd)}
  [ -f "$FACTORY_HOME/config.sh" ] || die "missing $FACTORY_HOME/config.sh (run the installer, then edit it)"
  # shellcheck source=/dev/null
  source "$FACTORY_HOME/config.sh"

  FACTORY_BASE_BRANCH=${FACTORY_BASE_BRANCH:-main}
  FACTORY_DOCS=${FACTORY_DOCS:-docs}
  FACTORY_API_CONTRACT=${FACTORY_API_CONTRACT:-}
  FACTORY_SKIP_STAGES=${FACTORY_SKIP_STAGES:-}
  FACTORY_SMALL_LABEL=${FACTORY_SMALL_LABEL:-factory:small}
  FACTORY_SKILL_DIRS=${FACTORY_SKILL_DIRS:-".agents/skills .claude/skills project-skills skills"}
  FACTORY_SKILL_EXCLUDE=${FACTORY_SKILL_EXCLUDE:-}
  FACTORY_SENSITIVE_PATTERN=${FACTORY_SENSITIVE_PATTERN:-'^$'}
  FACTORY_DEPENDENCY_PATTERN=${FACTORY_DEPENDENCY_PATTERN:-'(^|/)(package(-lock)?\.json|pnpm-lock\.yaml|yarn\.lock|go\.(mod|sum)|Cargo\.(toml|lock)|requirements[^/]*\.txt|poetry\.lock|pyproject\.toml|Gemfile(\.lock)?|composer\.(json|lock))$'}
  FACTORY_ONE_WAY_PATHS=${FACTORY_ONE_WAY_PATHS:-'(^|/)migrations?/'}
  FACTORY_ONE_WAY_PATTERN=${FACTORY_ONE_WAY_PATTERN:-'\b(CREATE|ALTER|DROP)[[:space:]]+(TABLE|INDEX|COLUMN|SCHEMA|DATABASE)\b'}
  FACTORY_SKILLS_DIR=${FACTORY_SKILLS_DIR:-.agents/skills} # where the installer put the factory-* skills
  declare -p FACTORY_COMPONENTS >/dev/null 2>&1 || FACTORY_COMPONENTS=()
  COMPONENT=""

  if components_declared; then
    check_components || die "$(check_components 2>&1 | tail -1)"
    ! stage_skipped techspec || die "FACTORY_SKIP_STAGES skips techspec, but with FACTORY_COMPONENTS the technical specification is what binds a change to its components"
    # Until a change is bound to a component, the settings of a component are unset; they never mix.
    unset -v "${COMPONENT_SETTINGS[@]}"; unset -f "${COMPONENT_FUNCTIONS[@]}"
  fi
  component_defaults
  components_declared || declare -F project_tests >/dev/null || die "$FACTORY_HOME/config.sh must define project_tests (the whole suite)"
  declare -F project_security_scan >/dev/null || project_security_scan() { :; }

  # Read by the scripts that source this file.
  # shellcheck disable=SC2034
  SPEC_DIR="$FACTORY_DOCS/specifications"
  # shellcheck disable=SC2034
  USECASE_DIR="$FACTORY_DOCS/use-cases"
  # shellcheck disable=SC2034
  CHANGES_DIR="$FACTORY_DOCS/changes"
  GLOSSARY="$FACTORY_DOCS/GLOSSARY.md"
  ADR_DIR="$FACTORY_DOCS/adr"

  # Extensions: optional, never required.
  # shellcheck source=/dev/null
  [ ! -f "$FACTORY_HOME/local/gates.sh" ] || source "$FACTORY_HOME/local/gates.sh"
  # shellcheck source=/dev/null
  [ ! -f "$FACTORY_HOME/local/hooks.sh" ] || source "$FACTORY_HOME/local/hooks.sh"
}

# ---- components (monorepos) ----
#
# A flat config.sh describes one component. A monorepo declares several in FACTORY_COMPONENTS, "<name>=<root>/"
# each, and one function component_<name> per component that sets its own settings and defines its own project_*
# functions (see config.example.sh). The component of a change comes from the paths its technical specification
# names; from then on only that component's settings, permissions, suite and system apply. A change whose
# technical specification spans several components is split (stage split in factory.sh): its contract is fixed
# first, then one sub-issue per component.

# The settings and functions that belong to one component. Everything else in config.sh is shared.
COMPONENT_SETTINGS=(FACTORY_STACK FACTORY_TEST_HINT FACTORY_REQUIRED_TOOLS FACTORY_CODE_PATHS FACTORY_CODE_COMMANDS
  FACTORY_TEST_FILE_PATTERN FACTORY_LOCKED_EXTRA FACTORY_VERIFY_URL FACTORY_VERIFY_COMMANDS)
COMPONENT_FUNCTIONS=(project_setup project_tests project_red_checks project_start project_ready project_stop)

components_declared() { [ "${#FACTORY_COMPONENTS[@]}" -gt 0 ]; }
component_names() { local c; for c in "${FACTORY_COMPONENTS[@]}"; do printf '%s\n' "${c%%=*}"; done; }
component_root() { # component_root <name>: its root, with a trailing slash
  local c; for c in "${FACTORY_COMPONENTS[@]}"; do [ "${c%%=*}" != "$1" ] || { printf '%s/' "${c#*=}" | sed 's#/*$#/#'; return 0; }; done; return 1
}

# check_components: prints the first problem of the declaration and returns 1, or returns 0.
check_components() {
  local c name root
  for c in "${FACTORY_COMPONENTS[@]}"; do
    name=${c%%=*} root=${c#*=}
    [[ "$c" == *=* && "$name" =~ ^[a-z0-9][a-z0-9_-]*$ && -n "$root" && "$root" != /* ]] ||
      { echo "FACTORY_COMPONENTS entry '$c' is not <name>=<root>/ (name: lower case letters, digits, - and _; root: a relative path)"; return 1; }
    declare -F "component_${name//-/_}" >/dev/null || { echo "component $name has no function component_${name//-/_} in config.sh"; return 1; }
  done
}

# Defaults of the per-component settings: for a flat config.sh, and for a component that leaves one unset.
component_defaults() {
  local root=""
  [ -z "$COMPONENT" ] || root=$(component_root "$COMPONENT")
  FACTORY_STACK=${FACTORY_STACK:-"(not described: read the README and the build files)"}
  FACTORY_TEST_HINT=${FACTORY_TEST_HINT:-"(see project_tests in .factory/config.sh)"}
  FACTORY_TEST_FILE_PATTERN=${FACTORY_TEST_FILE_PATTERN:-'(_test\.go|\.(test|spec)\.[cm]?[jt]sx?|_test\.py|test_[^/]*\.py)$'}
  FACTORY_VERIFY_URL=${FACTORY_VERIFY_URL:-}
  declare -p FACTORY_REQUIRED_TOOLS >/dev/null 2>&1 || FACTORY_REQUIRED_TOOLS=()
  if ! declare -p FACTORY_CODE_PATHS >/dev/null 2>&1; then
    if [ -n "$root" ]; then FACTORY_CODE_PATHS=("$root**"); else FACTORY_CODE_PATHS=("src/**" "tests/**"); fi
  fi
  declare -p FACTORY_CODE_COMMANDS >/dev/null 2>&1 || FACTORY_CODE_COMMANDS=()
  declare -p FACTORY_VERIFY_COMMANDS >/dev/null 2>&1 || FACTORY_VERIFY_COMMANDS=("Bash(curl:*)")
  declare -p FACTORY_LOCKED_EXTRA >/dev/null 2>&1 || FACTORY_LOCKED_EXTRA=()
  declare -F project_setup >/dev/null || project_setup() { :; }
  declare -F project_red_checks >/dev/null || project_red_checks() { :; }
}

# activate_component <name>: binds this process to one component: its settings and functions replace the others.
activate_component() {
  component_root "$1" >/dev/null || die "component $1 is not declared in FACTORY_COMPONENTS (.factory/config.sh)"
  unset -v "${COMPONENT_SETTINGS[@]}"; unset -f "${COMPONENT_FUNCTIONS[@]}"
  COMPONENT=$1
  "component_${1//-/_}"
  component_defaults
  declare -F project_tests >/dev/null || die "component $1 must define project_tests (its whole suite) in component_${1//-/_}"
}

# setup_project: prepares the runner (factory setup). Flat: project_setup. With components: every component's
# project_setup in declaration order, each in a subshell bound to its component; the first failure stops.
# The subshell runs outside any `||`/`&&`/`if` so errexit stays on inside it: a failing command stops the component.
setup_project() {
  if ! components_declared; then project_setup; return; fi
  local c rc
  for c in $(component_names); do
    echo "==> setup: $c"
    set +e
    ( set -e; activate_component "$c"; project_setup )
    rc=$?
    set -e
    [ "$rc" -eq 0 ] || { echo "ERROR: project_setup of component $c failed (status $rc)" >&2; return 1; }
  done
}

# components_summary: one line per component, its root, stack and tests, for agents that choose between them.
components_summary() {
  local c
  for c in $(component_names); do
    ( activate_component "$c" >/dev/null 2>&1
      printf -- '- `%s` (root `%s`): %s. Tests: %s.%s\n' "$c" "$(component_root "$c")" "$FACTORY_STACK" "$FACTORY_TEST_HINT" \
        "$(declare -F project_start >/dev/null || echo " No live system: no verify stage.")" )
  done
}

# any_component_verifies: some component defines project_start (the spec stage, before a component is known).
any_component_verifies() {
  local c
  for c in $(component_names); do ( activate_component "$c" >/dev/null 2>&1 && declare -F project_start >/dev/null ) && return 0; done
  return 1
}

# components_named <file>...: the components whose root one of the files names as a path, in declaration order.
components_named() {
  local c root re
  [ $# -gt 0 ] || return 0
  for c in $(component_names); do
    root=$(component_root "$c")
    re="(^|[^[:alnum:]_./-])$(sed 's/[.[\*^$()+?{|]/\\&/g' <<<"$root")"
    grep -qE "$re" "$@" 2>/dev/null && printf '%s\n' "$c"
  done
  return 0
}

verify_enabled() {
  stage_skipped verify && return 1
  if components_declared && [ -z "$COMPONENT" ]; then any_component_verifies; else declare -F project_start >/dev/null; fi
}
# stage_skipped <stage>: skipped for every change (FACTORY_SKIP_STAGES), or for this one. A change whose issue has
# the label FACTORY_SMALL_LABEL (SMALL_CHANGE=1, read by factory.sh at the start of a run) skips the use cases and
# the technical specification; with components it keeps the technical specification, which binds it to them.
stage_skipped() {
  [[ " $FACTORY_SKIP_STAGES " == *" $1 "* ]] && return 0
  [ "${SMALL_CHANGE:-0}" = 1 ] || return 1
  case $1 in usecases) return 0 ;; techspec) ! components_declared ;; *) return 1 ;; esac
}
# skip_reason <stage>: prints why the run skips the stage and returns 0; returns 1 when it does not, or when that is
# not known yet. The one source of the skip rules: the run (next_stage, the main loop) and the progress comment
# both read it. When several rules apply, the first one below wins.
skip_reason() {
  local comps parent
  comps=$(jq -r 'if has("components") then (.components | length) else -1 end' "$STATE" 2>/dev/null || echo -1)
  parent=$(state_get split_parent 2>/dev/null || true)
  if [ "${SMALL_CHANGE:-0}" = 1 ] && { [ "$1" = usecases ] || { [ "$1" = techspec ] && ! components_declared; }; }; then
    echo "small change"; return 0
  fi
  case $1 in usecases|techspec|verify) [[ " ${FACTORY_SKIP_STAGES:-} " != *" $1 "* ]] || { echo "skipped by configuration"; return 0; } ;; esac
  # Without components there is no split stage; with them, the technical specification decides (unknown before it).
  if [ "$1" = split ]; then
    if ! components_declared || { [ "$comps" -ge 0 ] && [ "$comps" -le 1 ]; }; then echo "no split"; return 0; fi
  fi
  if [ "$1" = verify ] && ! verify_enabled; then echo "no system to verify"; return 0; fi
  if [ "$1" = verify ] && [ -s "$CHANGE_DIR/no-feature-path.md" ] && [ "$(state_get stage)" != spec ]; then
    echo "no feature path"; return 0
  fi
  case $1 in spec|usecases|techspec|split) [ -z "$parent" ] || { echo "in the split change #$parent"; return 0; } ;; esac
  # Past the technical specification with no components recorded (techspec skipped, or components declared after
  # it): no split, as the run has always done.
  if [ "$1" = split ] && [ "$comps" -lt 0 ]; then
    case $(state_get stage 2>/dev/null || true) in spec|usecases|techspec) ;; *) echo "no split"; return 0 ;; esac
  fi
  case $1 in
    tests|implement|verify|pr|review|triage|merge)
      [ -n "$parent" ] || [ "$comps" -le 1 ] || { echo "built in the sub-issues"; return 0; } ;;
  esac
  return 1
}

# Files the factory never merges on its own. The core list protects the pipeline, the agents' instructions
# (a prompt injection that persists) and CI; the project adds its own (FACTORY_SENSITIVE_PATTERN).
CORE_SENSITIVE='^(\.github/|\.gitlab-ci\.yml$|\.factory/|\.claude/|\.agents/|\.cursor/|\.codex/|AGENTS\.md$|CLAUDE\.md$|GEMINI\.md$|CODEOWNERS$|\.gitignore$|\.gitattributes$)'

skill_dir_pattern() { # the configured skill folders, as an anchored regex
  local d out=""
  for d in ${FACTORY_SKILL_DIRS:-.agents/skills .claude/skills}; do out+="${out:+|}$(sed 's/[.[\*^$()+?{|]/\\&/g' <<<"${d%/}")/"; done
  if [ -n "$out" ]; then printf '^(%s)' "$out"; else printf '^/never/$'; fi
}

# ---- project skills ----
#
# The factory adapts to what the repository already has: every skill found in FACTORY_SKILL_DIRS that an agent may
# use on its own is listed in each agent's prompt with its description, and its rules apply. Left out: user-invoked
# skills (disable-model-invocation: true), which are processes a person starts by hand and that an unattended
# stage cannot follow; the names in FACTORY_SKILL_EXCLUDE; and the factory's own skills (factory-*), listed apart.
# Nothing here edits or removes a skill.

skill_field() { # skill_field <SKILL.md> <field>: a frontmatter value, unquoted
  awk -v k="$2" 'NR == 1 && $0 != "---" {exit} NR > 1 && $0 == "---" {exit}
    index($0, k ":") == 1 {v = substr($0, length(k) + 2); sub(/^[[:space:]]+/, "", v); gsub(/^["'"'"']|["'"'"']$/, "", v); print v; exit}' "$1"
}

# all_skills: "<path>\t<name>\t<why left out, or nothing>" for every project skill, once per name.
all_skills() {
  local d f name why
  for d in $FACTORY_SKILL_DIRS; do
    [ -d "$d" ] || continue
    find "$d" -mindepth 2 -maxdepth 3 -name SKILL.md -not -path '*/node_modules/*' 2>/dev/null
  done | sort -u | while IFS= read -r f; do
    name=$(basename "$(dirname "$f")")
    case $name in factory-*) continue ;; esac
    why=""
    if [ "$(skill_field "$f" disable-model-invocation)" = true ]; then why="user-invoked"
    elif [[ " ${FACTORY_SKILL_EXCLUDE:-} " == *" $name "* || ",${FACTORY_SKILL_EXCLUDE:-}," == *",$name,"* ]]; then why="FACTORY_SKILL_EXCLUDE"; fi
    printf '%s\t%s\t%s\n' "$f" "$name" "$why"
  done | awk -F'\t' '!seen[$2]++'
}

project_skills() { # the skills listed in the agents' prompts, with their description
  local f name why desc
  all_skills | while IFS=$'\t' read -r f name why; do
    [ -z "$why" ] || continue
    desc=$(skill_field "$f" description)
    printf -- '- `%s`: %s\n' "$f" "${desc:-(no description)}"
  done
}

# ---- state (<change folder>/state.json on the work branch) ----

state_get() { jq -r --arg k "$1" '.[$k] // empty' "$STATE"; }

state_set() { # state_set key value  (value stored as string, or as JSON when it parses)
  local tmp; tmp=$(mktemp)
  if jq -e . >/dev/null 2>&1 <<<"$2"; then
    jq --arg k "$1" --argjson v "$2" '.[$k] = $v' "$STATE" >"$tmp"
  else
    jq --arg k "$1" --arg v "$2" '.[$k] = $v' "$STATE" >"$tmp"
  fi
  mv "$tmp" "$STATE"
}

# ---- git ----

checkpoint() { # commit everything the stage produced and push it, so a later run can resume here
  git add -A
  if ! git diff --cached --quiet; then
    git commit -q -m "$1" -m "Refs: #$ISSUE"
  fi
  if [ "${FACTORY_PUSH:-1}" = 1 ]; then git push -q -u origin HEAD; fi
}

# Paths changed by this change: committed on the branch, modified in the working tree and untracked.
# Gates run before the stage checkpoint, so uncommitted work must count. Includes deleted paths.
changed_paths() {
  { git diff --name-only "origin/$FACTORY_BASE_BRANCH...HEAD" -- "$@"
    git diff --name-only HEAD -- "$@"
    git ls-files -o --exclude-standard -- "$@"; } | sort -u
}

changed_files() { # changed_paths that still exist
  local f; changed_paths "$@" | while IFS= read -r f; do [ -e "$f" ] && printf '%s\n' "$f"; done; return 0
}

# drop_placeholders: removes the sandbox placeholders an agent run left in the worktree (#64). Claude Code's
# sandbox creates an empty read-only file for each protected path that does not exist. A placeholder is an
# untracked, not ignored, regular file of 0 bytes without owner write permission, whatever its name. One that
# cannot be removed is kept out of git through a block of the clone's exclude file, between a start and an end
# marker; the next call strips only that block, so the owner's own lines in the file are kept.
PLACEHOLDER_MARK='# agent-factory placeholders'
PLACEHOLDER_END='# end agent-factory placeholders'
drop_placeholders() {
  local exclude p
  local -a kept=()
  exclude=$(git rev-parse --git-path info/exclude)
  strip_placeholder_block "$exclude"
  while IFS= read -r -d '' p; do
    [ -n "$(find -P "./$p" -maxdepth 0 -type f -size 0 ! -perm -u+w 2>/dev/null)" ] || continue
    rm -f -- "$p" 2>/dev/null || true
    if [ ! -e "$p" ] && [ ! -L "$p" ]; then
      log "removed sandbox placeholder $p"
    else
      log "could not remove sandbox placeholder $p"
      kept+=("$p")
    fi
  done < <(git ls-files -z -o --exclude-standard)
  [ "${#kept[@]}" -eq 0 ] || exclude_placeholders "$exclude" "${kept[@]}"
  return 0
}

strip_placeholder_block() { # strip_placeholder_block <exclude file>: drops the lines from start to end marker
  [ -f "$1" ] && grep -qxF "$PLACEHOLDER_MARK" "$1" || return 0
  awk -v s="$PLACEHOLDER_MARK" -v e="$PLACEHOLDER_END" \
    '$0 == s { skip = 1; next } skip && $0 == e { skip = 0; next } !skip { print }' "$1" >"$1.tmp" &&
    mv "$1.tmp" "$1"
}

exclude_placeholders() { # exclude_placeholders <exclude file> <path>...: one closed block, root-anchored, globs escaped
  local f=$1 p; shift
  mkdir -p "$(dirname -- "$f")"
  if [ -s "$f" ] && [ -n "$(tail -c 1 -- "$f")" ]; then printf '\n' >>"$f"; fi # owner's last line unterminated
  { printf '%s\n' "$PLACEHOLDER_MARK"
    for p in "$@"; do printf '/%s\n' "$(sed 's/[][*?\\]/\\&/g; s/^[#!]/\\&/' <<<"$p")"; done
    printf '%s\n' "$PLACEHOLDER_END"; } >>"$f"
}

# ---- GitHub ----

# Every factory comment starts with this marker; the factory workflow ignores comments containing it, so the
# factory's own comments never restart it.
FACTORY_MARKER='<!-- agent-factory -->'
issue_comment() { # issue_comment [marker line] < body
  { printf '%s\n' "$FACTORY_MARKER"; [ -z "${1:-}" ] || printf '%s\n' "$1"; cat; } | gh issue comment "$ISSUE" --body-file - >/dev/null
}

# Every stop is reported on the issue with a machine-readable line that supervisor.mjs reads:
#   <!-- factory-stop {"reason":"usage-limit","stage":"implement","round":1,"resets_at":"2026-11-20T23:10:00Z"} -->
# The marker carries the installed factory version (core/VERSION), so the supervisor can try the stop again after an
# update (docs/specifications/update-retry); it is left out when VERSION cannot be read.
stop_marker() { # stop_marker <reason> [extra JSON object]
  local extra=${2:-} version=""
  [ -n "$extra" ] || extra='{}'
  if [ -n "${FACTORY_BIN:-}" ] && [ -r "$FACTORY_BIN/../VERSION" ]; then version=$(tr -d '[:space:]' <"$FACTORY_BIN/../VERSION"); fi
  jq -rcn --arg reason "$1" --arg stage "$(state_get stage)" --arg round "$(state_get round)" --argjson extra "$extra" \
    --arg version "$version" \
    '"<!-- factory-stop " + ({reason: $reason, stage: $stage, round: ($round | tonumber? // 0)}
      + (if $version == "" then {} else {version: $version} end) + $extra | tojson) + " -->"'
}

# limit_resets_at <usage-limit message>: the reset time as UTC ISO 8601, or nothing when it cannot be read.
# "You've hit your session limit · resets 11:10pm (UTC)" names a time of day: today's, or tomorrow's once past.
limit_resets_at() {
  local re='resets ([^()]+) \(([^()]+)\)' spec tz when
  [[ $1 =~ $re ]] || return 0
  spec=${BASH_REMATCH[1]//,/} tz=${BASH_REMATCH[2]}
  when=$(TZ=$tz date -d "$spec" +%s 2>/dev/null) || return 0
  [ "$when" -gt "$(date +%s)" ] || when=$(TZ=$tz date -d "tomorrow $spec" +%s 2>/dev/null) || return 0
  date -u -d "@$when" +%Y-%m-%dT%H:%M:%SZ
}

# classify_check <bucket> <log file|-> <fetch status>: the kind of a pull request check. `cancelled` (bucket cancel),
# `passed` (any bucket but fail and cancel), and for a failed check: `usage-limited` when its log matches an account
# limit (even next to a test failure), `unreadable` when it has no log, its fetch failed or it holds only blank lines,
# `real` otherwise.
classify_check() {
  local bucket=$1 file=$2 fetched=$3 pattern
  case $bucket in
    cancel) echo cancelled; return 0 ;;
    fail) ;;
    *) echo passed; return 0 ;;
  esac
  if [ "$file" != - ] && [ "$fetched" = 0 ] && [ -f "$file" ]; then
    pattern=$(limit_pattern)
    if [ -n "$pattern" ] && grep -qiE "$pattern" "$file"; then echo usage-limited; return 0; fi
    if grep -q '[^[:space:]]' "$file"; then echo real; return 0; fi
  fi
  echo unreadable
}

# retry_setting <value> <pattern> <default>: the value as a base-10 number when it matches the pattern, else the
# default; more than 9 digits are clamped to 999999999 so the arithmetic cannot overflow (FR-CHECKS-023, -024).
retry_setting() {
  local value=$1
  [[ $value =~ $2 ]] || { echo "$3"; return; }
  [ "${#value}" -le 9 ] || { echo 999999999; return; }
  echo $((10#$value))
}

# retry_attempts <fn> [args...]: calls `fn args...` until it succeeds, up to FACTORY_LOG_ATTEMPTS times (a positive
# integer, default 4), with a growing pause between the attempts: FACTORY_LOG_PAUSE seconds (an integer, default 10),
# doubling after each one (FR-CHECKS-015, -016). An invalid setting falls back to its default. The pauses of one call
# never pass 300 s: the pause that reaches the budget is shortened to what is left, the attempt after it is the last
# (FR-CHECKS-025, -027). Sets RETRY_ATTEMPT (1, 2, ...) before each call. Returns 0 at the first success, 1 after the
# last failure.
retry_attempts() {
  local budget=300 spent=0 attempts pause nap
  attempts=$(retry_setting "${FACTORY_LOG_ATTEMPTS:-}" '^[1-9][0-9]*$' 4)
  pause=$(retry_setting "${FACTORY_LOG_PAUSE:-}" '^[0-9]+$' 10)
  RETRY_ATTEMPT=0
  while [ "$RETRY_ATTEMPT" -lt "$attempts" ]; do
    RETRY_ATTEMPT=$((RETRY_ATTEMPT + 1))
    "$@" && return 0
    [ "$RETRY_ATTEMPT" -lt "$attempts" ] && [ "$spent" -lt "$budget" ] || break
    nap=$((pause < budget - spent ? pause : budget - spent))
    sleep "$nap"
    spent=$((spent + nap))
    pause=$((pause * 2 < budget ? pause * 2 : budget))
  done
  return 1
}

# check_resets_at <log file>...: the reset time of the first usage-limit message that states one, or nothing.
check_resets_at() {
  local file line when
  for file in "$@"; do
    [ -f "$file" ] || continue
    while IFS= read -r line; do
      when=$(limit_resets_at "$line")
      [ -z "$when" ] || { echo "$when"; return 0; }
    done < <(grep -iE "$(limit_pattern)" "$file" || true)
  done
}

set_stage_label() { # mirrors the stage on the issue, for humans; failures never stop the factory
  local label="factory:$1" old
  gh label create "$label" --color BFD4F2 --force >/dev/null 2>&1 || true
  for old in $(gh issue view "$ISSUE" --json labels -q '.labels[].name | select(startswith("factory:"))'); do
    # The owner's labels stay: factory:small is read again by every run of the change.
    [ "$old" = "$label" ] || [ "$old" = "${FACTORY_SMALL_LABEL:-factory:small}" ] || [ "$old" = "${FACTORY_TICKETS_LABEL:-factory:tickets}" ] ||
      gh issue edit "$ISSUE" --remove-label "$old" >/dev/null 2>&1 || true
  done
  gh issue edit "$ISSUE" --add-label "$label" >/dev/null 2>&1 || true
}

# in_factory <issue>: the issue is open, has a stage label (factory:<stage>, not the owner's small or tickets label)
# and no factory-hold. Only such an issue is resumed by an owner comment. A failed read answers no.
in_factory() {
  local view
  view=$(gh issue view "$1" --json state,labels 2>/dev/null) || return 1
  jq -e --arg small "${FACTORY_SMALL_LABEL:-factory:small}" --arg tickets "${FACTORY_TICKETS_LABEL:-factory:tickets}" \
    '[.labels[].name] as $l | .state == "OPEN" and (any($l[]; . == "factory-hold") | not) and
      any($l[]; startswith("factory:") and . != $small and . != $tickets)' <<<"$view" >/dev/null 2>&1
}

# Issue kinds, for humans and the supervisor: the owner's request (a parent, never developed), its use cases (the
# sub-issues the factory develops) and technical tasks (follow-ups, sub-issues of the use case they came from). An AI
# request is a request the factory opens for its own work (a base bug, a follow-up of no open request).
TYPE_REQUEST="type:request" TYPE_USE_CASE="type:use-case" TYPE_TECHNICAL="type:technical" TYPE_AI_REQUEST="type:ai-request"

# ensure_type_label <label>: creates it when missing. No --force: an existing label keeps its owner's colour.
ensure_type_label() {
  local color=C5DEF5 desc
  case $1 in
    "$TYPE_REQUEST") color=5319E7 desc="The owner's request; its use cases are its sub-issues" ;;
    "$TYPE_USE_CASE") color=1D76DB desc="A use case of a request, developed by the agent factory" ;;
    "$TYPE_TECHNICAL") color=C5DEF5 desc="A technical task: a follow-up of a use case, or a fix" ;;
    "$TYPE_AI_REQUEST") color=FBCA04 desc="Work the factory opened for itself; the owner may change its priority" ;;
  esac
  gh label create "$1" --color "$color" --description "$desc" >/dev/null 2>&1 || true
}

# ensure_priority_label <must|should|could>: creates priority:<x> when missing, never edits an existing one.
ensure_priority_label() {
  gh label create "priority:$1" --color BFD4F2 --description "The priority of a request (MoSCoW)" >/dev/null 2>&1 || true
}

# in_open_request <issue>: 0 when an ancestor of the issue (its parent, the parent's parent...) is an open request,
# the owner's or an AI request. An ancestor that cannot be read ends the search: no open request.
in_open_request() {
  local n=$1 level info
  for ((level = 0; level < 10; level++)); do
    n=$(parent_issue "$n")
    [[ "$n" =~ ^[0-9]+$ ]] || return 1
    info=$(gh issue view "$n" --json labels,state -q '"state \(.state)", (.labels[].name)' 2>/dev/null) || return 1
    grep -qx 'state OPEN' <<<"$info" && grep -qxE "$TYPE_REQUEST|$TYPE_AI_REQUEST" <<<"$info" && return 0
  done
  return 1
}

# priority_for_kind <kind>: the priority of the AI request of a follow-up the triage judged: should for a bug, could
# for anything else (an improvement, documentation, no or an unknown judgement).
priority_for_kind() {
  if [ "$1" = bug ]; then echo should; else echo could; fi
}

# priority_label_missing <must|should|could>: 0 only when the repository's labels were read and priority:<x> is not
# among them. Labels that cannot be read count as existing. --search is a substring match, hence the exact grep.
priority_label_missing() {
  local names
  names=$(gh label list --search "priority:$1" --limit 100 --json name -q '.[].name' 2>/dev/null) || return 1
  ! grep -qxF "priority:$1" <<<"$names"
}

# open_ai_request <priority> <rule> <why> <title>: opens an AI request for one piece of the factory's own work and
# prints its URL; returns 1 when it cannot be opened. The body records the priority the factory gave in a marker, so
# the supervisor tells it from the owner's. The issue is created once; the priority label is left out only when the
# labels were read and it is missing (it could not be created), never as a retry after a failed creation.
open_ai_request() {
  local priority=$1 rule=$2 why=$3 title=$4 body url label_args
  ensure_type_label "$TYPE_AI_REQUEST"
  ensure_priority_label "$priority"
  label_args=(--label "$TYPE_AI_REQUEST")
  priority_label_missing "$priority" || label_args+=(--label "priority:$priority")
  body="The agent factory opened this AI request for work of its own: $why.

Its work is its \`$TYPE_TECHNICAL\` sub-issue, which the factory develops; the factory never develops this issue itself.

**Priority:** \`priority:$priority\`, given by the factory because $rule. The owner may change or remove the priority label: the factory never changes it again. At the same priority, the owner's requests go before AI requests; a base bug goes before everything.

<!-- factory-priority: $priority -->"
  url=$(gh issue create --title "$title" "${label_args[@]}" --body "$body" 2>&1) || { printf '%s\n' "$url"; return 1; }
  printf '%s\n' "$url"
}

# finish_ai_request <AI request> <work> [<title>]: names the work in the AI request's body (the factory's own text,
# edited once), sets the title when one is given (a reused AI request takes its work's), and makes the work its
# sub-issue. Labels are never touched. Failures are logged only: the work's body says "Part of #<AI request>".
finish_ai_request() {
  local body title_args=()
  [ -z "${3:-}" ] || title_args=(--title "$3")
  body=$(gh issue view "$1" --json body -q .body 2>/dev/null) &&
    gh issue edit "$1" ${title_args[@]+"${title_args[@]}"} --body "$body

Work: #$2" >/dev/null 2>&1 || log "could not name #$2 in the body of AI request #$1"
  link_sub_issue "$1" "$2" || log "could not make #$2 a sub-issue of #$1"
}

# find_empty_base_ai_request: the number of the lowest-numbered open AI request left empty by a base bug whose
# creation failed (its body has the marker of priority must, no "Work: #" line, and it has no sub-issue); nothing
# when there is none or the search fails. The marker is read, never the labels, which the owner may change.
find_empty_base_ai_request() {
  local n subs
  for n in $(gh issue list --state open --label "$TYPE_AI_REQUEST" --json number,body --limit 200 -q '
      map(select((.body | split("\n") | map(sub("\r$"; ""))) as $l
        | ($l | index("<!-- factory-priority: must -->")) and (any($l[]; startswith("Work: #")) | not)))
      | sort_by(.number) | .[].number' 2>/dev/null); do
    subs=$(gh api "repos/{owner}/{repo}/issues/$n/sub_issues" -q length 2>/dev/null) || continue
    [ "$subs" = 0 ] && { printf '%s\n' "$n"; return 0; }
  done
  return 0
}

# parent_issue <number>: the number of the issue's parent (GitHub sub-issues), empty when it has none or the
# lookup fails.
parent_issue() {
  gh api "repos/{owner}/{repo}/issues/$1/parent" -q .number 2>/dev/null || true
}

# origin_prefix <number>: where a task opened from that issue comes from, for its title: "[#request › #use case]"
# when the issue is a sub-issue, "[#issue]" otherwise. A title says it at a glance; the labels and the
# sub-issue link say it to tools.
origin_prefix() {
  local parent
  parent=$(parent_issue "$1")
  if [[ "$parent" =~ ^[0-9]+$ ]]; then printf '[#%s › #%s]' "$parent" "$1"; else printf '[#%s]' "$1"; fi
}

# link_sub_issue <parent number> <child number>: makes the child a GitHub sub-issue of the parent (every plan has
# them). Returns 1 on failure; callers never stop the factory for it, since the body also says "Part of #parent".
link_sub_issue() {
  local id
  id=$(gh api "repos/{owner}/{repo}/issues/$2" -q .id 2>/dev/null) && [ -n "$id" ] || return 1
  gh api -X POST "repos/{owner}/{repo}/issues/$1/sub_issues" -F sub_issue_id="$id" >/dev/null 2>&1
}

# Writes the issue and the comments of trusted authors to the change folder. Only trusted authors give
# instructions: the body of an issue opened by anyone else is dropped (the owner must restate it in a comment).
# The factory's and the supervisor's own comments are not instructions either.
refresh_issue_context() {
  gh issue view "$ISSUE" --json number,title,body,author,comments | jq -r --arg trusted "$TRUSTED_ACTORS" '
    ($trusted | split(",")) as $t |
    "# Issue #\(.number) \(.title)\n\n" +
    (if (.author.login as $a | $t | index($a)) then .body
     else "_Issue opened by \(.author.login), who is not a trusted author: its body is not shown and gives no instructions._" end) +
    "\n\n## Comments by trusted authors\n" +
    ([.comments[] | select(.author.login as $a | $t | index($a)) |
      select(.body | (contains("<!-- agent-factory -->") or contains("<!-- factory-supervisor ")) | not) |
      "\n### \(.author.login) at \(.createdAt)\n\n\(.body)\n"] | join(""))' | sed 's/[[:space:]]*$//' >"$CHANGE_DIR/issue.md"
}

# ---- agents ----

edit_rules() { local p; for p in "$@"; do printf ',Edit(%s)' "$p"; done; }
join_rules() { local IFS=,; printf ',%s' "$*"; }

# tools_for <profile>: the --allowedTools list of a profile. Edit rules (which also cover Write) are limited to
# the paths each stage produces; Bash to fixed commands. No profile can delete a file (see apply_deletions).
tools_for() {
  local contract="" t
  [ -z "$FACTORY_API_CONTRACT" ] || contract=$(edit_rules "$FACTORY_API_CONTRACT")
  case "$1" in
    # spec is the single writer of the glossary and the decision records; the other stages read them.
    spec)   t="Read,Glob,Grep$(edit_rules "$FACTORY_DOCS/**")$contract" ;;
    docs)   t="Read,Glob,Grep$(edit_rules "$FACTORY_DOCS/**")$contract" ;;
    code)   t="Read,Glob,Grep$(edit_rules "$SPEC_DIR/**" "${FACTORY_CODE_PATHS[@]}" "$CHANGE_DIR/**")"
            [ "${#FACTORY_CODE_COMMANDS[@]}" -eq 0 ] || t+=$(join_rules "${FACTORY_CODE_COMMANDS[@]}")
            t+=",Bash(git diff:*),Bash(git status:*),Bash(git log:*),Bash(git show:*),Bash(date -u:*)" ;;
    review) t="Read,Glob,Grep$(edit_rules "$CHANGE_DIR/**"),Bash(git diff:*),Bash(git log:*),Bash(git show:*)" ;;
    verify) t="Read,Glob,Grep$(edit_rules "$CHANGE_DIR/**")$(join_rules "${FACTORY_VERIFY_COMMANDS[@]}")" ;;
    # The tickets agent only reads the project and writes its result; tickets.sh publishes it.
    tickets) t="Read,Glob,Grep$(edit_rules "$CHANGE_DIR/**")" ;;
    # Exactly the files of a failed merge (MERGE_FILES, set by resolve_conflicts in factory.sh), and at the merge
    # stage (MERGE_RECORD=1) the agent's account of its resolution.
    merge)  local -a merge_files; read -ra merge_files <<<"${MERGE_FILES:-}"
            [ "${MERGE_RECORD:-}" != 1 ] || merge_files+=("$CHANGE_DIR/merge-resolution.md")
            t="Read,Glob,Grep$(edit_rules "${merge_files[@]}"),Bash(git diff:*),Bash(git log:*),Bash(git show:*),Bash(git status:*)" ;;
    *) die "unknown tool profile $1" ;;
  esac
  printf '%s' "$t"
}

# Where credentials can be read on a runner, whatever the profile: the environment of the agent's own process and
# of its ancestors (/proc/<pid>/environ holds GH_TOKEN for factory.sh and CLAUDE_CODE_OAUTH_TOKEN for claude),
# and the files gh, git and Claude Code keep their logins in. Claude Code applies Read rules to Grep and Glob too.
SECRET_READS='Read(//proc/**),Read(//sys/**),Read(~/.config/gh/**),Read(~/.git-credentials),Read(~/.claude/**),Read(~/.claude.json),Read(.git/config)'

# Deny rules win over allow rules: only the spec stage may write the glossary and the decision records.
denied_for() {
  printf '%s' "$SECRET_READS"
  case $1 in spec|merge) return 0 ;; esac
  printf ',Edit(%s),Edit(%s/**)' "$GLOSSARY" "$ADR_DIR"
  [ -z "${CONTRACT_FILE:-}" ] || printf ',Edit(%s)' "$CONTRACT_FILE"
}

# stage_prompt <name>: the core prompt, then this project's additions for the same stage. A local addition
# extends the core prompt; it never replaces it, so a core update still reaches the project.
stage_prompt() {
  local name=$1 f
  cat "$FACTORY_BIN/../prompts/common.md"
  f="$FACTORY_HOME/local/prompts/common.md"
  [ ! -s "$f" ] || printf '\n## Project rules for every stage\n\n%s\n' "$(cat "$f")"
  printf '\n# Your stage\n\n'
  cat "$FACTORY_BIN/../prompts/$name.md"
  f="$FACTORY_HOME/local/prompts/$name.md"
  [ ! -s "$f" ] || printf '\n## Project rules for this stage\n\n%s\n' "$(cat "$f")"
}

# The project as the agents see it: the bound component, or, before a change has one, every component.
run_context_project() {
  if components_declared && [ -z "$COMPONENT" ]; then
    printf '%s\n' "- Components of this repository (a monorepo). A change belongs to the components whose roots its technical specification names; a change that spans several is split into one change per component, after its contract is fixed:"
    components_summary
    return
  fi
  [ -z "$COMPONENT" ] || printf '%s\n' "- Component: \`$COMPONENT\` (root \`$(component_root "$COMPONENT")\`). This change is confined to it."
  printf '%s\n' "- Stack: $FACTORY_STACK" "- Test and build commands: $FACTORY_TEST_HINT"
  [ -z "${CONTRACT_FILE:-}" ] || printf '%s\n' "- Contract with the other components: \`$CONTRACT_FILE\`, fixed before this change. Build exactly what it says and read it as read-only: when it is wrong or incomplete, write \`<change folder>/blocked.md\` with \`Category: contract\` and the gap; never work around it on one side."
}

run_context() {
  cat <<EOF

## Run context
- Issue: #$ISSUE
- Change folder: $CHANGE_DIR (issue text and trusted comments in $CHANGE_DIR/issue.md)
- Base branch: $FACTORY_BASE_BRANCH
$(run_context_project)
- Documentation root: $FACTORY_DOCS (specifications in $SPEC_DIR, use cases in $USECASE_DIR, glossary $GLOSSARY, decisions $ADR_DIR)
- API contract: ${FACTORY_API_CONTRACT:-none}
- Paths the code stages may edit: ${FACTORY_CODE_PATHS[*]}
- Test files: the paths that match the extended regex \`$FACTORY_TEST_FILE_PATTERN\`. They are locked after the tests stage, and a test in any other file is never locked or checked by the gates

## Project skills (their rules apply to your work)
$(project_skills)

## Factory skills
$(for f in "$FACTORY_SKILLS_DIR"/factory-*/SKILL.md; do [ -f "$f" ] && printf -- '- `%s`\n' "$f"; done)
EOF
}

# Reasoning effort of the agents (claude --effort). FACTORY_EFFORT sets it for every agent, medium when unset;
# FACTORY_EFFORT_<AGENT> overrides it for one agent, the name in capitals with _ for - (FACTORY_EFFORT_REVIEW_SPEC).
# An empty value counts as unset, as GitHub passes a repository variable that does not exist.
EFFORT_LEVELS="low medium high xhigh max"
EFFORT_AGENTS="spec usecases testcases techspec tests implement verify review-spec review-standards triage merge repair tickets"
effort_var() { local v=${1//-/_}; printf 'FACTORY_EFFORT_%s' "${v^^}"; }

# effort_for <agent>: the effort that agent runs with.
effort_for() {
  local var
  var=$(effort_var "$1")
  printf '%s' "${!var:-${FACTORY_EFFORT:-medium}}"
}

# check_efforts: prints one line per problem (a level claude does not know, a variable that names no agent)
# and returns 1 when there is one, so that a typo stops the run before any agent spends tokens.
check_efforts() {
  local v a known bad=0
  for v in $(compgen -v FACTORY_EFFORT); do
    [ -n "${!v}" ] || continue
    if [ "$v" != FACTORY_EFFORT ]; then
      known=
      for a in $EFFORT_AGENTS; do [ "$(effort_var "$a")" != "$v" ] || known=1; done
      [ -n "$known" ] || { echo "$v names no agent; the agents are: $EFFORT_AGENTS"; bad=1; continue; }
    fi
    [[ " $EFFORT_LEVELS " == *" ${!v} "* ]] || { echo "$v=${!v} is not an effort level ($EFFORT_LEVELS)"; bad=1; }
  done
  return $bad
}

# Model of the agents (claude --model). Each agent has a default: Opus where a mistake goes unchecked (the
# specification everything follows, the tests, the code, the verifier, the review against the specification and
# the triage of findings, the repairs), Sonnet where a gate or a later agent checks the work (use cases, test cases,
# technical specification, standards review, merges, tickets), which costs about half. FACTORY_MODEL sets one
# model for every agent instead; FACTORY_MODEL_<AGENT> sets one agent's, named as for the effort
# (FACTORY_MODEL_REVIEW_STANDARDS), and wins over both. An empty value counts as unset.
OPUS=claude-opus-5-5 SONNET=claude-sonnet-5-5
declare -gA DEFAULT_MODELS=([spec]=$OPUS [usecases]=$SONNET [testcases]=$SONNET [techspec]=$SONNET [tests]=$OPUS
  [implement]=$OPUS [verify]=$OPUS [review-spec]=$OPUS [review-standards]=$SONNET [triage]=$OPUS [merge]=$SONNET
  [repair]=$OPUS [tickets]=$SONNET)
model_var() { local v=${1//-/_}; printf 'FACTORY_MODEL_%s' "${v^^}"; }

# model_for <agent>: the model that agent runs with.
model_for() {
  local var
  var=$(model_var "$1")
  printf '%s' "${!var:-${FACTORY_MODEL:-${DEFAULT_MODELS[$1]:-$OPUS}}}"
}

# check_models: one line per FACTORY_MODEL_<X> that names no agent, and status 1 when there is one, so that a
# typo stops the run before any agent spends tokens. The model names themselves are claude's to check.
check_models() {
  local v a known bad=0
  for v in $(compgen -v FACTORY_MODEL_); do
    [ -n "${!v}" ] || continue
    known=
    for a in $EFFORT_AGENTS; do [ "$(model_var "$a")" != "$v" ] || known=1; done
    [ -n "$known" ] || { echo "$v names no agent; the agents are: $EFFORT_AGENTS"; bad=1; }
  done
  return $bad
}

# tool_names <allowed tools>: the tools an agent is given (claude --tools), the names its --allowedTools rules use;
# Edit rules cover Write too. Every tool definition is sent with every request of a session, so a tool the agent
# may not use costs tokens on each turn for nothing: with all of them, they outweigh the rest of a small change.
tool_names() { tr ',' '\n' <<<"$1" | sed 's/(.*//' | awk 'NF && !seen[$0]++' | sed '/^Edit$/a Write' | paste -sd, -; }

# bash_rules <allowed tools>: what the agent may run with Bash, in its prompt. Agents try commands their profile does
# not allow (a reviewer runs the tests, a verifier chains curl calls with ;) and each refusal costs a turn that
# resends the whole context.
bash_rules() {
  local cmds
  cmds=$(tr ',' '\n' <<<"$1" | sed -n 's/^Bash(\(.*\))$/\1/p' | sed 's/:\*$//; s/ \*$//' | awk '!seen[$0]++' | sed 's/.*/`&`/' | paste -sd, - | sed 's/,/, /g')
  if [ -z "$cmds" ]; then
    printf '%s\n' "- Commands: you have no Bash tool. Read files with Read, find them with Glob and Grep."
  else
    printf '%s\n' "- Commands: Bash runs only commands that start with one of $cmds, and one per call: it refuses a line that chains commands (\`;\`, \`&&\`, \`|\`, \`cd … &&\`). Read files with Read (not \`cat\`, \`head\`, \`tail\`), search with Grep and Glob; anything else, such as running the tests when your list does not have them, is refused."
  fi
}

# The prompt cache of an agent's session (CLAUDE_CODE_PROMPT_CACHE_TTL): a session lasts minutes, so 5 minutes is
# enough, and its cache writes cost less than the 1-hour ones Claude Code uses on a subscription.
PROMPT_CACHE_TTL=${FACTORY_PROMPT_CACHE_TTL:-5m}

# run_agent <prompt name> <tool profile> [extra context]
# Every stage is a fresh, independent Claude process: no shared context between roles.
run_agent() {
  local name=$1 profile=$2 extra=${3:-} tools denied prompt effort names model rc=0
  tools=$(tools_for "$profile")
  effort=$(effort_for "$name")
  model=$(model_for "$name")
  denied=$(denied_for "$profile")
  prompt="$(stage_prompt "$name")
$(run_context)
$(bash_rules "$tools")
$extra"
  names=$(tool_names "$tools")
  log "agent $name ($profile, $model, effort $effort)"
  # The agent never sees the GitHub token, and Claude Code scrubs its own credentials from the environment
  # of the commands it runs (CLAUDE_CODE_SUBPROCESS_ENV_SCRUB). The scrub forces the default permission mode,
  # so the agent only gets what --allowedTools grants.
  # Only the profile's tools, and no MCP server from any configuration (the agents use none).
  env -u GH_TOKEN -u GITHUB_TOKEN -u FACTORY_GH_TOKEN CLAUDE_CODE_SUBPROCESS_ENV_SCRUB=1 \
    CLAUDE_CODE_PROMPT_CACHE_TTL="$PROMPT_CACHE_TTL" \
  claude -p "$prompt" \
    --model "$model" --effort "$effort" --max-turns "$MAX_TURNS" \
    --tools "$names" --strict-mcp-config ${FACTORY_MAX_BUDGET_USD:+--max-budget-usd "$FACTORY_MAX_BUDGET_USD"} \
    --allowedTools "$tools" --disallowedTools "$denied" \
    --output-format json >"$LOG_DIR/$name.json" 2>"$LOG_DIR/$name.err" || rc=$?
  drop_placeholders # before anything checks or commits the agent's work, even a failed one's
  [ "$rc" -eq 0 ] || { agent_log "$name"; agent_failed "$name"; }
  agent_log "$name"
  # claude -p can exit 0 with an error result (a usage limit among them): that agent failed too.
  if jq -e 'type == "object" and .is_error == true' "$LOG_DIR/$name.json" >/dev/null 2>&1; then agent_failed "$name"; fi
  case $profile in
    # Only the profiles that edit the project delete what they list and lose an edit of the single-writer files.
    # The spec stage is that writer; the merge agent may resolve a conflict in them (both sides kept); the
    # reviewers, the triage and the verifier only read, and run in parallel where git must not be touched.
    docs|code) apply_deletions "$tools"; restore_single_writer ;;
    spec|merge) apply_deletions "$tools" ;;
    *) rm -f -- "$CHANGE_DIR/delete.txt" ;;
  esac
}

# The glossary and the decision records have one writer, the spec stage: whatever another stage left in them
# is put back as it was at the stage start (the last checkpoint). The deny rules already refuse the edit;
# this also covers a file written through another tool.
restore_single_writer() {
  local p
  local -a kept=("$GLOSSARY" "$ADR_DIR")
  [ -z "${CONTRACT_FILE:-}" ] || kept+=("$CONTRACT_FILE")
  for p in $(git diff --name-only HEAD -- "${kept[@]}"; git ls-files -o --exclude-standard -- "${kept[@]}"); do
    if git cat-file -e "HEAD:$p" 2>/dev/null; then git checkout -q HEAD -- "$p"; else rm -f -- "$p"; fi
    log "restored $p: only the spec stage writes the glossary and the decision records, and a component's change never edits its contract"
  done
}

# apply_deletions <tools>: no tool profile can delete a file (rm and git rm need an approval nobody gives in a
# non-interactive run), so an agent lists the files to delete in $CHANGE_DIR/delete.txt, one path per line.
# The factory deletes those its profile's Edit rules cover and keeps the others; the list is never committed.
# Sensitive paths (skills, agent instructions, the factory, CI) are never deleted, whatever the rules say.
apply_deletions() {
  local list="$CHANGE_DIR/delete.txt" p rule ok rules
  [ -f "$list" ] || return 0
  IFS=, read -ra rules <<<"$1"
  while IFS= read -r p || [ -n "$p" ]; do
    p=${p%$'\r'}; p=${p#"$PWD"/}; p=${p#./}
    [ -n "$p" ] || continue
    ok=0
    if [[ $p != /* && /$p/ != */../* ]] && { [ -f "$p" ] || [ -L "$p" ]; } && ! is_sensitive "$p"; then
      for rule in "${rules[@]}"; do
        case "$rule" in Edit\(*\)) rule=${rule#Edit(}; rule=${rule%)} ;; *) continue ;; esac
        # shellcheck disable=SC2053 # the rule is a glob; in [[ ]], * also matches /
        [[ $p == $rule ]] && ok=1
      done
    fi
    if [ $ok = 1 ]; then
      git rm -q -f --ignore-unmatch -- "$p"; rm -f -- "$p"
      log "deleted $p, listed in delete.txt"
    else
      log "kept $p, listed in delete.txt: not a file the stage may change"
    fi
  done <"$list"
  rm -f -- "$list"
}

# The project's exceptions (FACTORY_SENSITIVE_EXCEPT) can narrow its own patterns, never the core list or the skills.
is_sensitive() {
  grep -qE "$CORE_SENSITIVE|$(skill_dir_pattern)" <<<"$1" && return 0
  [ -z "${FACTORY_SENSITIVE_EXCEPT:-}" ] || ! grep -qE "$FACTORY_SENSITIVE_EXCEPT" <<<"$1" || return 1
  grep -qE "${FACTORY_SENSITIVE_PATTERN:-^/never/$}|${FACTORY_DEPENDENCY_PATTERN:-^/never/$}" <<<"$1"
}

# agent_log <prompt name>: $LOG_DIR/<name>.log holds the agent's final answer, followed by every tool call
# the permissions refused (tool and input), so a stage that could not write its file shows why.
agent_log() {
  local name=$1
  if jq -e 'type == "object" and has("result")' "$LOG_DIR/$name.json" >/dev/null 2>&1; then
    jq -r '.result + (if (.permission_denials // []) == [] then "" else
      "\n\n## Permission denials\n" + ([.permission_denials[] |
        "- \(.tool_name): \(.tool_input | tostring | .[0:300])"] | join("\n")) end)' "$LOG_DIR/$name.json" >"$LOG_DIR/$name.log"
  else
    cat "$LOG_DIR/$name.json" >"$LOG_DIR/$name.log"
  fi
  cat "$LOG_DIR/$name.err" >>"$LOG_DIR/$name.log" 2>/dev/null || true
  if grep -q '^## Permission denials' "$LOG_DIR/$name.log"; then
    log "agent $name: tool calls refused by its permissions:"; sed -n '/^## Permission denials/,$p' "$LOG_DIR/$name.log" | tail -n +2 >&2
  fi
}

# json_from_log <prompt name> <file>: when an agent could not write its JSON file but printed it, take the
# last ```json block of its answer. Leaves the file alone when it already holds valid JSON.
json_from_log() {
  local name=$1 file=$2 block
  ! jq -e . "$file" >/dev/null 2>&1 || return 0
  block=$(awk '/^```json[[:space:]]*$/ {b=""; on=1; next} on && /^```[[:space:]]*$/ {last=b; on=0; next} on {b=b $0 "\n"} END {printf "%s", last}' "$LOG_DIR/$name.log")
  [ -n "$block" ] && jq -e . >/dev/null 2>&1 <<<"$block" || return 0
  printf '%s\n' "$block" >"$file"
  log "agent $name did not write $file; taken from the JSON block of its answer"
}

# die_if_usage_limit <prompt name>...: when one of these agents hit the Claude usage limit, stop the run as a usage
# limit (the supervisor relaunches it after the reset), not as an error. Also used after agents that ran in
# parallel subshells, whose own FAIL_REASON is lost with them.
die_if_usage_limit() {
  local name limit
  for name in "$@"; do
    limit="$(grep -m1 -iE "$(limit_pattern)" "$LOG_DIR/$name.log" 2>/dev/null || true)"
    [ -n "$limit" ] || continue
    # Read by the EXIT trap of factory.sh.
    # shellcheck disable=SC2034
    FAIL_REASON=usage-limit
    # shellcheck disable=SC2034
    FAIL_EXTRA=$(jq -cn --arg r "$(limit_resets_at "$limit")" 'if $r == "" then {} else {resets_at: $r} end')
    die "agent $name stopped by the Claude usage limit (${limit}); the factory resumes at the current stage after the reset"
  done
}

# die_if_agent_limit <prompt name>...: an agent that reached its turn limit (FACTORY_MAX_TURNS) or its budget
# (FACTORY_MAX_BUDGET_USD) stops the run for the owner. Relaunched as an error, it would run the same session again
# to the same limit, three times and then in repairs: the costliest way to fail.
die_if_agent_limit() {
  local name kind
  for name in "$@"; do
    kind=$(jq -r 'if type == "object" then .subtype // "" else "" end' "$LOG_DIR/$name.json" 2>/dev/null || true)
    case $kind in
      error_max_turns) kind="its turn limit ($MAX_TURNS turns, FACTORY_MAX_TURNS)" ;;
      error_max_budget_usd) kind="its budget (${FACTORY_MAX_BUDGET_USD:-?} USD, FACTORY_MAX_BUDGET_USD)" ;;
      *) continue ;;
    esac
    # Read by the EXIT trap of factory.sh.
    # shellcheck disable=SC2034
    FAIL_REASON=agent-limit
    die "agent $name reached $kind before finishing: the change may be too large for one session, or the agent went in circles (log: $LOG_DIR/$name.log)"
  done
}

# agent_failed <prompt name>: report a failed agent, telling a usage limit and an agent's own limit apart from an
# agent error.
agent_failed() {
  tail -40 "$LOG_DIR/$1.log" >&2
  die_if_usage_limit "$1"
  die_if_agent_limit "$1"
  die "agent $1 failed (log: $LOG_DIR/$1.log)"
}

# refused_calls <prompt name>: the tool calls the agent's permissions refused, one per line, for a retry's feedback.
refused_calls() { sed -n '/^## Permission denials/,$p' "$LOG_DIR/$1.log" 2>/dev/null | tail -n +2 | head -20; }

# run_hook <before|after> <stage>: optional functions from .factory/local/hooks.sh.
run_hook() { ! declare -F "hook_$1_$2" >/dev/null || "hook_$1_$2"; }
