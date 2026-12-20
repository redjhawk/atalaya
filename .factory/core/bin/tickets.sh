#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# Tickets of the agent factory: splits the owner's request into use-case issues, unattended.
#
#   .factory/core/bin/factory tickets <request issue>
#
# Started by factory-tickets.yml when the owner labels a request (FACTORY_TICKETS_LABEL, factory:tickets by
# default). An agent reads the request and writes the use cases to a file. It has no GitHub token and creates
# nothing. This script then publishes them with the token in GH_TOKEN, which must be the owner's
# (FACTORY_TOKEN). The use cases are then authored by a trusted author, like issues written by hand, and the
# factory uses their bodies as instructions. A token of another identity (the workflow's own GITHUB_TOKEN,
# whose issues are authored by github-actions) stops the run before the agent starts, and nothing is created.
#
# Each use case is labelled type:use-case, titled "[#<request>] <title>", starts with "Part of #<request>",
# lists its blockers in a "Blocked by" section and is a GitHub sub-issue of the request, as the
# factory-request skill does by hand. A request that already has sub-issues gets no new ones.
set -euo pipefail

FACTORY_BIN="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source "$FACTORY_BIN/lib.sh"

ISSUE=${1:-}
[[ "$ISSUE" =~ ^[0-9]+$ ]] || { sed -n '4p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
cd "$(git rev-parse --show-toplevel)"
load_config
for cmd in claude gh git jq; do command -v "$cmd" >/dev/null || die "$cmd is required"; done

efforts=$(check_efforts) || die "$efforts"
models=$(check_models) || die "$models"
# shellcheck disable=SC2034
MAX_TURNS=${FACTORY_TICKETS_MAX_TURNS:-60}
MAX_TICKETS=${FACTORY_TICKETS_MAX:-12}
REPO=$(gh repo view --json nameWithOwner -q .nameWithOwner)
TRUSTED_ACTORS=${FACTORY_TRUSTED_ACTORS:-${REPO%%/*}}
LOG_DIR=${FACTORY_LOG_DIR:-$(mktemp -d)}; mkdir -p "$LOG_DIR"
# The agent's context and output; never committed (.gitignore). lib.sh calls it the change folder.
CHANGE_DIR=.factory-tickets
OUT="$CHANGE_DIR/tickets.json"
export ISSUE CHANGE_DIR LOG_DIR

# The identity the issues will be authored by. GitHub Actions' own token cannot read /user, and any other
# identity outside FACTORY_TRUSTED_ACTORS would write issues the factory refuses to follow.
author=$(gh api user -q .login 2>/dev/null || true)
if [ -z "$author" ] || [[ ",$TRUSTED_ACTORS," != *",$author,"* ]]; then
  die "the token in GH_TOKEN belongs to ${author:-an app, not a user} (trusted authors: $TRUSTED_ACTORS). The factory ignores the bodies of issues by anyone else, so the use cases must be created with the owner's token: set the secret FACTORY_TOKEN (docs/GITHUB.md). No issue was created"
fi

request_author=$(gh issue view "$ISSUE" --json author -q .author.login)
[[ ",$TRUSTED_ACTORS," == *",$request_author,"* ]] || die "#$ISSUE was opened by $request_author, who is not a trusted author: its body gives no instructions, so it is not split"

existing=$(gh api "repos/$REPO/issues/$ISSUE/sub_issues?per_page=100" -q '[.[].number] | map("#\(.)") | join(" ")' 2>/dev/null || true)
if [ -n "$existing" ]; then
  printf '%s\n' "#$ISSUE already has sub-issues ($existing): no tickets created. Remove them first to split it again." | issue_comment
  log "#$ISSUE already has sub-issues: $existing"
  exit 0
fi

rm -rf "$CHANGE_DIR"; mkdir -p "$CHANGE_DIR"
refresh_issue_context
run_agent tickets tickets "- Request to split: #$ISSUE (text and trusted comments in $CHANGE_DIR/issue.md)
- At most $MAX_TICKETS use cases
- Write your result to $OUT"
json_from_log tickets "$OUT"

if jq -e 'type == "object" and (.questions | type == "string" and length > 0)' "$OUT" >/dev/null 2>&1; then
  printf '## Questions before splitting this request\n\n%s\n\n_Agent factory, tickets. Answer in a comment, then label the request again._\n' \
    "$(jq -r .questions "$OUT")" | issue_comment
  log "the request needs answers first; no tickets created"
  exit 0
fi
jq -e --argjson max "$MAX_TICKETS" '
  type == "object" and (.tickets | type == "array" and length > 0 and length <= $max) and
  all(.tickets | to_entries[]; . as $e |
    (.value.title | type == "string" and length > 0) and (.value.body | type == "string" and length > 0) and
    ((.value.depends_on // []) | type == "array" and all(.[]; type == "number" and . >= 1 and . <= $e.key)))' \
  "$OUT" >/dev/null 2>&1 || die "the tickets agent wrote no valid $OUT (see $LOG_DIR/tickets.log)"

ensure_type_label "$TYPE_REQUEST"
ensure_type_label "$TYPE_USE_CASE"
gh issue edit "$ISSUE" --add-label "$TYPE_REQUEST" >/dev/null 2>&1 || log "could not label #$ISSUE $TYPE_REQUEST"

# In dependency order: a use case's blockers come before it, so each "Blocked by" cites a real number.
numbers=() created=""
n=$(jq '.tickets | length' "$OUT")
for i in $(seq 0 $((n - 1))); do
  title=$(jq -r --argjson i "$i" '.tickets[$i].title' "$OUT")
  body="Part of #$ISSUE

$(jq -r --argjson i "$i" '.tickets[$i].body' "$OUT")"
  blockers=$(jq -r --argjson i "$i" '.tickets[$i].depends_on // [] | .[]' "$OUT" | while read -r d; do printf -- '- #%s\n' "${numbers[$((d - 1))]}"; done)
  [ -z "$blockers" ] || body+="

## Blocked by

$blockers"
  url=$(gh issue create --title "[#$ISSUE] $title" --label "$TYPE_USE_CASE" --body "$body") || die "could not create use case $((i + 1)) ($title): $url"
  numbers+=("${url##*/}")
  created+="- #${url##*/} $title${blockers:+ (blocked by $(tr '\n' ' ' <<<"$blockers" | sed 's/- //g; s/ *$//'))}"$'\n'
  link_sub_issue "$ISSUE" "${url##*/}" || log "could not make #${url##*/} a sub-issue of #$ISSUE"
done

printf '## Use cases of this request\n\n%s\n_Agent factory, tickets. Created with the owner'"'"'s token, so the factory follows their bodies. Launched by the supervisor'"'"'s queue, or one by one by dispatching the factory workflow with the issue number or `factory run <n>`._\n' \
  "$created" | issue_comment
log "created ${#numbers[@]} use case(s) of #$ISSUE: ${numbers[*]}"
