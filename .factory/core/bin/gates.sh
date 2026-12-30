# Deterministic gates between stages. An agent saying "done" is not enough: these checks decide.
# Each gate prints why it failed and returns non-zero. Sourced by factory.sh after lib.sh and load_config.
# A project adds checks to any gate with a function local_<gate> in .factory/local/gates.sh: it runs after
# the core gate passes, and can only make the gate stricter.
# shellcheck shell=bash

functional_files() { changed_files "$SPEC_DIR/*/functional.md"; }

# A line defines a requirement when an FR ID is its first token: a table row "| FR-X-001 |", a list
# item "- FR-X-001" / "- **FR-X-001**", or a heading "### FR-X-001". IDs cited elsewhere in a line
# (cross-references such as "see FR-OTHER-013") are not definitions.
FR_DEFINITION='^[[:space:]]*(\|[[:space:]]*|[-*][[:space:]]+(\*\*)?|#+[[:space:]]+)FR-[A-Z0-9-]+-[0-9]{3}'

requirement_ids() { # FR IDs this change defines or modifies: definition lines added since the base branch
  local base untracked
  base=$(git merge-base "origin/$FACTORY_BASE_BRANCH" HEAD)
  untracked=$(git ls-files -o --exclude-standard -- "$SPEC_DIR/*/functional.md")
  { git diff -U0 "$base" -- "$SPEC_DIR/*/functional.md" | sed -n 's/^+//p'
    # shellcheck disable=SC2086
    [ -z "$untracked" ] || cat $untracked
  } | { grep -oE "$FR_DEFINITION" || true; } | { grep -oE 'FR-[A-Z0-9-]+-[0-9]{3}$' || true; } | sort -u
}

test_files() { changed_files | grep -E "$FACTORY_TEST_FILE_PATTERN" || true; }

# Paths this change modifies outside documentation and tests, i.e. its implementation (and test stubs).
production_paths() {
  changed_paths | grep -Ev "^$FACTORY_DOCS/" | { if [ -n "$FACTORY_API_CONTRACT" ]; then grep -vxF "$FACTORY_API_CONTRACT"; else cat; fi; } |
    grep -Ev "$FACTORY_TEST_FILE_PATTERN" || true
}

# Tests run code written by agents: never with the GitHub or Claude credentials in the environment.
run_all_tests() {
  ( unset -v GH_TOKEN GITHUB_TOKEN FACTORY_GH_TOKEN CLAUDE_CODE_OAUTH_TOKEN ANTHROPIC_API_KEY DEV_TOKEN
    project_tests )
}

# Files the gates execute (test configuration): always locked with the tests, even when unchanged.
lock_files() {
  { test_files
    local g; for g in "${FACTORY_LOCKED_EXTRA[@]}"; do compgen -G "$g" || true; done
  } | sort -u
}

# After the factory merges the base branch (sync_base in factory.sh): the same locked files, plus the
# always-locked ones the merge may have added, hashed again with their merged content.
relock_tests() {
  local lock="$CHANGE_DIR/tests.lock" f
  { awk '{print $2}' "$lock"; lock_files | grep -vE "$FACTORY_TEST_FILE_PATTERN" || true; } | sort -u |
    while IFS= read -r f; do [ ! -e "$f" ] || printf '%s\n' "$f"; done | xargs -r sha256sum >"$lock.new"
  mv "$lock.new" "$lock"
}

# The commit the test files are compared with: the TDD red commit, or a later merge of the base branch that
# the factory made before an implementation round. Agents cannot commit, so only the factory (or a human)
# creates commits with these subjects.
test_ref() {
  git log -1 --format=%H --grep="^test: failing tests for #$ISSUE (TDD red)" \
    --grep="^chore(factory): merge $FACTORY_BASE_BRANCH into #$ISSUE (tests relocked)" HEAD
}

# implement_start: the commit the implement stage started from (IMPLEMENT_START, set by stage_implement in
# factory.sh), so an owner's commit made after the TDD red commit counts; the test reference when it is not set.
implement_start() {
  if [ -n "${IMPLEMENT_START:-}" ]; then printf '%s\n' "$IMPLEMENT_START"; else test_ref; fi
}

# run_gate <gate>: the core gate, then the project's stricter local_<gate> when it exists.
run_gate() {
  "$1" || return 1
  ! declare -F "local_$1" >/dev/null || "local_$1"
}

