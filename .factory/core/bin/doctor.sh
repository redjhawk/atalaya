#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# Health check of the agent factory in this repository. Read-only: it reports and suggests, it changes nothing.
#
#   .factory/core/bin/factory doctor
#
# Exit status 1 when an error would stop a factory run, 0 otherwise (warnings included).
set -uo pipefail

FACTORY_BIN="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source "$FACTORY_BIN/lib.sh"
cd "$(git rev-parse --show-toplevel)" || exit 1

errors=0 warnings=0
ok()   { printf '  ok    %s\n' "$*"; }
warn() { printf '  warn  %s\n' "$*"; warnings=$((warnings + 1)); }
err()  { printf '  ERROR %s\n' "$*"; errors=$((errors + 1)); }
section() { printf '\n%s\n' "$*"; }
# folder_rules: one line per Claude Code rule Bash(<prefix>/:*) of the command settings, which matches no command
# under the folder, with its working form Bash(<prefix>/*).
folder_rules() {
  local s r all
  for s in FACTORY_CODE_COMMANDS FACTORY_VERIFY_COMMANDS; do
    declare -p "$s" >/dev/null 2>&1 || continue
    all="${s}[@]"
    for r in "${!all}"; do
      [[ $r =~ ^Bash\(([^()]+/):\*\)$ ]] && printf '%s: %s matches no command under the folder; write Bash(%s*)\n' "$s" "$r" "${BASH_REMATCH[1]}"
    done
  done
  return 0
}

section "Configuration"
if ( load_config ) >/dev/null 2>&1; then
  load_config >/dev/null 2>&1
  ok "$FACTORY_HOME/config.sh loads; base branch $FACTORY_BASE_BRANCH, docs in $FACTORY_DOCS/"
else
  err "$(load_config 2>&1 | tail -1)"; printf '\n%s error(s)\n' "$errors"; exit 1
fi
if [ -f "$FACTORY_HOME/config.example.sh" ]; then
  missing=$(comm -23 <(grep -oE 'FACTORY_[A-Z_]+' "$FACTORY_HOME/config.example.sh" | sort -u) <(grep -oE 'FACTORY_[A-Z_]+' "$FACTORY_HOME/config.sh" | sort -u) | tr '\n' ' ')
  [ -z "${missing// }" ] || warn "settings documented in config.example.sh that config.sh leaves at their default: $missing"
fi
# The top-level settings as config.sh sets them: with components declared, load_config has unset them.
# shellcheck source=/dev/null
while IFS= read -r line; do warn "$line"; done < <(source "$FACTORY_HOME/config.sh" >/dev/null 2>&1; folder_rules)
if components_declared; then
  ok "components: $(component_names | tr '\n' ' ')(a change is bound to those its technical specification names)"
  for c in $(component_names); do
    if ! out=$( ( activate_component "$c" ) 2>&1 ); then err "component $c: $(tail -1 <<<"$out" | sed 's/.*ERROR: //')"; continue; fi
    ( activate_component "$c"
      root=$(component_root "$c")
      [ -d "$root" ] || echo "warn	root $root does not exist"
      for p in "${FACTORY_CODE_PATHS[@]}"; do
        case $p in "$root"*) ;; *) echo "warn	FACTORY_CODE_PATHS entry $p is outside the root $root: its changes can edit another component" ;; esac
        case $p in *\**) q="${p%%\**}x" ;; *) q=$p ;; esac
        ! is_sensitive "$q" || echo "err	FACTORY_CODE_PATHS entry $p is a sensitive path"
      done
      for t in ${FACTORY_REQUIRED_TOOLS[@]+"${FACTORY_REQUIRED_TOOLS[@]}"}; do command -v "$t" >/dev/null || echo "err	$t not found"; done
      folder_rules | sed 's/^/warn	/'
      if declare -F project_start >/dev/null; then echo "ok	verify stage enabled"; else echo "ok	no project_start: no verify stage"; fi
    ) 2>/dev/null | while IFS=$'\t' read -r level msg; do printf '%s\t%s\n' "$level" "component $c: $msg"; done >"${TMPDIR:-/tmp}/doctor-components.$$"
    while IFS=$'\t' read -r level msg; do
      case $level in ok) ok "$msg" ;; warn) warn "$msg" ;; err) err "$msg" ;; esac
    done <"${TMPDIR:-/tmp}/doctor-components.$$"
    rm -f "${TMPDIR:-/tmp}/doctor-components.$$"
  done
