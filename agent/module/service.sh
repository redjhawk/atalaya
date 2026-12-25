#!/system/bin/sh
# Magisk late_start service: runs once per boot, in the background, as root.
MODDIR=${0%/*}
# shellcheck source=agent/module/lib/agent.sh
. "$MODDIR/lib/agent.sh"
run_agent &
