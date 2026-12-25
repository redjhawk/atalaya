# shellcheck shell=sh
# Kiosk hardening (docs/specifications/agent-kiosk-hardening/): follows the kiosk state the locator publishes
# (contract.md 1). With LOCKED it makes the kiosk the home screen, disables the status bar, quick settings and Recents,
# suspends the icon apps outside the minimum list and returns the kiosk to the front; with NORMAL it undoes exactly
# that. Sourced after lib/agent.sh. It reads no private content and talks to no network.
# sh has no local variables: every variable here starts with _k so it never clobbers a caller's.

KIOSK_TICK=1
KIOSK_INSTALL_TICKS=5
KIOSK_GRACE_TICKS=120
KIOSK_CLASS=com.jorge.locator.kiosk.ClockLockActivity
KIOSK_ALIAS_CLASS=com.jorge.locator.kiosk.KioskHome
KIOSK_BAR_FLAGS="expand-notifications quick-settings recents"

# Loop state: ticks since the loop started and the cached `pm path` of the locator.
KIOSK_N=0
KIOSK_INSTALLED=""

kiosk_dir() { echo "$ATALAYA_DIR/kiosk"; }
kiosk_applied() { [ -e "$(kiosk_dir)/applied" ]; }

# True when the line $1 is in the file $2.
kiosk_listed() { grep -qxF -- "$1" "$2" 2>/dev/null; }

# LOCKED, NORMAL or UNKNOWN (technical specification, "State source").
kiosk_state() {
    [ -n "$KIOSK_INSTALLED" ] || { echo NORMAL; return 0; }
    _kcontent=$(cat "${KIOSK_STATE_FILE:-/data/data/$LOCATOR_PACKAGE/files/kiosk-state}" 2>/dev/null) || _kcontent=""
    case "$_kcontent" in
        LOCKED | NORMAL) echo "$_kcontent" ;;
        *) echo UNKNOWN ;;
    esac
}

# The package part of the component lines (pkg/Class, no spaces) of a `cmd package` output on stdin.
kiosk_component_packages() {
    sed 's/^[[:space:]]*//' | grep -E '^[^[:space:]]+/[^[:space:]]+$' | sed 's|/.*||' | sort -u
}

kiosk_role() {
    cmd role get-role-holders --user 0 "android.app.role.$1" < /dev/null 2>/dev/null | head -n 1
}

kiosk_icon_apps() {
    cmd package query-activities --brief --user 0 -a android.intent.action.MAIN -c android.intent.category.LAUNCHER \
        < /dev/null 2>/dev/null | kiosk_component_packages
}

# The packages hardening never suspends: locator, phone, emergency, clock and KIOSK_KEEP.
kiosk_minimum() {
    echo "$LOCATOR_PACKAGE"
    kiosk_role DIALER
    kiosk_role EMERGENCY
    cmd package resolve-activity --brief --user 0 -a android.intent.action.SHOW_ALARMS < /dev/null 2>/dev/null |
        kiosk_component_packages | grep -vx android
    for _kpkg in $KIOSK_KEEP; do echo "$_kpkg"; done
}

# Packages with a media session in the playing state (3), from `dumpsys media_session`.
kiosk_playing() {
    _kpkg=""
    dumpsys media_session < /dev/null 2>/dev/null | while IFS= read -r _kline; do
        case "$_kline" in
            *"PlaybackState {state=3,"*) [ -n "$_kpkg" ] && echo "$_kpkg" ;;
            *package=*) _kpkg=${_kline#*package=}; _kpkg=${_kpkg%% *} ;;
        esac
    done
}

