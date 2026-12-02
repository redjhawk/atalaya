# shellcheck shell=sh
# Atalaya agent: the root side of the device (docs/GLOSSARY.md, "atalaya-agent").
#
# What it does, and only this (agent/README.md, "Contract with the locator"):
#   - grants the locator its permissions, and grants them again if they are revoked;
#   - keeps the locator's location service running.
# It never talks to the server, never holds the device key (ADR 0003) and never captures or reads private content
# (SCOPE.md). POSIX sh: on the device it runs under /system/bin/sh (mksh), as root.

ATALAYA_DIR=${ATALAYA_DIR:-/data/adb/atalaya}
ATALAYA_CONF=${ATALAYA_CONF:-$ATALAYA_DIR/agent.conf}
ATALAYA_LOG=${ATALAYA_LOG:-$ATALAYA_DIR/agent.log}

# Defaults; agent.conf may override them.
LOCATOR_PACKAGE=com.jorge.locator
WATCH_INTERVAL=300

LOCATOR_SERVICE=.LocationService
LOCATOR_BOOT_ACTION=com.jorge.locator.action.BOOT
LOCATOR_PERMISSIONS="android.permission.ACCESS_FINE_LOCATION android.permission.ACCESS_COARSE_LOCATION android.permission.ACCESS_BACKGROUND_LOCATION android.permission.POST_NOTIFICATIONS android.permission.ACTIVITY_RECOGNITION"
LOG_LIMIT=65536

# Appends a line to the log, keeping one previous file when it grows past LOG_LIMIT bytes.
log() {
    mkdir -p "$ATALAYA_DIR" 2>/dev/null
    if [ -f "$ATALAYA_LOG" ] && [ "$(wc -c < "$ATALAYA_LOG")" -gt "$LOG_LIMIT" ]; then
        mv -f "$ATALAYA_LOG" "$ATALAYA_LOG.1"
    fi
    echo "$(date '+%Y-%m-%d %H:%M:%S') $*" >> "$ATALAYA_LOG"
}

# Reads agent.conf: KEY=value lines; only the known keys, with validated values. It is parsed, never sourced.
load_config() {
    [ -f "$ATALAYA_CONF" ] || return 0
    while IFS='=' read -r key value || [ -n "$key" ]; do
        case "$key" in
            LOCATOR_PACKAGE)
                case "$value" in
                    *[!a-zA-Z0-9._]* | '' | .* ) log "config: ignored LOCATOR_PACKAGE" ;;
                    *) LOCATOR_PACKAGE=$value ;;
                esac ;;
            WATCH_INTERVAL)
                case "$value" in
                    '' | *[!0-9]*) log "config: ignored WATCH_INTERVAL" ;;
                    *) if [ "$value" -ge 30 ]; then WATCH_INTERVAL=$value; else log "config: WATCH_INTERVAL below 30"; fi ;;
                esac ;;
            '' | \#*) ;;
            *) log "config: unknown key" ;;
        esac
    done < "$ATALAYA_CONF"
}

wait_for_boot() {
    until [ "$(getprop sys.boot_completed)" = 1 ]; do sleep 5; done
}

# The installed APK path of the locator; empty when it is not installed. It changes with every update.
locator_apk() {
    pm path "$LOCATOR_PACKAGE" 2>/dev/null | head -n 1
}

# The permissions of LOCATOR_PERMISSIONS that the installed locator declares, read from `dumpsys package` ($1):
# an older locator may not declare all of them, and an undeclared one can be neither granted nor missing. When
# the state cannot be read (no "requested permissions:" section), all of them.
wanted_permissions() {
    requested=$(echo "$1" | sed -n '/^ *requested permissions:$/,/:/p' | sed -n 's/^ *\([A-Za-z0-9_.]*\)$/\1/p')
    if ! echo "$1" | grep -q '^ *requested permissions:$'; then
        echo "$LOCATOR_PERMISSIONS"
        return 0
    fi
    wanted=""
    for permission in $LOCATOR_PERMISSIONS; do
        echo "$requested" | grep -qx "$permission" && wanted="$wanted $permission"
    done
    echo "$wanted"
}

# Grants the wanted permissions ($1). They cannot be fixed by policy from the shell: on the reference device `pm
# set-permission-flags` refuses `policy-fixed` (only a device owner can set it), so the watchdog grants them again
# whenever one is revoked (agent/README.md).
apply_permissions() {
    for permission in $1; do
        pm grant "$LOCATOR_PACKAGE" "$permission" >/dev/null 2>&1 || log "grant failed: $permission"
    done
    log "permissions applied"
}

# True when one of the wanted permissions ($2) is not granted in the package state ($1).
permissions_missing() {
    for permission in $2; do
        echo "$1" | grep -q "$permission: granted=true" || return 0
    done
    return 1
}

locator_running() {
    [ -n "$(pidof "$LOCATOR_PACKAGE" 2>/dev/null)" ]
}

# Starts the service idle, as after a boot: it asks for no fix.
start_locator() {
    if am start-foreground-service -n "$LOCATOR_PACKAGE/$LOCATOR_SERVICE" -a "$LOCATOR_BOOT_ACTION" >/dev/null 2>&1; then
        log "locator started"
    else
        log "locator start failed"
    fi
}

# One watchdog cycle. $1 is the APK path the permissions were last applied for; prints the current one.
check_once() {
    applied=$1
    apk=$(locator_apk)
    if [ -z "$apk" ]; then
        [ -n "$applied" ] && log "locator not installed"
        echo ""
        return 0
    fi
    # Installed, updated or reinstalled since the last cycle, or a permission revoked: grant them again.
    state=$(dumpsys package "$LOCATOR_PACKAGE" 2>/dev/null)
    wanted=$(wanted_permissions "$state")
    if [ "$apk" != "$applied" ] || permissions_missing "$state" "$wanted"; then
        apply_permissions "$wanted"
    fi
    locator_running || start_locator
    echo "$apk"
}

# The agent: after boot, one cycle every WATCH_INTERVAL seconds, for ever.
run_agent() {
    load_config
    wait_for_boot
    log "agent started (locator $LOCATOR_PACKAGE, every ${WATCH_INTERVAL}s)"
    applied=""
    while true; do
        applied=$(check_once "$applied")
        sleep "$WATCH_INTERVAL"
    done
}
