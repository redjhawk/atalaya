# Magisk installer hook, sourced by Magisk's installer (ui_print and abort come from it).
# shellcheck shell=sh
# shellcheck disable=SC2034,SC2154  # SKIPUNZIP is read by Magisk; API and MODPATH are set by it.
SKIPUNZIP=0
[ "$API" -ge 31 ] || abort "! Atalaya needs Android 12 (API 31) or later"
ui_print "- Atalaya agent: keeps the locator's permissions and service"
ui_print "- Optional configuration: /data/adb/atalaya/agent.conf"
set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/service.sh" 0 0 0755
