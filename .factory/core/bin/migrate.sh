#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# One-off migrations of a repository's GitHub data to what a newer factory version expects.
#
#   .factory/core/bin/factory migrate titles [--apply] [--all]
#
# titles (0.4.0): prefixes the title of every issue that has a parent with where it comes from, as the factory and
# /factory-request title new ones: a use case "[#<request>] …", a technical task "[#<request> › #<use case>] …"
# (or "[#<use case>] …" when the use case has no request). The parent is the GitHub sub-issue parent; for a review
# follow-up opened before 0.3.0, which is not a sub-issue, it is the issue named in its body (the change folder
# issue-<n>), and --apply also makes it a sub-issue of that issue. Titles that already start with "[#" are left as
# they are, so running it again changes nothing. Without --apply it only prints the plan. Open issues only,
# unless --all.
set -euo pipefail
FACTORY_BIN="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source "$FACTORY_BIN/lib.sh"

usage() { sed -n '5,13p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
what=${1:-}; [ $# -eq 0 ] || shift
[ "$what" = titles ] || usage
apply="" state=open
for a in "$@"; do
  case $a in --apply) apply=1 ;; --all) state=all ;; *) usage ;; esac
done

# The issue a follow-up of 0.2 came from: "From review finding R1-01 on #12 (`docs/changes/…-issue-11-…/followups.md`)".
followup_origin() {
  sed -n 's/.*From review finding [^ ]* on #[0-9]* (`[^`]*-issue-\([0-9][0-9]*\)-.*/\1/p' <<<"$1" | head -1
}

changed=0 seen=0
while IFS=$'\t' read -r number title; do
  seen=$((seen + 1))
  [[ "$title" != "[#"* ]] || continue
  body=$(gh issue view "$number" --json body -q .body 2>/dev/null || true)
  parent=$(parent_issue "$number") link=""
  if ! [[ "$parent" =~ ^[0-9]+$ ]]; then
    parent=$(followup_origin "$body") link=1
  fi
  [[ "$parent" =~ ^[0-9]+$ ]] && [ "$parent" != "$number" ] || continue
  new="$(origin_prefix "$parent") $title"
  printf '#%s: %s\n   → %s%s\n' "$number" "$title" "$new" "${link:+ (and a sub-issue of #$parent)}"
  changed=$((changed + 1))
  [ -n "$apply" ] || continue
  gh issue edit "$number" --title "$new" >/dev/null || die "could not retitle #$number"
  [ -z "$link" ] || link_sub_issue "$parent" "$number" || log "could not make #$number a sub-issue of #$parent"
done < <(gh issue list --state "$state" --limit 1000 --json number,title -q '.[] | "\(.number)\t\(.title)"')

if [ -n "$apply" ]; then echo "$changed of $seen issues retitled."
else echo "$changed of $seen issues would be retitled. Run again with --apply to do it."; fi
