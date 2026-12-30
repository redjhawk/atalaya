# shellcheck shell=sh
# Atalaya agent: the root side of the device (docs/GLOSSARY.md, "atalaya-agent").
#
# What it does, and only this (agent/README.md, "Contract with the locator"):
#   - grants the locator its permissions, and grants them again if they are revoked;
#   - gives the locator the call-screening role, and gives it back if it is lost (#134);
#   - keeps the locator's location service running;
#   - keeps a local copy of the locator's APK and reinstalls it if it is removed (#94);
#   - hardens the locator's clock kiosk while its kiosk state is LOCKED (lib/kiosk.sh, #129).
# It never talks to the server, never holds the device key (ADR 0003) and never captures or reads private content
# (SCOPE.md). POSIX sh: on the device it runs under /system/bin/sh (mksh), as root.

ATALAYA_DIR=${ATALAYA_DIR:-/data/adb/atalaya}
ATALAYA_CONF=${ATALAYA_CONF:-$ATALAYA_DIR/agent.conf}
ATALAYA_LOG=${ATALAYA_LOG:-$ATALAYA_DIR/agent.log}
# A local copy of the installed locator's APKs, so the agent can put it back if it is removed. The bytes are the
# ones already on the device: no download, no server (ADR 0003), and no new trust (ADR 0002 is about new artifacts).
LOCATOR_STASH_DIR=${LOCATOR_STASH_DIR:-$ATALAYA_DIR/apk}

# Defaults; agent.conf may override them.
LOCATOR_PACKAGE=com.jorge.locator
WATCH_INTERVAL=300
# Kiosk hardening (lib/kiosk.sh): extra packages never suspended, and the screen classes allowed in front.
KIOSK_KEEP=""
KIOSK_ALLOWED_SCREENS="InCallActivity AlarmAlert AlarmActivity EmergencyDialer EmergencyDialerActivity"

LOCATOR_SERVICE=.LocationService
LOCATOR_BOOT_ACTION=com.jorge.locator.action.BOOT
LOCATOR_PERMISSIONS="android.permission.ACCESS_FINE_LOCATION android.permission.ACCESS_COARSE_LOCATION android.permission.ACCESS_BACKGROUND_LOCATION android.permission.POST_NOTIFICATIONS android.permission.ACTIVITY_RECOGNITION android.permission.SEND_SMS android.permission.CALL_PHONE android.permission.ANSWER_PHONE_CALLS"
LOG_LIMIT=65536
# The only role the agent touches (fixed, not configurable).
CALL_SCREENING_ROLE=android.app.role.CALL_SCREENING
# The APK path for which the last role assignment failure was logged.
ROLE_FAILED_FILE=${ROLE_FAILED_FILE:-$ATALAYA_DIR/role-failed}

# Appends a line to the log, keeping one previous file when it grows past LOG_LIMIT bytes.
log() {
    mkdir -p "$ATALAYA_DIR" 2>/dev/null
    if [ -f "$ATALAYA_LOG" ] && [ "$(wc -c < "$ATALAYA_LOG")" -gt "$LOG_LIMIT" ]; then
        mv -f "$ATALAYA_LOG" "$ATALAYA_LOG.1"
    fi
    echo "$(date '+%Y-%m-%d %H:%M:%S') $*" >> "$ATALAYA_LOG"
}

# True when $1 is space-separated package names (validated like LOCATOR_PACKAGE).
valid_packages() {
    for _cword in $1; do
        case "$_cword" in *[!a-zA-Z0-9._]* | .*) return 1 ;; esac
    done
}

# True when $1 is space-separated class names (last segment, no dots).
valid_classes() {
    for _cword in $1; do
        case "$_cword" in *[!a-zA-Z0-9_]*) return 1 ;; esac
    done
}

# Reads agent.conf: KEY=value lines; only the known keys, with validated values. It is parsed, never sourced.
# shellcheck disable=SC2034  # KIOSK_KEEP and KIOSK_ALLOWED_SCREENS are read by lib/kiosk.sh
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
            KIOSK_KEEP)
                if valid_packages "$value"; then KIOSK_KEEP=$value; else log "config: ignored KIOSK_KEEP"; fi ;;
            KIOSK_ALLOWED_SCREENS)
                if valid_classes "$value"; then KIOSK_ALLOWED_SCREENS=$value; else log "config: ignored KIOSK_ALLOWED_SCREENS"; fi ;;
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

# Every installed APK file of the locator (base and splits), the `package:` prefix stripped; empty when it is not
# installed.
locator_apk_files() {
    pm path "$LOCATOR_PACKAGE" 2>/dev/null | sed -n 's/^package://p'
}