# Suspends the candidates: icon apps − minimum list − playing − suspended, skipped or refused in this application.
kiosk_suspend_candidates() {
    _kdir=$(kiosk_dir)
    _kapps=$(kiosk_icon_apps)
    _kkeep=$(kiosk_minimum; kiosk_playing)
    while IFS= read -r _kpkg; do
        [ -n "$_kpkg" ] || continue
        printf '%s\n' "$_kkeep" | grep -qxF -- "$_kpkg" && continue
        kiosk_listed "$_kpkg" "$_kdir/suspended" || kiosk_listed "$_kpkg" "$_kdir/skipped" ||
            kiosk_listed "$_kpkg" "$_kdir/refused" && continue
        if dumpsys package "$_kpkg" < /dev/null 2>/dev/null | grep -q 'suspended=true'; then
            echo "$_kpkg" >> "$_kdir/skipped"
        elif _kout=$(pm suspend --user 0 "$_kpkg" < /dev/null 2>&1) &&
            echo "$_kout" | grep -q 'new suspended state: true'; then
            echo "$_kpkg" >> "$_kdir/suspended"
        else
            echo "$_kpkg" >> "$_kdir/refused"
        fi
    done <<EOF
$_kapps
EOF
}

# Logs the refusal line once per application, without names.
kiosk_log_refused() {
    _kdir=$(kiosk_dir)
    [ -s "$_kdir/refused" ] && [ ! -e "$_kdir/logged.refused" ] || return 0
    log "kiosk: some packages cannot be suspended"
    : > "$_kdir/logged.refused"
}

kiosk_do_home() {
    cmd role add-role-holder --user 0 android.app.role.HOME "$LOCATOR_PACKAGE" < /dev/null > /dev/null 2>&1
}

kiosk_do_bar() {
    # shellcheck disable=SC2086  # one argument per flag
    cmd statusbar send-disable-flag $KIOSK_BAR_FLAGS < /dev/null > /dev/null 2>&1
}

kiosk_undo_home() {
    _klauncher=$(cat "$(kiosk_dir)/launcher" 2>/dev/null)
    if [ -n "$_klauncher" ]; then
        cmd role add-role-holder --user 0 android.app.role.HOME "$_klauncher" < /dev/null > /dev/null 2>&1
    else
        cmd role remove-role-holder --user 0 android.app.role.HOME "$LOCATOR_PACKAGE" < /dev/null > /dev/null 2>&1
    fi
}

kiosk_undo_bar() {
    cmd statusbar send-disable-flag none < /dev/null > /dev/null 2>&1
}

# Runs the hardening steps not yet in effect; a failure is logged once per application and retried next tick.
kiosk_steps() {
    _kdir=$(kiosk_dir)
    for _kstep in home bar; do
        [ -e "$_kdir/done.$_kstep" ] && continue
        if "kiosk_do_$_kstep"; then
            : > "$_kdir/done.$_kstep"
        elif [ ! -e "$_kdir/logged.$_kstep" ]; then
            log "kiosk: step $_kstep failed"
            : > "$_kdir/logged.$_kstep"
        fi
    done
}

kiosk_apply() {
    _kdir=$(kiosk_dir)
    mkdir -p "$_kdir" || return 0
    : > "$_kdir/applied"
    _klauncher=$(kiosk_role HOME)
    [ "$_klauncher" = "$LOCATOR_PACKAGE" ] && _klauncher=""
    printf '%s\n' "$_klauncher" > "$_kdir/launcher"
    kiosk_suspend_candidates
    kiosk_steps
    log "kiosk hardening applied"
    kiosk_log_refused
}

# Undoes what is in effect; a failure is logged once and retried on the next tick, which never hardens.
kiosk_restore() {
    _kdir=$(kiosk_dir)
    _kfailed=""
    # Marks a restore in progress, so a LOCKED tick that follows a partial restore re-suspends at once.
    : > "$_kdir/restoring"
    for _kstep in home bar; do
        [ -e "$_kdir/done.$_kstep" ] || continue
        if "kiosk_undo_$_kstep"; then rm -f "$_kdir/done.$_kstep"; else _kfailed=1; fi
    done
    if [ -s "$_kdir/suspended" ]; then
        : > "$_kdir/suspended.left"
        while IFS= read -r _kpkg; do
            [ -n "$_kpkg" ] || continue
            if _kout=$(pm unsuspend --user 0 "$_kpkg" < /dev/null 2>&1) &&
                echo "$_kout" | grep -q 'new suspended state: false'; then
                continue
            fi
            echo "$_kpkg" >> "$_kdir/suspended.left"
            _kfailed=1
        done < "$_kdir/suspended"
        mv -f "$_kdir/suspended.left" "$_kdir/suspended"
    fi
    if [ -n "$_kfailed" ]; then
        [ -e "$_kdir/logged.restore" ] || { log "kiosk: restore step failed"; : > "$_kdir/logged.restore"; }
        return 0
    fi
    rm -rf "$_kdir"
    log "kiosk hardening removed"
}

