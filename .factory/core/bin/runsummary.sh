# The stages of a run in the GitHub Actions job summary (#88): one table row per stage attempt this run executed,
# with its result, its duration and a link to the run's page, where the Factory step holds the attempt's group.
# Sourced by factory.sh after progress.sh; not executable alone. Its functions never stop the run and never change
# its exit status. Outside GitHub Actions (GITHUB_ACTIONS not true) they keep no file and write nothing.
# shellcheck shell=bash
#
# The run's attempt list is $LOG_DIR/run-summary.tsv, never committed: stage, attempt, round, start, end, result
# (epoch seconds, `-` when the clock could not be read). The row with an empty end is the attempt in progress; there is at most one.

RUNSUM_AT=""      # the end of the stage just returned (its gate included), set by the main loop before its hooks
RUNSUM_STARTED="" # the attempt list belongs to this run once its first row is written

runsum_active() { [ "${GITHUB_ACTIONS:-}" = true ] && [ -n "${LOG_DIR:-}" ]; }
runsum_file() { printf '%s/run-summary.tsv' "$LOG_DIR"; }

# runsum_now: the clock, in epoch seconds; nothing when it cannot be read. FACTORY_CLOCK names a file holding the time,
# a seam for the tests only.
runsum_now() {
  local v
  if [ -n "$RUNSUM_AT" ]; then v=$RUNSUM_AT
  elif [ -n "${FACTORY_CLOCK:-}" ]; then v=$(cat "$FACTORY_CLOCK" 2>/dev/null || true)
  else v=$(date +%s); fi
  [[ $v =~ ^[0-9]+$ ]] && printf '%s' "$v"
  return 0
}

# runsum_time: runsum_now for the attempt list, `-` when unknown (an empty end marks the attempt in progress, and
# `read` would merge empty tab-separated fields).
runsum_time() { local v; v=$(runsum_now); printf '%s' "${v:--}"; }

# runsum_begin <stage> <attempt>: a new attempt starts (group_open). An attempt still open is of the same stage,
# whose gate failed, since the main loop closes its own rows.
runsum_begin() {
  runsum_active || return 0
  local f; f=$(runsum_file)
  if [ -z "$RUNSUM_STARTED" ]; then : >"$f" 2>/dev/null || return 0; RUNSUM_STARTED=1; fi
  runsum_end "❌ gate failed"
  printf '%s\t%s\t%s\t%s\t\t\n' "$1" "$2" "$(stage_round "$1")" "$(runsum_time)" >>"$f" 2>/dev/null || true
  return 0
}

# runsum_end <result> [end]: closes the attempt in progress, if any, with its result (✅, ❌ <text>, ⏸).
runsum_end() {
  runsum_active && [ -n "$RUNSUM_STARTED" ] || return 0
  local f end=${2-$(runsum_time)}
  f=$(runsum_file)
  awk -F'\t' -v OFS='\t' -v e="$end" -v r="$1" '$5 == "" && $6 == "" {$5 = e; $6 = r} {print}' "$f" >"$f.tmp" 2>/dev/null &&
    mv "$f.tmp" "$f" 2>/dev/null || true
  return 0
}

# runsum_restart [time]: the attempt in progress, if any, starts again at <time> (default: now; `-`: unknown).
runsum_restart() {
  runsum_active && [ -n "$RUNSUM_STARTED" ] || return 0
  local f start=${1-$(runsum_time)}
  f=$(runsum_file)
  awk -F'\t' -v OFS='\t' -v s="$start" '$5 == "" && $6 == "" {$4 = s} {print}' "$f" >"$f.tmp" 2>/dev/null &&
    mv "$f.tmp" "$f" 2>/dev/null || true
  return 0
}

# runsum_stop <state> <text>: the run stops (progress_stop, with the mapping of stop_outcome).
runsum_stop() { if [ "$1" = failed ]; then runsum_end "❌ $2"; else runsum_end "⏸"; fi; }

# runsum_stop_reason <reason>: the same, from a stop reason (the EXIT trap, also when no comment is written).
runsum_stop_reason() {
  local state text
  IFS=$'\t' read -r state text <<<"$(stop_outcome "$1")" || true
  runsum_stop "$state" "$text"
}

# runsum_text: the summary's Markdown, from the attempt list.
runsum_text() {
  local url stage attempt round start end result d slug n=0 rows=""
  url=$(progress_run_url)
  if [ -n "$RUNSUM_STARTED" ] && [ -s "$(runsum_file)" ]; then
    while IFS=$'\t' read -r stage attempt round start end result; do
      d="—"
      if [[ $start =~ ^[0-9]+$ && $end =~ ^[0-9]+$ ]]; then d=$(format_duration $((end >= start ? end - start : 0))); fi
      slug=$(printf '%s · attempt %s · round %s' "$stage" "$attempt" "$round" | tr -cs 'a-z0-9' '-')
      rows+="| $stage | $attempt | $round | $result | $d | [log]($url#${slug%-}) |"$'\n'
      n=$((n + 1))
    done <"$(runsum_file)"
  fi
  printf '## Stages of #%s\n\n' "$ISSUE"
  if [ "$n" -eq 0 ]; then printf 'No stage ran in this run.\n'; return 0; fi
  printf '| Stage | Attempt | Round | Result | Duration | Log |\n|---|---|---|---|---|---|\n%s' "$rows"
}

# runsum_write: once, when the run ends (the EXIT and INT/TERM traps). An attempt still open ended with the run.
# A summary that cannot be written costs one log line, never the run.
runsum_write() {
  [ "${GITHUB_ACTIONS:-}" = true ] && [ -n "${GITHUB_STEP_SUMMARY:-}" ] || return 0
  local text
  runsum_end "❌ error"
  text=$(runsum_text 2>/dev/null)$'\n' || true
  ( printf '%s' "$text" >>"$GITHUB_STEP_SUMMARY" ) 2>/dev/null || log "run summary: could not write it to the job summary"
  return 0
}
