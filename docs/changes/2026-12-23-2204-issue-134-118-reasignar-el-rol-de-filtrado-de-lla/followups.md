# Follow-ups of #134

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 TC-015 in `agent/tests/run.sh` (~line 498) greps the README prose ('every cycle', 'quiet c

TC-015 in `agent/tests/run.sh` (~line 498) greps the README prose ('every cycle', 'quiet cycle'). Keep only the checks on the fixed log strings.

## R1-03 In `agent/tests/run.sh` (~line 289), assert the other_role_calls/other_role_lines checks i

In `agent/tests/run.sh` (~line 289), assert the other_role_calls/other_role_lines checks inside each block instead of at the end.

## R1-04 In `agent/module/lib/agent.sh` (~line 176), move the ROLE_FAILED_FILE marker handling into

In `agent/module/lib/agent.sh` (~line 176), move the ROLE_FAILED_FILE marker handling into a helper pair and drop the redundant `return 0`.
