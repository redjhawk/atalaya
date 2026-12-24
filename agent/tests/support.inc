# shellcheck shell=sh
# Helpers of agent/tests/run.sh, sourced by it. See docs/specifications/agent-test-suite/technical.md.

# use_fakes_as_functions <dir>: make every fake in <dir> win over busybox applets and PATH in the current shell
# (TS-AGENTTEST-001). Not implemented yet.
use_fakes_as_functions() { :; }

# network_hits <module dir>: print the module files (*.sh, *.prop) that talk to the network, or why the search
# failed. Empty output means clean (TS-AGENTTEST-002). Not implemented yet.
network_hits() { :; }

# capture_hits <module dir>: print the module scripts (*.sh) that capture, or why the search failed. Empty output
# means clean (TS-AGENTTEST-002). Not implemented yet.
capture_hits() { :; }
