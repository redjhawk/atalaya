# No feature path

This change is confined to the agent (the Magisk module in `agent/`). It touches neither the server nor its HTTP
surface, so the verifier, which only reaches the running server with `curl`, has nothing to drive. The behaviour is
covered by the agent's tests with fake commands (`agent/tests/run.sh`) and by the manual checklist on the reference
device in `agent/README.md` (FR-AGENTKIOSK-019).
