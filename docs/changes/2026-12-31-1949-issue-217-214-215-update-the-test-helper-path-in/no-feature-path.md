# No feature path

Issue #217 only corrects a file path in `docs/specifications/agent-test-suite/technical.md` (`agent/tests/support.inc` → `agent/tests/support.sh`). It changes no behaviour of the server, the locator or the agent, so the running server shows nothing new over HTTP. The check is that the technical specification names `agent/tests/support.sh` and no longer mentions `support.inc` (FR-AGENTTEST-011).
