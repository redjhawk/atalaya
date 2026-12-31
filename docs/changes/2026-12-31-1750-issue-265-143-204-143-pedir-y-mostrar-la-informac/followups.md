# Follow-ups of #265

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 agent/tests/run.sh:1780: consider `grep -riE` with a tighter alternation for the getprop I

agent/tests/run.sh:1780: consider `grep -riE` with a tighter alternation for the getprop IMEI/ICCID/SIM guard to avoid substring matches like `simple`.