# Keeps a local copy of the installed APKs under LOCATOR_STASH_DIR, replacing any older copy atomically. Called
# only when the APK path changes (install or update), never on a quiet cycle, so it adds no work to a quiet device.
# Silent when the source files are not there (nothing to copy).
stash_locator() {
    files=$(locator_apk_files)
    [ -n "$files" ] || return 0
    tmp="$LOCATOR_STASH_DIR.tmp"
    rm -rf "$tmp"
    mkdir -p "$tmp" || return 0
    n=0
    for file in $files; do
        [ -f "$file" ] || { rm -rf "$tmp"; return 0; }
        cp "$file" "$tmp/$n.apk" || { log "stash failed"; rm -rf "$tmp"; return 0; }
        n=$((n + 1))
    done
    rm -rf "$LOCATOR_STASH_DIR"
    mv -f "$tmp" "$LOCATOR_STASH_DIR"
    log "locator stashed"
}

# True when a stashed copy of the locator exists.
stash_present() {
    [ -d "$LOCATOR_STASH_DIR" ] && [ -n "$(ls -A "$LOCATOR_STASH_DIR" 2>/dev/null)" ]
}

# Puts the locator back from the stash after it was removed. A local reinstall of the device's own copy; it reaches
# no network and installs no new artifact. The locator was gone, so its key and certificate were destroyed with its
# data: the reinstalled locator is not enrolled and will not report until it is enrolled again on site (ADR 0003).
# The agent cannot do that (it holds no key or certificate), so it only notes it; it reads nothing in the locator's
# storage to decide this (the reinstall itself implies a wiped identity).
reinstall_locator() {
    set -- "$LOCATOR_STASH_DIR"/*.apk
    if { [ "$#" -eq 1 ] && pm install -r "$1" >/dev/null 2>&1; } ||
       { [ "$#" -gt 1 ] && pm install-multiple -r "$@" >/dev/null 2>&1; }; then
        log "locator reinstalled"
        log "enrolment needed: the reinstalled locator has no key or certificate"
    else
        log "locator reinstall failed"
    fi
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

# True when the locator holds the call-screening role. An unreadable state or empty output counts as not held.
role_held() {
    cmd role get-role-holders --user 0 "$CALL_SCREENING_ROLE" 2>/dev/null | grep -qx "$LOCATOR_PACKAGE"
}

# Gives the locator the call-screening role when it does not hold it. A failure is retried every cycle but logged
# once per APK path ($1), kept in a file because check_once runs in a subshell. Never fails the cycle.
ensure_role() {
    role_held && return 0
    if cmd role add-role-holder --user 0 "$CALL_SCREENING_ROLE" "$LOCATOR_PACKAGE" >/dev/null 2>&1; then
        rm -f "$ROLE_FAILED_FILE"
        log "call screening role assigned"
    elif [ "$(cat "$ROLE_FAILED_FILE" 2>/dev/null)" != "$1" ]; then
        mkdir -p "$(dirname "$ROLE_FAILED_FILE")" 2>/dev/null
        printf '%s\n' "$1" > "$ROLE_FAILED_FILE"
        log "call screening role failed"
    fi
    return 0
}

# One watchdog cycle. $1 is the APK path the permissions were last applied for; prints the current one.
check_once() {
    applied=$1
    apk=$(locator_apk)
    if [ -z "$apk" ]; then
        # Removed. If there is a local copy, put it back; otherwise keep the old behaviour and just note it.
        if stash_present; then
            reinstall_locator
            apk=$(locator_apk)
            [ -z "$apk" ] && { echo ""; return 0; }
            applied=""  # back as if freshly installed: grant and stash again below.
        else
            [ -n "$applied" ] && log "locator not installed"
            echo ""
            return 0
        fi
    fi
    # Installed, updated or reinstalled since the last cycle, or a permission revoked: grant them again.
    state=$(dumpsys package "$LOCATOR_PACKAGE" 2>/dev/null)
    wanted=$(wanted_permissions "$state")
    [ "$apk" != "$applied" ] && stash_locator
    if [ "$apk" != "$applied" ] || permissions_missing "$state" "$wanted"; then
        apply_permissions "$wanted"
    fi
    ensure_role "$apk"
    locator_running || start_locator
    echo "$apk"
}

# The agent: after boot, one cycle every WATCH_INTERVAL seconds, for ever.
run_agent() {
    load_config
    wait_for_boot
    log "agent started (locator $LOCATOR_PACKAGE, every ${WATCH_INTERVAL}s)"
    kiosk_start
    applied=""
    while true; do
        applied=$(check_once "$applied")
        sleep "$WATCH_INTERVAL"
    done
}