fi
if ! components_declared; then
  for p in "${FACTORY_CODE_PATHS[@]}"; do
    case $p in *\**) q="${p%%\**}x" ;; *) q=$p ;; esac # a glob is checked through a path inside it
    is_sensitive "$q" && err "FACTORY_CODE_PATHS entry $p is a sensitive path: agents would edit what the factory never merges"
  done
  if declare -F project_start >/dev/null && ! declare -F project_ready >/dev/null; then
    warn "project_start without project_ready: the verify stage takes the system as up when project_start still runs after 3 seconds"
  fi
  declare -F project_start >/dev/null && ok "verify stage enabled (project_start defined)" || warn "verify stage disabled: define project_start (and project_ready) to drive the feature path on the running system"
fi
[ -z "$FACTORY_SKIP_STAGES" ] || ok "skipped stages: $FACTORY_SKIP_STAGES"
if problems=$(check_efforts); then
  overrides=$(for a in $EFFORT_AGENTS; do v=$(effort_var "$a"); [ -z "${!v:-}" ] || printf ' %s=%s' "$a" "${!v}"; done)
  ok "effort ${FACTORY_EFFORT:-medium} for every agent${overrides:+, except$overrides}"
else
  while IFS= read -r line; do err "$line"; done <<<"$problems"
fi
if problems=$(check_models); then
  ok "models: $(for a in $EFFORT_AGENTS; do printf '%s=%s ' "$a" "$(model_for "$a")"; done)"
else
  while IFS= read -r line; do err "$line"; done <<<"$problems"
fi

section "Tools"
for t in $(printf '%s\n' git jq gh claude sha256sum node ${FACTORY_REQUIRED_TOOLS[@]+"${FACTORY_REQUIRED_TOOLS[@]}"} | awk '!seen[$0]++'); do
  command -v "$t" >/dev/null && ok "$t" || err "$t not found"
done
if [ "$(uname -s)" = Linux ]; then
  for t in bwrap socat; do command -v "$t" >/dev/null && ok "$t (Claude Code sandbox)" || err "$t not found: the agents' Bash tool cannot run"; done
fi
command -v gh >/dev/null && { gh auth status >/dev/null 2>&1 && ok "gh is authenticated" || warn "gh is not authenticated (needed to run the factory locally)"; }

section "Repository"
if git var GIT_COMMITTER_IDENT >/dev/null 2>&1; then ok "git identity: $(git var GIT_COMMITTER_IDENT | sed 's/>.*/>/')"; else err "git has no identity: the factory cannot commit (set user.name and user.email)"; fi
git ls-remote --exit-code --heads origin "$FACTORY_BASE_BRANCH" >/dev/null 2>&1 && ok "origin/$FACTORY_BASE_BRANCH exists" || err "origin/$FACTORY_BASE_BRANCH not found (FACTORY_BASE_BRANCH)"
if gh auth status >/dev/null 2>&1; then
  labels=$(gh label list --limit 1000 --json name -q '.[].name' 2>/dev/null || true)
  grep -qxF "$FACTORY_SMALL_LABEL" <<<"$labels" && ok "label $FACTORY_SMALL_LABEL exists (small changes)" ||
    warn "label $FACTORY_SMALL_LABEL not found: small changes cannot be marked (gh label create $FACTORY_SMALL_LABEL; see docs/COSTS.md of the factory)"
  if [ -f .github/workflows/factory-tickets.yml ]; then
    t=${FACTORY_TICKETS_LABEL:-factory:tickets}
    grep -qxF "$t" <<<"$labels" && ok "label $t exists (factory-tickets.yml)" ||
      warn "label $t not found: factory-tickets.yml cannot be started (gh label create $t)"
  fi
  # The priority labels of requests (MoSCoW): created when missing, never edited.
  for l in must should could wont; do
    if grep -qxF "priority:$l" <<<"$labels"; then
      ok "label priority:$l exists (request priority)"
    elif gh label create "priority:$l" --color BFD4F2 --description "The priority of a request (MoSCoW)" >/dev/null 2>&1; then
      ok "label priority:$l created (request priority)"
    else
      warn "label priority:$l could not be created (gh label create priority:$l)"
    fi
  done
fi
for f in .github/workflows/factory.yml .github/workflows/factory-supervisor.yml .github/workflows/factory-repair.yml .github/workflows/factory-tickets.yml; do
  [ -f "$f" ] && ok "$f" || warn "$f missing: install with --with-github to run the factory from GitHub Actions"