# New icon apps and apps that stopped playing are suspended. The tick calls it only while applied and LOCKED.
kiosk_maintain() {
    kiosk_applied || return 0
    kiosk_suspend_candidates
    kiosk_log_refused
}

# True when the foreground component $1 may stay in front.
kiosk_allowed() {
    _kfgpkg=${1%%/*}
    _kclass=${1#*/}
    case "$_kclass" in
        "$KIOSK_CLASS" | "$KIOSK_ALIAS_CLASS" | .kiosk.ClockLockActivity | .kiosk.KioskHome)
            [ "$_kfgpkg" = "$LOCATOR_PACKAGE" ] && return 0 ;;
    esac
    [ "$_kfgpkg" = com.android.systemui ] && return 0
    for _kscreen in $KIOSK_ALLOWED_SCREENS; do
        [ "${_kclass##*.}" = "$_kscreen" ] && return 0
    done
    [ "$_kfgpkg" = "$(kiosk_role EMERGENCY)" ]
}

# Returns the kiosk to the front when a screen that is not allowed is there. Silent.
kiosk_foreground() {
    _kfg=$(dumpsys activity activities < /dev/null 2>/dev/null |
        sed -n 's/.*topResumedActivity=[^{]*{[^ ]* [^ ]* \([^ ]*\).*/\1/p' | head -n 1)
    [ -n "$_kfg" ] || return 0
    kiosk_allowed "$_kfg" && return 0
    am start -n "$LOCATOR_PACKAGE/$KIOSK_CLASS" < /dev/null > /dev/null 2>&1 || :
}

kiosk_tick() {
    KIOSK_N=$((KIOSK_N + 1))
    if [ $(((KIOSK_N - 1) % KIOSK_INSTALL_TICKS)) -eq 0 ]; then
        KIOSK_INSTALLED=$(locator_apk)
    fi
    _kstate=$(kiosk_state)
    if [ "$_kstate" = UNKNOWN ]; then
        # Start-up grace: a remembered hardening holds while the locator is not up yet.
        if kiosk_applied && [ "$KIOSK_N" -lt "$KIOSK_GRACE_TICKS" ]; then _kstate=LOCKED; else _kstate=NORMAL; fi
    fi
    if [ "$_kstate" = LOCKED ]; then
        if kiosk_applied; then
            if [ -e "$(kiosk_dir)/restoring" ]; then
                rm -f "$(kiosk_dir)/restoring"
                kiosk_suspend_candidates
                kiosk_log_refused
            fi
            kiosk_steps
            kiosk_foreground
            [ $((KIOSK_N % (WATCH_INTERVAL / KIOSK_TICK))) -eq 0 ] && kiosk_maintain
        else
            kiosk_apply
        fi
    elif kiosk_applied; then
        kiosk_restore
    fi
    return 0
}

# Once, at loop start: re-applies a remembered hardening without waiting for the locator.
kiosk_boot() {
    kiosk_applied || return 0
    _kdir=$(kiosk_dir)
    rm -f "$_kdir"/done.*
    kiosk_steps
    [ -f "$_kdir/suspended" ] || return 0
    while IFS= read -r _kpkg; do
        [ -n "$_kpkg" ] && pm suspend --user 0 "$_kpkg" < /dev/null > /dev/null 2>&1
    done < "$_kdir/suspended"
    return 0
}

kiosk_loop() {
    kiosk_boot
    while true; do
        kiosk_tick || :
        sleep "$KIOSK_TICK"
    done
}

# Starts the single kiosk loop in the background, stopping one left from before.
kiosk_start() {
    _krun=${KIOSK_RUN_DIR:-/dev/atalaya}
    mkdir -p "$_krun" 2>/dev/null
    _kold=$(cat "$_krun/loop.pid" 2>/dev/null)
    [ -n "$_kold" ] && kill -0 "$_kold" 2>/dev/null && kill "$_kold" 2>/dev/null
    kiosk_loop &
    echo "$!" > "$_krun/loop.pid"
}