gate_spec() {
  [ -n "$(functional_files)" ] || { echo "no $SPEC_DIR/<subject>/functional.md changed"; return 1; }
  [ -n "$(requirement_ids)" ] || { echo "functional specs define no FR-<SUBJECT>-NNN requirement"; return 1; }
  if verify_enabled && [ ! -s "$CHANGE_DIR/feature-path.md" ] && [ ! -s "$CHANGE_DIR/no-feature-path.md" ]; then
    echo "$CHANGE_DIR/feature-path.md missing (or no-feature-path.md with the reason): the verify stage drives it"; return 1
  fi
}

gate_usecases() {
  [ -f "$CHANGE_DIR/no-use-cases.md" ] && return 0
  local files f
  files=$(changed_files "$USECASE_DIR/" | grep -v README.md || true)
  [ -n "$files" ] || { echo "no use case written under $USECASE_DIR/ (or $CHANGE_DIR/no-use-cases.md with the reason)"; return 1; }
  for f in $files; do grep -qE 'FR-[A-Z0-9-]+-[0-9]{3}' "$f" || { echo "$f does not reference any FR ID"; return 1; }; done
}

gate_testcases() {
  local cases="$CHANGE_DIR/testcases.md" id missing=0
  [ -f "$cases" ] || { echo "$cases missing"; return 1; }
  grep -qE 'TC-[0-9]{3}' "$cases" || { echo "no TC-NNN test case in $cases"; return 1; }
  for id in $(requirement_ids); do
    grep -q "$id" "$cases" || { echo "requirement $id has no test case"; missing=1; }
  done
  # One side of a contract: its tests come from the contract's examples, so a side that drifts fails its own suite.
  if [ -n "${CONTRACT_FILE:-}" ] && ! grep -E 'TC-[0-9]{3}' "$cases" | grep -qi contract; then
    echo "no test case is a contract test: derive at least one TC-NNN from the examples of $CONTRACT_FILE and say \"contract\" in it"; missing=1
  fi
  return $missing
}

gate_techspec() {
  local f missing=0
  for f in $(functional_files); do
    [ -f "$(dirname "$f")/technical.md" ] || { echo "$(dirname "$f")/technical.md missing"; missing=1; }
  done
  [ $missing = 0 ] || return 1
  components_declared || return 0
  local named
  named=$(change_components)
  [ -n "$named" ] || { echo "the technical specification names no path under a component root ($(for c in $(component_names); do printf '%s ' "$(component_root "$c")"; done)): name the files to change"; return 1; }
  [ "$(wc -l <<<"$named")" -gt 1 ] || return 0
  # Spans several components: a complete contract first, so each side can be built and tested on its own.
  local contracts open
  contracts=$(contract_files)
  [ -n "$contracts" ] || { echo "the change spans the components $(tr '\n' ' ' <<<"$named")but writes no contract: write $SPEC_DIR/<subject>/contract.md (or an OpenAPI or JSON Schema contract.* file) with every endpoint or message, its fields and types, status codes and errors, ordering and idempotency rules, and examples"; return 1; }
  # shellcheck disable=SC2086
  open=$(grep -nHiE "$CONTRACT_OPEN_POINTS" $contracts || true)
  [ -z "$open" ] || { printf '%s\n' "$open"; echo "the contract has open points (above): settle them, or ask the owner in questions.md"; return 1; }
}

# Markers of an unfinished contract: a gap goes to the owner before any component builds on it.
CONTRACT_OPEN_POINTS='\bTBD\b|\bTODO\b|\bFIXME\b|to be (decided|defined|confirmed|determined)|\?\?\?|<type>|type:[[:space:]]*$'

# The technical specifications of this change.
technical_files() { local f; for f in $(functional_files); do [ ! -f "$(dirname "$f")/technical.md" ] || printf '%s\n' "$(dirname "$f")/technical.md"; done; }

# change_components: the components whose roots the technical specifications of this change name.
change_components() {
  # shellcheck disable=SC2046
  components_named $(technical_files)
}

# contract_files: the contracts this change writes: <subject>/contract.* next to the specifications, or the API contract.
contract_files() {
  changed_files "$SPEC_DIR/*/contract.*"
  [ -z "$FACTORY_API_CONTRACT" ] || changed_files "$FACTORY_API_CONTRACT"
}

