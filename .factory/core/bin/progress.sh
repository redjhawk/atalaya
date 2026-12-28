# The progress comment of an issue (#87): one comment, edited at every change of a stage's state, that lists the
# stages of the change with their states and the links to the runs that ran them.
# Sourced by factory.sh after lib.sh; not executable alone. Its functions never stop the run.
# shellcheck shell=bash
#
# The comment is its own store, so any later run, on any machine, continues from it:
#   <!-- agent-factory -->
#   <!-- factory-progress {"v":1,"sections":[{"heading":"Round 1","from":"spec","stages":[{"name":"spec",...}]}]} -->
#   ## Progress of this change
#   ### Round 1
#   <one line per stage>
# A stage: name, state (pending running passed failed stopped skipped), attempt, round, run, url, reason (why it
# failed or is skipped), detail (the last lines of a failed gate's output), secs (the seconds of its finished
# attempts in the section; null when one of them is unknown), t0 (the epoch second its running attempt started) and
# an optional note (what the stage did in the section besides its agent, such as files merged keeping both sides; it
# stays through the stage's later attempts in the section).
# The last section is the current one.
# An optional `back` {stage, after} records a stop that moved the change back, for the run that resumes it.

PROGRESS_STARTED=""
PROGRESS_DETAIL="" # set before stop_for_user when a gate failed: the lines the stop comment quotes