done
if git config --local --get-regexp '^http\..*\.extraheader$' >/dev/null 2>&1 || git remote -v | grep -qE '://[^/@[:space:]]+@'; then
  err ".git/config holds a credential (an extraheader or a remote URL with a token): any agent can read it. Check out with persist-credentials: false"
else
  ok ".git/config holds no credential"
fi
grep -qF '.factory-repair/' .gitignore 2>/dev/null && ok ".gitignore ignores the repair context" || warn ".gitignore lacks .factory-repair/ (rerun the installer)"

section "GitHub (secrets and variables of the repository)"
if command -v gh >/dev/null && slug=$(gh repo view --json nameWithOwner,visibility -q '"\(.nameWithOwner) \(.visibility)"' 2>/dev/null); then
  read -r repo_name visibility <<<"$slug"
  if secrets=$(gh secret list -R "$repo_name" --json name -q '.[].name' 2>/dev/null); then
    for s in FACTORY_TOKEN CLAUDE_CODE_OAUTH_TOKEN; do
      grep -qx "$s" <<<"$secrets" && ok "secret $s" || err "secret $s missing: see docs/GITHUB.md of the factory"
    done
  else
    warn "cannot list the secrets of $repo_name (needs admin access): check FACTORY_TOKEN and CLAUDE_CODE_OAUTH_TOKEN by hand"
  fi
  vars=$(gh variable list -R "$repo_name" --json name,value -q '.[] | "\(.name)=\(.value)"' 2>/dev/null || true)
  [ -z "$vars" ] || ok "variables: $(tr '\n' ' ' <<<"$vars")"
  if [ "$visibility" != PUBLIC ] && ! grep -qx 'FACTORY_SUPERVISOR_LOOP=off' <<<"$vars" && ! grep -qx 'FACTORY_SUPERVISOR=off' <<<"$vars"; then
    warn "$repo_name is ${visibility,,}: the supervisor's loop costs about 37,000 Actions minutes a month there; set FACTORY_SUPERVISOR_LOOP=off"
  fi
else
  warn "gh cannot read this repository on GitHub: secrets and variables not checked"
fi

section "Instructions and skills (the factory reads them; it never edits or removes them)"
grep -q '<!-- factory:begin' AGENTS.md 2>/dev/null && ok "AGENTS.md has the factory block" || warn "AGENTS.md has no factory block (rerun the installer)"
n=$(project_skills | grep -c . || true)
if [ "$n" -gt 0 ]; then ok "$n project skill(s) listed in every agent prompt:"; project_skills | sed 's/^/          /'
else warn "no project skill to list, in: $FACTORY_SKILL_DIRS (FACTORY_SKILL_DIRS)"; fi
left=$(all_skills | awk -F'\t' '$3 != "" {print $2 " (" $3 ")"}' | tr '\n' ' ')
[ -z "$left" ] || ok "left out of the prompts: $left"
for f in "$FACTORY_SKILLS_DIR"/factory-*/SKILL.md; do [ -f "$f" ] && ok "factory skill $f"; done
for f in "$FACTORY_HOME"/local/prompts/*.md; do
  [ -f "$f" ] || continue
  s=$(basename "$f" .md)
  if [ -f "$FACTORY_BIN/../prompts/$s.md" ]; then ok "local addition to prompt $s"; else warn "$f extends no core prompt (no $s.md in core/prompts)"; fi
done

section "Installation"
manifest="$FACTORY_HOME/manifest.tsv"
if [ -f "$manifest" ]; then
  ok "factory $(cat "$FACTORY_BIN/../VERSION" 2>/dev/null) ($(sed -n 's/^# source //p' "$manifest"))"
  modified=$(awk -F'\t' '!/^#/ && $1 == "file" {print $2 "\t" $3}' "$manifest" | while IFS=$'\t' read -r p h; do
    [ -f "$p" ] && [ "$(sha256sum "$p" | cut -d' ' -f1)" != "$h" ] && echo "$p"; done)
  [ -z "$modified" ] && ok "no managed file was edited locally" ||
    warn "managed files edited locally (updates keep them and write <file>.factory-new): $(tr '\n' ' ' <<<"$modified")"
  pending=$(git ls-files -o --exclude-standard | grep '\.factory-new$' || true)
  [ -z "$pending" ] || warn "updates waiting for a human merge: $(tr '\n' ' ' <<<"$pending")"
else
  warn "no $manifest: not installed by install.sh?"
fi

printf '\n%s error(s), %s warning(s)\n' "$errors" "$warnings"
[ "$errors" -eq 0 ]