# TDD red: every test case is automated and the suite fails before the implementation exists.
gate_red() {
  if [ -f "$CHANGE_DIR/no-tests.md" ]; then echo "no-tests.md present: red phase skipped"; return 0; fi
  local files id missing=0
  files=$(test_files)
  [ -n "$files" ] || { echo "no test file changed"; return 1; }
  for id in $(grep -oE 'TC-[0-9]{3}' "$CHANGE_DIR/testcases.md" | sort -u); do
    # shellcheck disable=SC2086
    grep -q "$id" $files || { echo "test case $id is not referenced by any changed test"; missing=1; }
  done
  [ $missing = 0 ] || return 1
  # Project checks on the new tests before they are locked (formatting, the test runner lists them...).
  project_red_checks "$files" || return 1
  if run_all_tests; then echo "the tests pass before implementing: they do not test the new behaviour"; return 1; fi
  lock_files | xargs -r sha256sum >"$CHANGE_DIR/tests.lock"
  echo "red confirmed; tests locked in tests.lock"
}

# TDD green: the locked tests are untouched and the whole suite passes.
# The lock is read from the test reference commit (test_ref), not from the working tree the agent can edit.
gate_green() {
  local commit lock
  commit=$(test_ref)
  [ -n "$commit" ] || { echo "no TDD red commit found for #$ISSUE"; return 1; }
  if lock=$(git show "$commit:$CHANGE_DIR/tests.lock" 2>/dev/null) && [ -n "$lock" ]; then
    sha256sum --quiet -c - <<<"$lock" || { echo "locked tests were modified by the implementation"; return 1; }
    cmp -s <(printf '%s\n' "$lock") "$CHANGE_DIR/tests.lock" || { echo "tests.lock was modified by the implementation"; return 1; }
  elif ! git cat-file -e "$commit:$CHANGE_DIR/no-tests.md" 2>/dev/null; then
    echo "tests.lock missing or empty in the TDD red commit $commit"; return 1
  fi
  # Any test file (new or pre-existing) changed after the reference commit fails: tests cannot be weakened.
  local touched
  touched=$({ git diff --name-only "$commit" --; git ls-files -o --exclude-standard; } | grep -E "$FACTORY_TEST_FILE_PATTERN" | sort -u || true)
  [ -z "$touched" ] || { echo "test files changed after the TDD red commit:"; echo "$touched"; return 1; }
  # The requirement lines come last, so the tail of the output that the retry and the stop quote keeps them.
  local rc=0
  run_all_tests || rc=1
  requirements_kept || rc=1
  return $rc
}

# ---- requirements kept by the implementation ----

# A requirement line: an FR or TS ID is its first token, after the same markup as FR_DEFINITION.
REQUIREMENT_DEFINITION='^[[:space:]]*(\|[[:space:]]*|[-*][[:space:]]+(\*\*)?|#+[[:space:]]+)(FR|TS)-[A-Z0-9-]+-[0-9]{3}'