# The jq definitions every update uses. $stages (the stage names in order), $skips (stage → skip reason, from
# skip_reason), $run and $url (this run) come from progress_update; so does the named argument now (the epoch
# seconds of runsum_now, empty when unknown), read through $ARGS so that the renderer needs no argument.
# shellcheck disable=SC2016 # jq, not shell
PROGRESS_JQ='
def clock: ($ARGS.named.now // "") | (tonumber? // null);
def closet:
  if .state == "running" then
    .secs = (if (.secs | type) == "number" and (.t0 | type) == "number" and (clock | type) == "number"
      then .secs + ([0, clock - .t0] | max) else null end)
    | .t0 = null
  else . end;
def dur:
  floor as $s
  | if $s < 60 then "\($s)s"
    elif $s < 3600 then "\($s / 60 | floor)m"
    else (($s % 3600) / 60 | floor) as $m | "\($s / 3600 | floor)h \(if $m < 10 then "0" else "" end)\($m)m" end;
def blank($n): {name: $n, state: "pending", attempt: 0, round: 0, run: "", url: "", reason: "", detail: "", secs: 0};
def section($from; $heading):
  {heading: $heading, from: $from, stages: (($stages | index($from)) as $i | if $i == null then [] else $stages[$i:] | map(blank(.)) end)};
def lastsec(f): .sections[(.sections | length) - 1] |= f;
def settle($s): .sections |= map(.stages |= map(if .state == "running" then closet | .state = $s else . end));
def refresh: lastsec(.stages |= map(
  if .state == "pending" and $skips[.name] != null then .state = "skipped" | .reason = $skips[.name]
  elif .state == "skipped" and .reason != "not reached" then
    (if $skips[.name] != null then .reason = $skips[.name] else .state = "pending" | .reason = "" end)
  else . end));
def done_before($st):
  (.sections[(.sections | length) - 1].stages | map(.name) | index($st)) as $i
  | if $i == null then . else lastsec(.stages |= (to_entries | map(
      if .key < $i and .value.state != "skipped" and .value.state != "passed"
      then .value |= (.state = "passed" | .reason = "" | .detail = "") else . end) | map(.value))) end;
def initial: {v: 1, sections: [section("spec"; "Round 1")]};
def back($stage; $heading):
  settle("passed")
  | lastsec(.stages |= map(if .state == "pending" then .state = "skipped" | .reason = "not reached" else . end))
  | .sections += [section($stage; $heading)]
  | del(.back);
def reconcile($st; $r):
  .sections |= map(.stages |= map(if .state == "running" then .secs = null else . end)) # left by a run that died
  | settle("stopped")
  | (if .back.stage == $st then .back.after // "" else "" end) as $after
  | (.sections[(.sections | length) - 1].stages) as $last
  | ($last | map(.name) | index($st)) as $i
  | if ($stages | index($st)) == null then del(.back)
    elif $i == null or ($last[$i].state == "passed"
      and any($last[$i + 1:][]; .state == "passed" or .state == "failed" or .state == "stopped"))
    then back($st; "Round \($r) · back to \($st)\($after)")
    else del(.back) end;
def running($n; $a; $r):
  settle("passed")
  | lastsec(.stages |= map(if .name == $n
      then (if .state == "pending" then .secs = 0 else . end)
        | .state = "running" | .attempt = $a | .round = $r | .run = $run | .url = $url | .reason = "" | .detail = ""
        | .t0 = clock
      else . end));
def note($t):
  lastsec(.stages |= map(if .state == "running"
    then .note = (if (.note // "") == "" then $t else .note + "; " + $t end) else . end));
def restart($n; $hold):
  lastsec(.stages |= map(if .name == $n and .state == "running"
    then .t0 = (if $hold then null else clock end) else . end));
def stage_end($n):
  lastsec(.stages |= map(if .name == $n and .state == "running"
    then closet | (if $skips[$n] != null then .state = "skipped" | .reason = $skips[$n] | .run = "" | .url = "" else .state = "passed" end)
    else . end));
def last30: rtrimstr("\n") | split("\n") | .[-30:] | map(.[0:300]) | join("\n");
def stop($s; $t; $d):
  .sections |= map(.stages |= map(if .state == "running"
    then closet | .state = $s | .reason = $t | .detail = ($d | last30) else . end));
def finish:
  refresh
  | lastsec(.stages |= map(if .state == "pending" then .state = "skipped" | .reason = "not reached" else . end))
  | settle("passed");
def mdline($shown):
  (if (.url // "") != "" then "[\(.name)](\(.url))" else .name end) as $l
  | (if (.reason // "") != "" then " " + .reason else "" end) as $why
  | (if (.secs | type) == "number" then " (\(.secs | dur))" else "" end) as $d
  | if $shown == "pending" then "⬜ \(.name)"
    elif $shown == "running" then "🔄 **\($l)** attempt \(.attempt) · round \(.round)"
    elif $shown == "passed" then "✅ \($l)\($d)"
    elif $shown == "failed" then "❌ \($l)\($d)\($why)"
    elif $shown == "stopped" then "⏸ \($l)\($d)"
    else "~~\(.name)~~\($why)" end;
def block:
  if .state == "failed" and (.detail // "") != "" then
    (([.detail | scan("`+") | length] | max // 0) + 1) as $m
    | ([range(if $m > 3 then $m else 3 end)] | map("`") | join("")) as $f
    | "\n<details><summary>Last lines of the output</summary>\n\n\($f)\n\(.detail)\n\($f)\n\n</details>\n\n"
  else "" end;
def render:
  ([.sections | to_entries[] | .key as $i | .value.stages | to_entries[] | select(.value.state == "running") | [$i, .key]]
    | last) as $running
  | "<!-- agent-factory -->\n<!-- factory-progress " + (tojson | gsub("<"; "\\u003c") | gsub(">"; "\\u003e")) + " -->\n"
  + "## Progress of this change\n"
  + ([.sections | to_entries[] | .key as $i
      | "\n### \(.value.heading)\n\n"
      + ([.value.stages | to_entries[] | .key as $j | .value
          | (if .state == "running" and [$i, $j] != $running then "stopped" else .state end) as $shown
          | mdline($shown) + "  \n" + (if (.note // "") != "" then "  ↳ _\(.note)_  \n" else "" end) + block]
          | join(""))] | join(""));
def progress_of:
  [.[] | select(.body | type == "string")
    | select(.body | split("\n") | (((.[0] // "") | sub("\r$"; "")) == "<!-- agent-factory -->")
      and ((.[1] // "") | startswith("<!-- factory-progress ")))] | last;
def data_of: split("\n")[1] | sub("\r$"; "") | ltrimstr("<!-- factory-progress ") | rtrimstr(" -->") | fromjson;
'

# progress_render: the progress JSON on stdin, the comment's body on stdout. At most one running line: when the JSON
# holds several, the latest renders as running and the others as stopped.
progress_render() { jq -r "$PROGRESS_JQ"' render'; }

# progress_run_url: the page of this GitHub Actions run, where its Factory step holds the stage's group; empty
# locally. GitHub has no URL for a log group.
progress_run_url() {
  [ "${GITHUB_ACTIONS:-}" = true ] && [ -n "${GITHUB_RUN_ID:-}" ] || return 0
  printf '%s/%s/actions/runs/%s' "${GITHUB_SERVER_URL:-https://github.com}" "${GITHUB_REPOSITORY:-$REPO}" "$GITHUB_RUN_ID"
}

progress_stage_list() { # the stages of a change, in order; split only when the project declares components
  local s
  for s in "${STAGES[@]}"; do [ "$s" != split ] || components_declared || continue; printf '%s\n' "$s"; done
}

progress_skips() { # a JSON object: stage → why the run skips it, for the stages it skips
  local s r
  for s in $(progress_stage_list); do
    if r=$(skip_reason "$s"); then printf '%s\t%s\n' "$s" "$r"; fi
  done | jq -Rn '[inputs | split("\t") | {(.[0]): .[1]}] | add // {}'
}

# progress_update <jq filter> [jq arguments]: reads the issue's comments, applies the filter to the progress
# comment's JSON (or to a first one built from state.json), then edits that comment or posts it. Reads before it
# writes, so a deleted comment is posted again. Prints the error and returns 1 on failure.
progress_update() {
  set +e
  local filter=$1 comments found id json body url run="" out
  shift
  comments=$(gh api "repos/$REPO/issues/$ISSUE/comments" --paginate) || return 1
  found=$(jq -cs "$PROGRESS_JQ"' add // [] | progress_of
    | if . == null then {id: null, data: null} else {id, data: (try (.body | data_of) catch null)} end' <<<"$comments") || return 1
  id=$(jq -r '.id // empty' <<<"$found")
  url=$(progress_run_url); [ -z "$url" ] || run=$GITHUB_RUN_ID
  json=$(jq -c --argjson stages "$(progress_stage_list | jq -R . | jq -sc .)" --argjson skips "$(progress_skips)" \
    --arg st "$(state_get stage)" --arg run "$run" --arg url "$url" \
    --arg now "$(! declare -F runsum_now >/dev/null || runsum_now)" "$@" "$PROGRESS_JQ"'
    .data | (if (. | type) != "object" or (.sections | type) != "array" or (.sections | length) == 0
      then initial | refresh | done_before($st) else . end) | '"$filter"' | refresh' <<<"$found") || return 1
  body=$(progress_render <<<"$json") || return 1
  if [ "${#body}" -gt 60000 ]; then # a comment holds 65536 characters: shorten the gate outputs
    body=$(jq -c '.sections[].stages[].detail |= (split("\n") | .[-10:] | join("\n"))' <<<"$json" | progress_render) || return 1
  fi
  if [ -n "$id" ]; then
    out=$(printf '%s' "$body" | gh api "repos/$REPO/issues/comments/$id" -X PATCH -F body=@- 2>&1 >/dev/null) && return 0
    grep -qiE '404|not found' <<<"$out" || { printf '%s\n' "$out" >&2; return 1; }
  fi
  printf '%s' "$body" | gh api "repos/$REPO/issues/$ISSUE/comments" -X POST -F body=@- >/dev/null
}

# progress_apply <jq filter> [jq arguments]: the one write path. Never fails: a failed update is logged on one line,
# and the next update tries again from the comment as it is. A --no-push run keeps no progress comment.
progress_apply() {
  [ "${FACTORY_PUSH:-1}" = 1 ] && [ -n "$PROGRESS_STARTED" ] || return 0
  local err
  if ! err=$(progress_update "$@" 2>&1 >/dev/null); then
    err=$(grep -m1 . <<<"$err" || true)
    log "progress comment: could not update it (${err:-unknown error})"
  fi
  return 0
}

# progress_start: once, before the main loop. Loads the comment (or builds it), settles a stage left running by a
# run that died, marks the stages before the state's stage passed, and starts a new section when the owner moved
# the stage back by hand.
progress_start() {
  PROGRESS_STARTED=1
  progress_apply 'reconcile($st; $r) | refresh | done_before($st)' --arg r "$(stage_round "$(state_get stage)")"
}

progress_refresh() { progress_apply '.'; } # the skips of the pending stages, as the run decides them now

progress_running() { # progress_running <stage> <attempt>: called by group_open, with its numbers
  progress_apply 'running($n; $a; $r)' --arg n "$1" --argjson a "$2" --argjson r "$(stage_round "$1")"
}

# progress_restart <stage> [hold]: the running attempt of <stage> starts again now; with hold, its start is unknown
# until the next progress_restart.
progress_restart() {
  progress_apply 'restart($n; $hold)' --arg n "$1" --argjson hold "$([ -n "${2:-}" ] && echo true || echo false)"
}

progress_note() { progress_apply 'note($t)' --arg t "$1"; } # progress_note <text>: a note on the running stage

progress_stage_end() { progress_apply 'stage_end($n)' --arg n "$1"; } # progress_stage_end <stage>

progress_after() { # progress_after <cause>: the end of a section's heading, ` after <cause>`
  case ${1:-} in
    triage) printf ' after triage' ;;
    test-problem) printf ' after a test problem' ;;
    verify) printf ' after verify' ;;
    checks) printf " after the pull request's checks" ;;
    merge-update) printf ' after the update from the base branch' ;;
  esac
}

# progress_back <stage> [cause]: the change goes back to an earlier stage; a new section starts there.
progress_back() {
  progress_apply 'back($s; $h)' --arg s "$1" --arg h "Round $(stage_round "$1") · back to $1$(progress_after "${2:-}")"
}

# progress_back_later <stage> <cause>: a stop moves the change back to <stage>. The stopped stage stays the last
# section's, and the run that resumes there starts the new section, named with this cause (reconcile).
progress_back_later() {
  progress_apply '.back = {stage: $s, after: $a}' --arg s "$1" --arg a "$(progress_after "$2")"
}

# stop_outcome <reason>: "<state>\t<text>" for a stop reason (those of stop_marker): the running stage fails with
# that text, or is stopped for the owner. The one mapping of the progress comment and the run summary.
stop_outcome() {
  case $1 in
    gate|security) printf 'failed\tgate failed' ;;
    blocked-env|dependency|waiting-issue|base-bug|contract) printf 'failed\tblocked' ;;
    usage-limit) printf 'failed\tusage limit' ;;
    error|agent-limit) printf 'failed\terror' ;;
    *) printf 'stopped\t' ;;
  esac
}

# progress_stop <reason>: the run stops (the reasons of stop_marker); the running stage fails or waits for the owner.
progress_stop() {
  local state text detail=""
  IFS=$'\t' read -r state text <<<"$(stop_outcome "$1")" || true
  [ "$text" != "gate failed" ] || detail=$PROGRESS_DETAIL
  PROGRESS_DETAIL=""
  if declare -F runsum_stop >/dev/null; then runsum_stop "$state" "$text"; fi
  progress_apply 'stop($s; $t; $d)' --arg s "$state" --arg t "$text" --arg d "$detail"
}

progress_finish() { progress_apply 'finish'; } # the change is done: no stage pending or running
progress_settle() { progress_apply 'settle("stopped")'; } # a cancelled run: no stage left running
