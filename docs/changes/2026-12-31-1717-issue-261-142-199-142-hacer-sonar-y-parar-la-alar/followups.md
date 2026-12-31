# Follow-ups of #261

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 In `agent/tests/run.sh` around line 1810 (TC-103), add a comment stating the check is a re

In `agent/tests/run.sh` around line 1810 (TC-103), add a comment stating the check is a regression guard on the fake call log and lists the call spellings it covers.

## R1-02 In `agent/tests/run.sh` around line 1773, extract a `module_grep()` helper for `cat "$modu

In `agent/tests/run.sh` around line 1773, extract a `module_grep()` helper for `cat "$module"/*.sh "$module"/lib/*.sh | grep ...` and reuse it in TC-101/102/106/107.

## R1-03 In `agent/tests/run.sh` around line 1837 (TC-106), loosen README assertions to key terms i

In `agent/tests/run.sh` around line 1837 (TC-106), loosen README assertions to key terms instead of full sentences.