# requirement_entries < file: "<ID><TAB>filled|empty" per requirement line; empty when nothing is left on the line
# once the ID, the markup (| - * # : backticks) and whitespace are removed.
requirement_entries() {
  local line rest c id_re='((FR|TS)-[A-Z0-9-]+-[0-9]{3})$'
  while IFS= read -r line || [ -n "$line" ]; do
    [[ $line =~ $REQUIREMENT_DEFINITION ]] || continue
    rest=${line:${#BASH_REMATCH[0]}}
    [[ ${BASH_REMATCH[0]} =~ $id_re ]]
    rest=${rest//[[:space:]]/}
    for c in '|' '-' '*' '#' ':' '`'; do rest=${rest//"$c"/}; done
    printf '%s\t%s\n' "${BASH_REMATCH[1]}" "$([ -n "$rest" ] && echo filled || echo empty)"
  done
}

# start_specifications: the specifications of this change when the implement stage started (implement_start): the
# functional specifications it adds or modifies, and the technical specification next to each.
start_specifications() {
  local ref base f
  ref=$(implement_start)
  base=$(git merge-base "origin/$FACTORY_BASE_BRANCH" "$ref")
  for f in $(git diff --name-only --diff-filter=AM "$base" "$ref" -- "$SPEC_DIR/*/functional.md"); do
    printf '%s\n' "$f"
    ! git cat-file -e "$ref:$(dirname "$f")/technical.md" 2>/dev/null || printf '%s\n' "$(dirname "$f")/technical.md"
  done
}

# requirements_kept: fails, naming each, when a requirement of the change filled at the start of the implement stage
# is now on no requirement line of the specifications (deleted) or only on emptied ones. A requirement may move.
requirements_kept() {
  local ref files f current id state found out="" seen=" "
  ref=$(implement_start)
  [ -n "$ref" ] || return 0
  files=$(start_specifications)
  [ -n "$files" ] || return 0
  current=$(for f in $(compgen -G "$SPEC_DIR/*/functional.md" || true) $(compgen -G "$SPEC_DIR/*/technical.md" || true); do
    requirement_entries <"$f" | sed "s|\$|	$f|"
  done)
  for f in $files; do
    while IFS=$'\t' read -r id state; do
      [ "$state" = filled ] || continue
      case $seen in *" $id "*) continue ;; esac
      seen+="$id "
      found=$(awk -F'\t' -v id="$id" '$1 == id {print $2 "\t" $3}' <<<"$current")
      if [ -z "$found" ]; then out+="requirement $id was deleted from $f"$'\n'
      elif ! grep -q '^filled' <<<"$found"; then out+="requirement $id was emptied in $(head -1 <<<"$found" | cut -f2)"$'\n'
      fi
    done < <(git show "$ref:$f" | requirement_entries | sort)
  done
  [ -n "$out" ] || return 0
  printf '%s' "$out"
  echo "only the owner removes or changes a requirement: build it, or report it in blocked.md (dependency or conflict)"
  return 1
}

# Verify: the agent's report is valid and holds no blocking finding.
gate_verify() {
  local report="$CHANGE_DIR/verify.json"
  jq -e 'type == "object" and (.steps | type == "array") and (.findings | type == "array") and
    all(.findings[]; (.blocking | type == "boolean") and (.body | type == "string"))' "$report" >/dev/null 2>&1 ||
    { echo "$report is not a valid verify report"; return 1; }
  if jq -e 'any(.steps[]; .status != "pass") or any(.findings[]; .blocking)' "$report" >/dev/null; then
    echo "the feature path failed or raised a blocking finding"; return 1
  fi
}

sensitive_files() { changed_paths | while IFS= read -r p; do ! is_sensitive "$p" || printf '%s\n' "$p"; done; }

# One-way doors: changes that are expensive or impossible to undo after the merge (schema migrations, data
# deletion). The factory never merges them on its own; a human looks first.
one_way_changes() {
  local base
  base=$(git merge-base "origin/$FACTORY_BASE_BRANCH" HEAD)
  changed_paths | grep -E "$FACTORY_ONE_WAY_PATHS" | sed 's/$/ (path)/' || true
  git diff -U0 "$base" -- . ":(exclude)$FACTORY_DOCS" | awk '/^\+\+\+ b\// {f=substr($0,7)} /^\+[^+]/ {print f "\t" substr($0,2)}' |
    grep -iE "$FACTORY_ONE_WAY_PATTERN" | cut -f1 | sort -u | grep -vE "$FACTORY_TEST_FILE_PATTERN" | sed 's/$/ (content)/' || true
}

# ---- reviews ----

# merge_reviews <round> <out> <axis file>...: one array with ids R<round>-NN and the axis of each finding.
merge_reviews() {
  local round=$1 out=$2; shift 2
  jq -s --arg r "$round" '[.[] | select(type == "array") | .[]] | to_entries |
    map(.value + {id: ("R" + $r + "-" + ((.key + 1) | tostring | if length < 2 then "0" + . else . end))})' "$@" >"$out"
}

# Fails closed: exactly one decision per review id, boolean blocking, safe ids, who fixes a blocking finding (the code
# or the tests), a follow-up only when it is worth one: an issue needs the concrete consequence of leaving it, a
# note needs its text.
validate_triage() { # validate_triage <review> <triage>
  jq -e --slurpfile r "$1" '
    type == "array" and
    ([.[].id] | sort) == ([$r[0][].id] | sort) and
    ([.[].id] | length) == ([.[].id] | unique | length) and
    all(.[]; (.id | type == "string" and test("^R[0-9]+-[0-9]+$")) and (.blocking | type == "boolean") and
             (.reason | type == "string") and
             ((.blocking | not) or ((.fix // "") | IN("code", "tests"))) and
             (.blocking or
              ((.followup // "") as $f |
               ($f == "none") or
               ($f == "note" and (.todo | type == "string" and length > 0)) or
               ($f == "issue" and (.consequence | type == "string" and length > 0) and
                (.title | type == "string" and length > 0) and (.todo | type == "string" and length > 0)))))' \
    "$2" >/dev/null 2>&1 || { log "triage $2 must hold one valid decision for every id in $1"; return 1; }
}
