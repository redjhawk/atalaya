# No feature path

This change touches only the agent's test suite (`agent/tests/run.sh`) and `agent/README.md`. Its module code does not change. The agent has no live system: it never talks to the network, and the verifier can only reach the running server over HTTP. That leaves nothing for the verifier to drive. The suite checks the behaviour itself under both `sh` and `busybox sh` (FR-AGENTTEST-001 to FR-AGENTTEST-007). The gates also run shellcheck on the suite.
