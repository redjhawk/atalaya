#!/bin/sh
# Tests of the agent's scripts through their behaviour: the commands they run (pm, am) against fakes that record
# each call, and the files they write. Runs with any POSIX sh: `sh agent/tests/run.sh`, `busybox sh agent/tests/run.sh`.
set -u
here=$(cd "$(dirname "$0")" && pwd)
module="$here/../module"
failures=0
tests=0
# shellcheck source=agent/tests/support.sh
. "$here/support.sh"

# A fresh fake device: fake commands in PATH, state in files, every call recorded in $WORK/calls.
setup() {
    WORK=$(mktemp -d)
    mkdir -p "$WORK/bin" "$WORK/adb"
    export ATALAYA_DIR="$WORK/adb" ATALAYA_CONF="$WORK/adb/agent.conf" ATALAYA_LOG="$WORK/adb/agent.log" WORK
    export LOCATOR_STASH_DIR="$WORK/adb/apk"
    mkdir -p "$WORK/run"
    # The kiosk state file the locator publishes (contract.md 1) and the single-loop pid directory, under $WORK.
    export KIOSK_STATE_FILE="$WORK/dev/locator-state" KIOSK_RUN_DIR="$WORK/run"
    : > "$WORK/calls"
    # Commands that only record: settings, input, svc and wm are faked so that any call to them is visible.
    for cmd in pidof getprop settings input svc wm; do
        cat > "$WORK/bin/$cmd" <<FAKE
#!/bin/sh
echo "$cmd \$*" >> "\$WORK/calls"
case "$cmd" in
    pidof) [ -f "\$WORK/running" ] && echo 1234 ;;
    getprop) echo 1 ;;
esac
exit 0
FAKE
        chmod +x "$WORK/bin/$cmd"
    done
    # pm: path and install as before; suspend and unsuspend keep the suspended packages in $WORK/dev/suspended.
    # A package listed in dev/refuse-suspend is refused (exit 0, state false); one in dev/fail-unsuspend fails.
    cat > "$WORK/bin/pm" <<'FAKE'
#!/bin/sh
echo "pm $*" >> "$WORK/calls"
dev="$WORK/dev"
last=""
for a in "$@"; do last=$a; done
case "$1" in
    path) [ -f "$WORK/apk" ] && echo "package:$(cat "$WORK/apk")" ;;
    install | install-multiple)
        [ -f "$WORK/pm-install-fails" ] && exit 1
        reinstalled=$(ls "$ATALAYA_DIR"/apk/*.apk 2>/dev/null | head -n 1)
        [ -n "$reinstalled" ] && printf '%s\n' "$reinstalled" > "$WORK/apk" ;;
    suspend)
        if grep -qxF "$last" "$dev/refuse-suspend" 2>/dev/null; then
            echo "Package $last new suspended state: false"
        else
            grep -qxF "$last" "$dev/suspended" 2>/dev/null || echo "$last" >> "$dev/suspended"
            echo "Package $last new suspended state: true"
        fi ;;
    unsuspend)
        if grep -qxF "$last" "$dev/fail-unsuspend" 2>/dev/null; then
            echo "Error: cannot unsuspend package" >&2
            exit 1
        fi
        grep -vxF "$last" "$dev/suspended" > "$dev/suspended.tmp"
        mv "$dev/suspended.tmp" "$dev/suspended"
        echo "Package $last new suspended state: false" ;;
esac
exit 0
FAKE
    # dumpsys: the locator's package state as before; for any other package (with a fake device), its suspension;
    # media sessions from dev/playing ("<pkg> <state>", 3 = playing); the foreground from dev/fg.
    cat > "$WORK/bin/dumpsys" <<'FAKE'
#!/bin/sh
echo "dumpsys $*" >> "$WORK/calls"
dev="$WORK/dev"
case "$1" in
    media_session)
        echo "MEDIA SESSION SERVICE (dumpsys media_session)"
        echo "  Sessions Stack:"
        cat "$dev/playing" 2>/dev/null | while read -r pkg st; do
            [ -n "$pkg" ] || continue
            echo "    fake-session $pkg/fake-id-1234 (userId=0)"
            echo "      ownerPid=1234, ownerUid=10123, userId=0"
            echo "      package=$pkg"
            echo "      active=true"
            echo "      state=PlaybackState {state=$st, position=0, buffered position=0, speed=1.0, updated=1, actions=0, custom actions=[], active item id=-1, error=null}"
        done ;;
    activity)
        echo "ACTIVITY MANAGER ACTIVITIES (dumpsys activity activities)"
        fg=$(cat "$dev/fg" 2>/dev/null)
        if [ -n "$fg" ]; then
            echo "  topResumedActivity=ActivityRecord{1a2b3c4 u0 $fg t42}"
            echo "    ResumedActivity: ActivityRecord{1a2b3c4 u0 $fg t42}"
        fi ;;
    package)
        if [ -d "$dev" ] && [ "${2:-}" != com.jorge.locator ]; then
            s=false
            grep -qxF "$2" "$dev/suspended" 2>/dev/null && s=true
            echo "Packages:"
            echo "  Package [$2] (5f3e2a1):"
            echo "    User 0: ceDataInode=1 installed=true hidden=false suspended=$s stopped=false"
        else
            [ -f "$WORK/granted" ] && cat "$WORK/granted"
        fi ;;
    *) [ -f "$WORK/granted" ] && cat "$WORK/granted" ;;
esac
exit 0
FAKE
    # am must be able to fail; `am start -n <component>` brings that component to the foreground.
    cat > "$WORK/bin/am" <<'FAKE'
#!/bin/sh
echo "am $*" >> "$WORK/calls"
[ -f "$WORK/am-fails" ] && exit 1
[ "$1 $2" = "start -n" ] && [ -d "$WORK/dev" ] && printf '%s\n' "$3" > "$WORK/dev/fg"
exit 0
FAKE
    # cmd: the call-screening role holder in $WORK/role_holder (role_read_fails / role_add_fails make it fail); the
    # home role holder in dev/home (dev/fail-home makes setting it fail), other roles in dev/roles ("DIALER <pkg>"),
    # status bar disable flags in dev/bar (empty = enabled; dev/fail-bar makes it fail), icon apps in dev/apps, the
    # alarm clock from the CLOCK role line.
    cat > "$WORK/bin/cmd" <<'FAKE'
#!/bin/sh
echo "cmd $*" >> "$WORK/calls"
dev="$WORK/dev"
last=""
for a in "$@"; do last=$a; done
case "$1 $2" in
    "role get-role-holders")
        case "$last" in
            android.app.role.CALL_SCREENING)
                [ -f "$WORK/role_read_fails" ] && exit 1
                [ -f "$WORK/role_holder" ] && cat "$WORK/role_holder" ;;
            android.app.role.HOME) cat "$dev/home" 2>/dev/null ;;
            android.app.role.*) sed -n "s/^${last#android.app.role.} //p" "$dev/roles" 2>/dev/null ;;
        esac ;;
    "role add-role-holder")
        case " $* " in
            *" android.app.role.CALL_SCREENING "*)
                [ -f "$WORK/role_add_fails" ] && exit 1
                printf '%s\n' "$last" > "$WORK/role_holder" ;;
            *" android.app.role.HOME "*)
                if [ -f "$dev/fail-home" ]; then echo "Error: no home activity" >&2; exit 1; fi
                printf '%s\n' "$last" > "$dev/home" ;;
        esac ;;
    "role remove-role-holder")
        case " $* " in
            *" android.app.role.HOME "*)
                if [ -f "$dev/fail-home" ]; then exit 1; fi
                [ "$(cat "$dev/home")" = "$last" ] && : > "$dev/home" ;;
        esac ;;
    "statusbar send-disable-flag")
        if [ -f "$dev/fail-bar" ]; then echo "Error: statusbar" >&2; exit 1; fi
        shift 2
        if [ "$*" = none ]; then : > "$dev/bar"; else echo "$*" > "$dev/bar"; fi ;;
    "package query-activities")
        echo "$(grep -c . "$dev/apps") activities found:"
        while read -r p; do
            echo "  priority=0 preferredOrder=0 match=0x108000 specificIndex=-1 isDefault=false"
            echo "$p/$p.MainActivity"
        done < "$dev/apps" ;;
    "package resolve-activity")
        case " $* " in
            *" android.intent.action.SHOW_ALARMS "*)
                echo "priority=0 preferredOrder=0 match=0x108000 specificIndex=-1 isDefault=true"
                echo "$(sed -n 's/^CLOCK //p' "$dev/roles")/.AlarmClock" ;;
        esac ;;
esac
exit 0
FAKE
    chmod +x "$WORK/bin/pm" "$WORK/bin/dumpsys" "$WORK/bin/am" "$WORK/bin/cmd"
    export ROLE_FAILED_FILE="$WORK/adb/role-failed"
    # By default the locator already holds the call-screening role, so a quiet cycle stays quiet.
    echo com.jorge.locator > "$WORK/role_holder"
    PATH="$WORK/bin:$PATH"
    # busybox sh runs its applets before PATH: the fakes must win in every shell (#215).
    use_fakes_as_functions "$WORK/bin"
    # By default the locator declares the eight permissions and all are granted.
    fake_permissions "$ALL" "$ALL"
    # shellcheck source=agent/module/lib/agent.sh
    . "$module/lib/agent.sh"
    # shellcheck source=agent/module/lib/kiosk.sh
    . "$module/lib/kiosk.sh"
}

teardown() { rm -rf "$WORK"; }

ALL="ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION ACCESS_BACKGROUND_LOCATION POST_NOTIFICATIONS ACTIVITY_RECOGNITION SEND_SMS CALL_PHONE ANSWER_PHONE_CALLS"
FIVE="ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION ACCESS_BACKGROUND_LOCATION POST_NOTIFICATIONS ACTIVITY_RECOGNITION"
NEW3="SEND_SMS CALL_PHONE ANSWER_PHONE_CALLS"
FOUR="ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION ACCESS_BACKGROUND_LOCATION POST_NOTIFICATIONS"

# What `dumpsys package` prints for the locator, as on the reference device: $1 the permissions it declares
# (requested), $2 those granted now. Other declared permissions and sections are there as well.
fake_permissions() {
    {
        echo "    declared permissions:"
        echo "      com.jorge.locator.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION: prot=signature"
        echo "    requested permissions:"
        for p in $1; do echo "      android.permission.$p"; done
        echo "      android.permission.FOREGROUND_SERVICE"
        echo "      android.permission.INTERNET"
        echo "    install permissions:"
        echo "      android.permission.INTERNET: granted=true"
        echo "    User 0: ceDataInode=1 installed=true hidden=false"
        echo "      runtime permissions:"
        for p in $1; do
            case " $2 " in
                *" $p "*) echo "        android.permission.$p: granted=true, flags=[ USER_SENSITIVE_WHEN_GRANTED ]" ;;
                *) echo "        android.permission.$p: granted=false, flags=[ USER_SENSITIVE_WHEN_GRANTED ]" ;;
            esac
        done
    } > "$WORK/granted"
}

check() {
    tests=$((tests + 1))
    if [ "$2" = "$3" ]; then :; else
        failures=$((failures + 1))
        printf 'FAIL %s\n  expected: %s\n  actual:   %s\n' "$1" "$2" "$3"
    fi
}

calls() { grep -c "^$1" "$WORK/calls" || true; }

# ---- configuration ----

setup
load_config
check "defaults without agent.conf" "com.jorge.locator 300" "$LOCATOR_PACKAGE $WATCH_INTERVAL"
teardown

setup
printf '# comment\nLOCATOR_PACKAGE=org.example.locator\nWATCH_INTERVAL=60\n' > "$ATALAYA_CONF"
load_config
check "agent.conf overrides the defaults" "org.example.locator 60" "$LOCATOR_PACKAGE $WATCH_INTERVAL"
teardown

setup
printf 'LOCATOR_PACKAGE=x;touch %s/pwned\nWATCH_INTERVAL=5\nWATCH_INTERVAL=abc\nOTHER=1\ntouch %s/pwned2\n' "$WORK" "$WORK" > "$ATALAYA_CONF"
load_config
check "invalid values and unknown keys are ignored" "com.jorge.locator 300" "$LOCATOR_PACKAGE $WATCH_INTERVAL"
check "agent.conf is parsed, never run" "no" "$([ -e "$WORK/pwned" ] || [ -e "$WORK/pwned2" ] && echo yes || echo no)"
teardown

setup
printf 'WATCH_INTERVAL=45' > "$ATALAYA_CONF"
load_config
check "a last line without newline is read" "45" "$WATCH_INTERVAL"
teardown

# ---- watchdog cycle ----

setup
out=$(check_once "")
check "locator not installed: nothing is granted or started" "0 0 " "$(calls 'pm grant') $(calls am) $out"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
out=$(check_once "")
check "TC-071a first cycle grants the eight permissions" "8" "$(calls 'pm grant com.jorge.locator')"
for p in $NEW3; do
    check "TC-071a the first cycle grants $p once" "1" "$(calls "pm grant com.jorge.locator android.permission.$p\$")"
done
check "the background permission is one of them" "1" \
    "$(calls 'pm grant com.jorge.locator android.permission.ACCESS_BACKGROUND_LOCATION')"
check "activity recognition is one of them (#82)" "1" \
    "$(calls 'pm grant com.jorge.locator android.permission.ACTIVITY_RECOGNITION')"
check "a stopped locator is started idle, as after a boot" \
    "am start-foreground-service -n com.jorge.locator/.LocationService -a com.jorge.locator.action.BOOT" \
    "$(grep '^am' "$WORK/calls")"
check "the cycle returns the APK it applied the permissions for" "package:/data/app/locator-1/base.apk" "$out"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-003 same APK and running: no pm grant and no start" "0 0" "$(calls 'pm grant') $(calls am)"
teardown

setup
echo /data/app/locator-2/base.apk > "$WORK/apk"
touch "$WORK/running"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-071b an updated locator gets its eight permissions again" "8" "$(calls 'pm grant')"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-071b same APK, running, eight granted: no pm grant and no log" "0 0" \
    "$(calls 'pm grant') $(grep -c . "$ATALAYA_LOG" 2>/dev/null || echo 0)"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
fake_permissions "$ALL" "ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION POST_NOTIFICATIONS ACTIVITY_RECOGNITION $NEW3"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "a revoked permission is granted again on the next cycle" "8" "$(calls 'pm grant')"
teardown

for revoked in $NEW3; do
    setup
    echo /data/app/locator-1/base.apk > "$WORK/apk"
    touch "$WORK/running"
    fake_permissions "$ALL" "$(for q in $ALL; do [ "$q" = "$revoked" ] || printf '%s ' "$q"; done)"
    check_once "package:/data/app/locator-1/base.apk" > /dev/null
    check "TC-071c $revoked revoked alone is granted again on that cycle" "1" \
        "$(calls "pm grant com.jorge.locator android.permission.$revoked\$")"
    teardown
done

# A locator before #151 declares only the five: the three new ones are neither granted nor missing.
setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
fake_permissions "$FIVE" "$FIVE"
check_once "" > /dev/null
check "TC-071d a locator declaring five gets 5 grants, none of the three new" "5 0 0 0" \
    "$(calls 'pm grant') $(for p in $NEW3; do printf '%s ' "$(calls "pm grant com.jorge.locator android.permission.$p\$")"; done | sed 's/ $//')"
check "TC-071d a locator declaring five: no grant fails" "0" "$(grep -c 'grant failed' "$ATALAYA_LOG")"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
fake_permissions "$FIVE" "$FIVE"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-071d five declared and granted, same APK: no grant and no log" "0 0" \
    "$(calls 'pm grant') $(grep -c . "$ATALAYA_LOG" 2>/dev/null || echo 0)"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
fake_permissions "$FIVE SEND_SMS" ""
check_once "" > /dev/null
check "TC-071d five plus only SEND_SMS declared: 6 grants" "6" "$(calls 'pm grant')"
teardown

# TC-076 (contract): the three listed as requested (as the locator manifest of TC-070 declares them) with granted=false; the grant command has its documented shape.
setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
fake_permissions "$ALL" "$FIVE"
check_once "" > /dev/null
check "TC-076 the grant calls are exactly pm grant <package> android.permission.<NAME> for the eight" \
    "$(for p in $ALL; do echo "pm grant com.jorge.locator android.permission.$p"; done | sort)" \
    "$(grep '^pm grant' "$WORK/calls" | sort)"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
fake_permissions "$ALL" "$FOUR"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "a revoked activity recognition is granted again (#82)" "1" \
    "$(calls 'pm grant com.jorge.locator android.permission.ACTIVITY_RECOGNITION')"
teardown

# A locator that does not declare activity recognition yet (before #83): the agent grants the other four and
# neither grants nor misses the fifth, so a quiet cycle stays quiet.
setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
fake_permissions "$FOUR" "$FOUR"
check_once "" > /dev/null
check "a permission the locator does not declare is not granted" "4 0" \
    "$(calls 'pm grant') $(calls 'pm grant com.jorge.locator android.permission.ACTIVITY_RECOGNITION')"
check "and no grant fails" "0" "$(grep -c 'grant failed' "$ATALAYA_LOG")"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
fake_permissions "$FOUR" "$FOUR"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-004 an undeclared permission does not count as missing" "0 0" "$(calls 'pm grant') $(grep -c . "$ATALAYA_LOG" 2>/dev/null || echo 0)"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
: > "$WORK/granted"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-071e unreadable permission state counts as missing: the eight are granted" "8" "$(calls 'pm grant')"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/am-fails"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "a failed start is logged" "1" "$(grep -c 'locator start failed' "$ATALAYA_LOG")"
teardown

setup
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "a locator that disappears is logged" "1" "$(grep -c 'locator not installed' "$ATALAYA_LOG")"
teardown

# ---- persistence: the locator comes back if it is removed (#94) ----

# An installed locator, with its APK as a real file so the agent can copy it.
install_fake_locator() {
    mkdir -p "$WORK/app"
    echo fake-apk-bytes > "$WORK/app/base.apk"
    echo "$WORK/app/base.apk" > "$WORK/apk"
}

setup
install_fake_locator
out=$(check_once "")
check "the locator is copied to the stash on first sight" "yes" \
    "$([ -f "$ATALAYA_DIR/apk/0.apk" ] && echo yes || echo no)"
teardown

# A quiet cycle copies nothing: same APK, granted and running.
setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
rm -rf "$ATALAYA_DIR/apk"
check_once "$out" > /dev/null
check "a quiet cycle does not copy the locator again" "no" \
    "$([ -d "$ATALAYA_DIR/apk" ] && echo yes || echo no)"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
# The user uninstalls the locator.
rm -f "$WORK/apk" "$WORK/app/base.apk"
check_once "$out" > /dev/null
check "an uninstalled locator is reinstalled from the stash" "1" "$(calls 'pm install')"
check "the reinstall is logged" "1" "$(grep -c 'locator reinstalled' "$ATALAYA_LOG")"
check "the reinstall warns that enrolment is needed" "1" "$(grep -c 'enrolment needed' "$ATALAYA_LOG")"
check "the locator is installed again after the cycle" "yes" \
    "$([ -f "$WORK/apk" ] && echo yes || echo no)"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
rm -f "$WORK/apk" "$WORK/app/base.apk"
touch "$WORK/pm-install-fails"
check_once "$out" > /dev/null
check "a failed reinstall is logged as such" "1" "$(grep -c 'locator reinstall failed' "$ATALAYA_LOG")"
check "a failed reinstall does not also log 'not installed'" "0" "$(grep -c 'locator not installed' "$ATALAYA_LOG")"
teardown

# No stash yet (never seen installed): the old behaviour stands.
setup
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "without a stash, a missing locator is not reinstalled" "0" "$(calls 'pm install')"
check "and it is still logged as not installed" "1" "$(grep -c 'locator not installed' "$ATALAYA_LOG")"
teardown

# ---- call-screening role (#134) ----

ADD_ROLE='cmd role add-role-holder'
logged() { grep -c "$1" "$ATALAYA_LOG" 2>/dev/null || true; }
log_size() { if [ -f "$ATALAYA_LOG" ]; then wc -c < "$ATALAYA_LOG" | tr -d ' '; else echo 0; fi; }
holder() { cat "$WORK/role_holder" 2>/dev/null; }
# Every `cmd role` call that names something other than the call-screening role and the given package.
foreign_role_calls() {
    grep '^cmd role' "$WORK/calls" | grep -vxE \
        "cmd role (get-role-holders --user 0 android\.app\.role\.CALL_SCREENING|add-role-holder --user 0 android\.app\.role\.CALL_SCREENING $1)" || true
}
# Role log lines, timestamp stripped, that are not exactly one of the two fixed strings.
odd_role_lines() {
    grep 'role' "$ATALAYA_LOG" 2>/dev/null | cut -d' ' -f3- |
        grep -vxE 'call screening role (assigned|failed)' || true
}
other_role_calls=""
other_role_lines=""

setup
install_fake_locator
: > "$WORK/role_holder"
check_once "" > /dev/null
check "TC-001 a missing role is assigned in the same cycle" \
    "cmd role add-role-holder --user 0 android.app.role.CALL_SCREENING com.jorge.locator" "$(grep "^$ADD_ROLE" "$WORK/calls")"
check "TC-001 the locator holds the role after the cycle" "com.jorge.locator" "$(holder)"
check "TC-001 the assignment is logged once" "1" "$(logged 'call screening role assigned')"
other_role_calls="$other_role_calls$(foreign_role_calls com.jorge.locator)"
other_role_lines="$other_role_lines$(odd_role_lines)"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
size=$(log_size)
rm -rf "$ATALAYA_DIR/apk"
: > "$WORK/calls"
check_once "$out" > /dev/null
check_once "$out" > /dev/null
check_once "$out" > /dev/null
check "TC-002 a held role is not assigned again" "0" "$(calls "$ADD_ROLE")"
check "TC-002 a quiet cycle reads the role holders" "yes" \
    "$([ "$(calls 'cmd role get-role-holders')" -ge 1 ] && echo yes || echo no)"
check "TC-002 a quiet cycle with the role logs nothing" "$size" "$(log_size)"
check "TC-002 a quiet cycle with the role copies nothing" "no" "$([ -d "$ATALAYA_DIR/apk" ] && echo yes || echo no)"
teardown

setup
install_fake_locator
: > "$WORK/role_holder"
rm -f "$ROLE_FAILED_FILE"
check_once "" > /dev/null
check "TC-003 the first cycle after boot assigns the role" "1 com.jorge.locator" "$(calls "$ADD_ROLE") $(holder)"
check "TC-003 the boot assignment is logged" "1" "$(logged 'call screening role assigned')"
check "TC-003 a locator stopped at boot is started in the same cycle" "1" "$(calls 'am start-foreground-service')"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
mkdir -p "$WORK/app2"
echo updated-apk-bytes > "$WORK/app2/base.apk"
echo "$WORK/app2/base.apk" > "$WORK/apk"
: > "$WORK/role_holder"
: > "$WORK/calls"
check_once "$out" > /dev/null
check "TC-004 an updated locator gets its permissions" "8" "$(calls 'pm grant')"
check "TC-004 an updated locator is copied again" "updated-apk-bytes" "$(cat "$ATALAYA_DIR/apk/0.apk" 2>/dev/null)"
check "TC-004 an updated locator without the role gets it" "1" "$(calls "$ADD_ROLE")"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
mkdir -p "$WORK/app2"
echo updated-apk-bytes > "$WORK/app2/base.apk"
echo "$WORK/app2/base.apk" > "$WORK/apk"
: > "$WORK/calls"
check_once "$out" > /dev/null
check "TC-004 an updated locator that still holds the role is not assigned" "0" "$(calls "$ADD_ROLE")"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
check_once "$out" > /dev/null
echo org.example.dialer > "$WORK/role_holder"
check_once "$out" > /dev/null
check "TC-005 a role taken by another app is assigned back" "com.jorge.locator" "$(holder)"
check "TC-005 the reassignment is logged once" "1" "$(logged 'call screening role assigned')"
other_role_calls="$other_role_calls$(foreign_role_calls com.jorge.locator)"
other_role_lines="$other_role_lines$(odd_role_lines)"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
: > "$WORK/role_holder"
check_once "$out" > /dev/null
check "TC-005 a role removed in Settings is assigned back" "com.jorge.locator 1" \
    "$(holder) $(logged 'call screening role assigned')"
teardown

setup
install_fake_locator
touch "$WORK/running" "$WORK/role_read_fails"
check_once "" > /dev/null
check "TC-006 an unreadable holder is assigned as if missing" "1" "$(calls "$ADD_ROLE")"
check "TC-006 the assignment after an unreadable holder is logged" "1" "$(logged 'call screening role assigned')"
teardown

# A locator whose role assignment fails (for example, older than #133), APK path A.
role_failing_twice() {
    install_fake_locator
    : > "$WORK/role_holder"
    touch "$WORK/role_add_fails"
    out=$(check_once "")
    out=$(check_once "$out")
}

setup
role_failing_twice
check "TC-007 a failed assignment is retried every cycle" "2" "$(calls "$ADD_ROLE")"
check "TC-007 a failed assignment is logged once per APK" "1" "$(logged 'call screening role failed')"
check "TC-007 a failed assignment does not stop the permissions" "8" "$(calls 'pm grant')"
check "TC-007 a failed assignment does not stop the copy" "yes" \
    "$([ -f "$ATALAYA_DIR/apk/0.apk" ] && echo yes || echo no)"
check "TC-007 a failed assignment does not stop the start" "yes" \
    "$([ "$(calls 'am start-foreground-service')" -ge 1 ] && echo yes || echo no)"
other_role_calls="$other_role_calls$(foreign_role_calls com.jorge.locator)"
other_role_lines="$other_role_lines$(odd_role_lines)"
teardown

setup
role_failing_twice
mkdir -p "$WORK/app2"
echo updated-apk-bytes > "$WORK/app2/base.apk"
echo "$WORK/app2/base.apk" > "$WORK/apk"
out=$(check_once "$out")
check "TC-008 a failure on a new APK is logged again" "2" "$(logged 'call screening role failed')"
check_once "$out" > /dev/null
check "TC-008 a failure on the same new APK is not logged again" "2" "$(logged 'call screening role failed')"
teardown

setup
role_failing_twice
rm -f "$WORK/role_add_fails"
check_once "$out" > /dev/null
check "TC-009 an assignment that works again gives the role" "com.jorge.locator" "$(holder)"
check "TC-009 the success after failures is logged" "1" "$(logged 'call screening role assigned')"
teardown

setup
: > "$WORK/role_holder"
check_once "" > /dev/null
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-010 a locator not installed is never given the role" "0" "$(calls 'cmd role')"
teardown

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
rm -f "$WORK/apk" "$WORK/app/base.apk"
: > "$WORK/role_holder"
: > "$WORK/calls"
check_once "$out" > /dev/null
check "TC-011 a locator reinstalled from the stash gets the role in the same cycle" "1 1" \
    "$(calls 'pm install') $(calls "$ADD_ROLE")"
teardown

setup
printf 'LOCATOR_PACKAGE=org.example.locator\n' > "$ATALAYA_CONF"
load_config
install_fake_locator
: > "$WORK/role_holder"
check_once "" > /dev/null
check "TC-012 the package from agent.conf is the one given the role" \
    "cmd role add-role-holder --user 0 android.app.role.CALL_SCREENING org.example.locator" \
    "$(grep "^$ADD_ROLE" "$WORK/calls")"
check "TC-012 with a custom package no other role or package is touched" "" "$(foreign_role_calls org.example.locator)"
teardown

check "TC-012 the agent touches only the call-screening role of the locator" "" "$other_role_calls"
check "TC-012 the role log lines are exactly the two fixed strings" "" "$other_role_lines"

setup
install_fake_locator
touch "$WORK/running"
out=$(check_once "")
size=$(log_size)
fake_permissions "$ALL" "$FOUR"
: > "$WORK/calls"
check_once "$out" > /dev/null
check "TC-014 a revoked permission with the role held is granted again" "8" "$(calls 'pm grant')"
check "TC-014 a revoked permission with the role held does not assign it" "0" "$(calls "$ADD_ROLE")"
check "TC-014 only the permission line is logged" "permissions applied" \
    "$(tail -c +"$((size + 1))" "$ATALAYA_LOG" | cut -d' ' -f3-)"
teardown

# TC-016 is manual, on the reference device (README checklist); it is not run here.
# README (FR-AGENTROLE-010): the role is documented with the code's log strings.
readme="$here/../README.md"
section() { sed -n "/^## $1/,/^## /p" "$readme"; }
check "TC-015 'What it does today' documents the call-screening role every cycle" "yes yes" \
    "$(section 'What it does today' | grep -qi 'call.screening role' && echo yes || echo no) $(section 'What it does today' | grep -qi 'every cycle' && echo yes || echo no)"
check "TC-015 'Contract with the locator' documents the role and the quiet-cycle read" "yes yes yes yes" \
    "$(section 'Contract with the locator' | grep -qi 'call.screening role' && echo yes || echo no) $(section 'Contract with the locator' | grep -qi 'quiet cycle' && echo yes || echo no) $(section 'Contract with the locator' | grep -q 'call screening role assigned' && echo yes || echo no) $(section 'Contract with the locator' | grep -q 'call screening role failed' && echo yes || echo no)"
check "TC-015 the manual checklist checks the role after removal and after a reboot" "yes yes" \
    "$(section 'Manual checklist' | grep -q 'call screening role assigned' && echo yes || echo no) $(section 'Manual checklist' | grep -i 'role' | grep -qi 'reboot' && echo yes || echo no)"

# ---- log ----

setup
LOG_LIMIT=100
i=0
while [ $i -lt 20 ]; do log "line $i"; i=$((i + 1)); done
check "the log is rotated once past its limit" "yes" \
    "$([ -f "$ATALAYA_LOG.1" ] && [ "$(wc -c < "$ATALAYA_LOG")" -le 130 ] && echo yes || echo no)"
teardown

# ---- the fakes win in every shell (#215) ----

# TC-005: the stopped and the running answers of the fake pidof are both seen, so no system pidof can pass.
setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
stopped=$(calls am)
: > "$WORK/calls"
touch "$WORK/running"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "TC-005 a stopped locator is started and a running one is not" "1 0" "$stopped $(calls am)"
teardown

# TC-006: every fake runs, not the system command or the busybox applet: each one records its call.
setup
for cmd in pm am pidof getprop dumpsys; do
    : > "$WORK/calls"
    "$cmd" probe > /dev/null 2>&1
    check "TC-006 the fake $cmd is the one that runs" "1" "$(calls "$cmd probe")"
done
teardown

# TC-006: a fake read back by the module inside a command substitution gives its marker value.
setup
touch "$WORK/running"
check "TC-006 the module reads the fake pidof's marker value" "1234" "$(pidof com.jorge.locator)"
teardown

# TC-007: in a subshell (as the module's command substitutions run) the fake still wins over any applet.
setup
check "TC-007 the fake pidof wins in a subshell, stopped and running" "|1234" \
    "$( (pidof x) )|$(touch "$WORK/running"; (pidof x))"
teardown

# TC-008: a new fake (here an applet name busybox has) is used once it is in the fakes directory, no list edited.
setup
printf '#!/bin/sh\necho fake-hostname-marker\n' > "$WORK/bin/hostname"
chmod +x "$WORK/bin/hostname"
use_fakes_as_functions "$WORK/bin"
check "TC-008 a new fake is used like the existing ones" "fake-hostname-marker" "$(hostname)"
teardown

# ---- scope (SCOPE.md, ADR 0003) ----

# FR-AGENTROLE-009: outside the kiosk hardening (FR-AGENTKIOSK, lib/kiosk.sh) the module touches only the
# call-screening role; the kiosk hardening reads HOME, DIALER and EMERGENCY and changes only HOME.
not_kiosk=$(for f in "$module"/*.sh "$module"/lib/*.sh; do [ "${f##*/}" = kiosk.sh ] || echo "$f"; done)
# shellcheck disable=SC2086 # the file list is split on purpose
check "TC-013 outside the kiosk hardening the module uses no role other than call screening" "" \
    "$(cat $not_kiosk | grep 'cmd role' | grep -v 'CALL_SCREENING_ROLE' || true)"
# shellcheck disable=SC2086 # the file list is split on purpose
check "TC-013 outside the kiosk hardening the call-screening role is the only role constant" "" \
    "$(cat $not_kiosk | grep -oE 'android\.app\.role\.[A-Z_]+' | grep -vx 'android.app.role.CALL_SCREENING' || true)"
check "TC-013 the kiosk hardening reads only the HOME, DIALER and EMERGENCY roles" "" \
    "$(grep -oE 'android\.app\.role\.[A-Z_]+|kiosk_role [A-Z_]+' "$module/lib/kiosk.sh" |
        sed 's/^android\.app\.role\.//; s/^kiosk_role //' | grep -vxE 'HOME|DIALER|EMERGENCY' || true)"
check "TC-013 the kiosk hardening changes only the HOME role" "" \
    "$(grep -E 'cmd role (add|remove)-role-holder' "$module/lib/kiosk.sh" | grep -v 'android\.app\.role\.HOME ' || true)"

# A copy of the module in a temporary directory; the module under agent/module/ is never edited.
copy_module() {
    SCOPE=$(mktemp -d)
    cp -R "$module" "$SCOPE/module"
    copy="$SCOPE/module"
}
# plant <file relative to the copy> <line>: add an offending line to the copy.
plant() { mkdir -p "$(dirname "$copy/$1")"; printf '%s\n' "$2" >> "$copy/$1"; }
drop_copy() { chmod -R u+rwx "$SCOPE" 2>/dev/null; rm -rf "$SCOPE"; }
# fails <hits>: "fails" when a check reports something, "passes" when its output is empty.
verdict() { if [ -n "$1" ]; then echo fails; else echo passes; fi; }

# ---- kiosk: helpers ----
# Kiosk hardening (docs/specifications/agent-kiosk-hardening/, contract.md). The clock is simulated: a test calls
# kiosk_tick n times, t = n * KIOSK_TICK (1 s). No test waits real time.

KIOSK=com.jorge.locator/com.jorge.locator.kiosk.ClockLockActivity
ALIAS=com.jorge.locator/com.jorge.locator.kiosk.KioskHome
RETURN="am start -n $KIOSK"
HOME_LOCATOR="cmd role add-role-holder --user 0 android.app.role.HOME com.jorge.locator"
BCM="com.example.browser com.example.chat com.example.music"

# Fixture F: locator installed, real launcher com.example.launcher, seven icon apps, two packages without icon,
# nothing suspended, status bar enabled, nothing playing, screen off, kiosk state NORMAL.
fixture() {
    mkdir -p "$WORK/dev"
    echo /data/app/locator-1/base.apk > "$WORK/apk"
    echo com.example.launcher > "$WORK/dev/home"
    : > "$WORK/dev/bar"
    printf '%s\n' com.example.browser com.example.chat com.example.music com.example.dialer com.example.clock \
        com.example.emergency com.jorge.locator > "$WORK/dev/apps"
    printf '%s\n' com.example.gms com.example.sysui > "$WORK/dev/pkgs"
    : > "$WORK/dev/suspended"
    : > "$WORK/dev/playing"
    : > "$WORK/dev/fg"
    printf 'DIALER com.example.dialer\nEMERGENCY com.example.emergency\nCLOCK com.example.clock\n' > "$WORK/dev/roles"
    kstate NORMAL
}

kstate() { printf '%s\n' "$1" > "$KIOSK_STATE_FILE"; }
ticks() { _t=0; while [ "$_t" -lt "$1" ]; do kiosk_tick; _t=$((_t + 1)); done; }
# The lines of a file as a sorted, space-separated set; empty when the file is absent or empty.
set_of() { [ -f "$1" ] && sort -u "$1" | grep . | tr '\n' ' ' | sed 's/ $//'; }
snapshot() {
    printf 'home=%s bar=%s suspended=%s' "$(cat "$WORK/dev/home")" "$(cat "$WORK/dev/bar")" \
        "$(set_of "$WORK/dev/suspended")"
}
home() { cat "$WORK/dev/home"; }
bar() { if [ -s "$WORK/dev/bar" ]; then echo disabled; else echo enabled; fi; }
suspended() { set_of "$WORK/dev/suspended"; }
remembered() { set_of "$ATALAYA_DIR/kiosk/suspended"; }
fg() { cat "$WORK/dev/fg"; }
exact() { grep -cxF -- "$1" "$WORK/calls" || true; }
# Calls that change the device (hardening, restoration, kiosk return, or anything on settings, keys or windows).
mutations() {
    grep -cE '^(pm (suspend|unsuspend)|cmd role (add|remove)-role-holder|cmd statusbar|am start -n|settings|input|svc|wm) ' \
        "$WORK/calls" || true
}
logtext() { cat "$ATALAYA_LOG" 2>/dev/null; }
logcount() { if [ -f "$ATALAYA_LOG" ]; then grep -c -- "$1" "$ATALAYA_LOG" || true; else echo 0; fi; }
loglines() { if [ -f "$ATALAYA_LOG" ]; then grep -c . "$ATALAYA_LOG" || true; else echo 0; fi; }
yes_no() { if "$@"; then echo yes; else echo no; fi; }
# The device "reboots": home back to the launcher, bar enabled, only the given packages suspended (those suspended
# before hardening persist); the agent's files are kept.
reboot_device() {
    echo com.example.launcher > "$WORK/dev/home"
    : > "$WORK/dev/bar"
    printf '%s' "$1" | tr ' ' '\n' | grep . > "$WORK/dev/suspended"
    : > "$WORK/dev/fg"
}
# A new agent process (fresh shell, same $ATALAYA_DIR): its start-up, then the given steps; `t n` runs n ticks.
fresh_agent() {
    # shellcheck disable=SC2016
    sh -c 't() { _n=0; while [ "$_n" -lt "$1" ]; do kiosk_tick; _n=$((_n + 1)); done; }
. "$0/lib/agent.sh"; . "$0/lib/kiosk.sh"; load_config; kiosk_boot; '"$1" "$module"
}
# service.sh as Magisk starts it. The fake sleep records its argument and ends the loop that called it, so each loop
# runs one round; the test then waits (bounded, no real time) until both loops have reached their sleep.
start_service() {
    cat > "$WORK/bin/sleep" <<'FAKE'
#!/bin/sh
echo "sleep $*" >> "$WORK/calls"
kill "$PPID"
FAKE
    chmod +x "$WORK/bin/sleep"
    # A new shell does not inherit the fakes as functions: install them there too, so that the fake sleep wins over
    # the busybox applet (#215). $0 is service.sh, as when Magisk runs it.
    # shellcheck disable=SC2016
    sh -c '. "$1/support.sh"; use_fakes_as_functions "$WORK/bin"; . "$0"' "$module/service.sh" "$here"
    _w=0
    while [ "$(calls sleep)" -lt 2 ] && [ "$_w" -lt 3000 ]; do _w=$((_w + 1)); done
}
# True when the process is alive (a zombie counts as dead).
alive() { kill -0 "$1" 2>/dev/null && ! grep -q ') Z ' "/proc/$1/stat" 2>/dev/null; }
# The precondition of a case that starts from hardening applied on fixture F ($2: the expected suspended set).
given_hardened() {
    check "$1 given: hardening is applied" "com.jorge.locator disabled ${2:-$BCM}" "$(home) $(bar) $(suspended)"
}

# ---- kiosk: apply ----

setup
fixture
kstate LOCKED
ticks 10
check "TC-001 LOCKED: the locator's kiosk is the home role holder" "com.jorge.locator" "$(home)"
check "TC-001 LOCKED: status bar and quick settings are disabled" "disabled" "$(bar)"
check "TC-001 LOCKED: every icon app outside the minimum list is suspended" "$BCM" "$(suspended)"
teardown

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-002
check "TC-002 packages without icon get no pm suspend call" "0" \
    "$(grep -cE '^pm suspend .*com\.example\.(gms|sysui)$' "$WORK/calls" || true)"
check "TC-002 packages without icon are not suspended" "no" \
    "$(yes_no grep -qE 'gms|sysui' "$WORK/dev/suspended")"
teardown

setup
fixture
printf '%s\n' com.example.dialer com.example.clock com.example.emergency com.jorge.locator > "$WORK/dev/apps"
kstate LOCKED
ticks 10
check "TC-003 nothing to suspend: no pm suspend call" "0" "$(calls 'pm suspend')"
check "TC-003 nothing to suspend: home and bar are still set" "com.jorge.locator disabled" "$(home) $(bar)"
teardown

setup
fixture
echo com.example.chat > "$WORK/dev/suspended"
kstate LOCKED
ticks 10
check "TC-004 a package suspended before is not remembered as suspended by hardening" \
    "com.example.browser com.example.music" "$(remembered)"
check "TC-004 a package suspended before gets no pm suspend call" "0" "$(exact 'pm suspend --user 0 com.example.chat')"
teardown

setup
fixture
printf '%s\n' com.example.app2.v3_beta com.example.x9 >> "$WORK/dev/apps"
kstate LOCKED
ticks 10
check "TC-042 an unusual package name gets exactly one pm suspend call" "1 1" \
    "$(exact 'pm suspend --user 0 com.example.app2.v3_beta') $(exact 'pm suspend --user 0 com.example.x9')"
check "TC-042 names are not merged: each one is suspended" \
    "com.example.app2.v3_beta com.example.browser com.example.chat com.example.music com.example.x9" "$(suspended)"
teardown

# ---- kiosk: restore ----

setup
fixture
echo com.example.chat > "$WORK/dev/suspended"
before=$(snapshot)
kstate LOCKED
ticks 10
given_hardened TC-005 "$BCM"
kstate NORMAL
ticks 10
check "TC-005 NORMAL: the device equals its state before hardening, chat still suspended" "$before" "$(snapshot)"
check "TC-005 NORMAL: the package suspended before is still suspended" "com.example.chat" "$(suspended)"
teardown

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-006
kstate NORMAL
ticks 10
check "TC-006 NORMAL: the recorded launcher is the home role holder again" "com.example.launcher" "$(home)"
teardown

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 10
given_hardened TC-009
rm -f "$WORK/apk"
ticks 10
check "TC-009 the locator removed mid-lock: hardening is removed" "$before" "$(snapshot)"
teardown

setup
fixture
rm -f "$WORK/apk"
kstate LOCKED
ticks 10
check "TC-010 locator not installed: no hardening call" "0" "$(mutations)"
check "TC-010 locator not installed: nothing is suspended" "" "$(suspended)"
teardown

setup
fixture
before=$(snapshot)
echo com.example.music > "$WORK/dev/fail-unsuspend"
kstate LOCKED
ticks 10
kstate NORMAL
ticks 1
check "TC-034 a failed unsuspend: the other restoration steps complete" \
    "com.example.launcher enabled com.example.music" "$(home) $(bar) $(suspended)"
check "TC-034 a failed unsuspend logs one line" "1" "$(logcount 'kiosk: restore step failed')"
ticks 1
check "TC-034 the failed unsuspend is retried on the next tick" "2" "$(exact 'pm unsuspend --user 0 com.example.music')"
check "TC-034 a restore retry runs no hardening step" "1" "$(exact "$HOME_LOCATOR")"
rm -f "$WORK/dev/fail-unsuspend"
ticks 1
check "TC-034 once the retry works the device is restored" "$before" "$(snapshot)"
check "TC-034 the failure is logged once and the removal once" "1 1" \
    "$(logcount 'kiosk: restore step failed') $(logcount 'kiosk hardening removed')"
teardown

# TC-034: a partial restore (the bar undo fails, the packages are unsuspended) followed by LOCKED suspends the
# candidates again at the next tick, without waiting for the maintenance cycle.
setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-034
touch "$WORK/dev/fail-bar"
kstate NORMAL
ticks 1
check "TC-034 given: a partial restore unsuspended the candidates and left the bar disabled" \
    "com.example.launcher disabled " "$(home) $(bar) $(suspended)"
kstate LOCKED
ticks 1
check "TC-034 LOCKED after a partial restore suspends the candidates again at the next tick" "$BCM" "$(suspended)"
teardown

# ---- kiosk: cadence and quiet cycles ----

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-007
m=$(mutations)
l=$(logtext)
ticks 10
check "TC-007 repeated LOCKED makes no mutating call" "$m" "$(mutations)"
check "TC-007 repeated LOCKED writes no log line" "$l" "$(logtext)"
teardown

setup
fixture
ticks 10
check "TC-007 repeated NORMAL, never hardened: no mutating call and no log line" "0 0" "$(mutations) $(loglines)"
teardown

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 10
check "TC-008 LOCKED is fully applied within 10 ticks" "com.jorge.locator disabled $BCM" "$(home) $(bar) $(suspended)"
check "TC-008 without the watchdog cycle" "0 0" "$(calls 'pm grant') $(calls 'am start-foreground-service')"
kstate NORMAL
ticks 10
check "TC-008 NORMAL is fully restored within 10 ticks" "$before" "$(snapshot)"
teardown

setup
fixture
kstate LOCKED
ticks 10
echo com.example.browser/com.example.browser.MainActivity > "$WORK/dev/fg"
ticks 2
check "TC-015 a non-allowed screen is replaced by the kiosk within 2 ticks" "$KIOSK" "$(fg)"
teardown

setup
fixture
echo com.example.dialer/com.example.dialer.DialtactsActivity > "$WORK/dev/fg"
ticks 10
check "TC-016 NORMAL, never hardened: the kiosk is never returned" "0" "$(calls 'am start')"
kstate LOCKED
ticks 10
given_hardened TC-016
kstate NORMAL
ticks 10
r=$(calls 'am start')
echo com.example.dialer/com.example.dialer.DialtactsActivity > "$WORK/dev/fg"
ticks 10
check "TC-016 NORMAL just after a restore: the kiosk is never returned" "$r" "$(calls 'am start')"
teardown

setup
fixture
before=$(snapshot)
touch "$WORK/dev/fail-home"
kstate LOCKED
ticks 1
kstate NORMAL
ticks 3
check "TC-033 a failing step is not retried once the state is NORMAL" "1" "$(exact "$HOME_LOCATOR")"
check "TC-033 the restoration completes" "$before" "$(snapshot)"
teardown

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-036
echo "$KIOSK" > "$WORK/dev/fg"
l=$(logtext)
ticks 10
check "TC-036 10 quiet ticks (state and foreground checks) leave the log byte-identical" "$l" "$(logtext)"
teardown

setup
fixture
sleep 600 &
dummy=$!
echo "$dummy" > "$KIOSK_RUN_DIR/loop.pid"
start_service
check "TC-040 a kiosk loop left from before is stopped" "no" "$(yes_no alive "$dummy")"
pid=$(cat "$KIOSK_RUN_DIR/loop.pid" 2>/dev/null)
check "TC-040 the pid file names the new loop" "yes" "$(if [ -n "$pid" ] && [ "$pid" != "$dummy" ]; then echo yes; else echo no; fi)"
check "TC-040 only one kiosk loop ticks" "1" "$(calls 'sleep 1$')"
kill "$dummy" 2>/dev/null
wait "$dummy" 2>/dev/null
teardown

# ---- kiosk: foreground ----

setup
fixture
kstate LOCKED
ticks 10
echo com.example.browser/com.example.browser.MainActivity > "$WORK/dev/fg"
ticks 1
check "TC-011 another app in front: the kiosk is started" "1" "$(exact "$RETURN")"
check "TC-011 another app in front: the kiosk is in front" "$KIOSK" "$(fg)"
teardown

setup
fixture
kstate LOCKED
ticks 10
echo com.example.dialer/com.example.dialer.DialtactsActivity > "$WORK/dev/fg"
ticks 2
check "TC-012 the normal dialer screen returns the kiosk" "1" "$(exact "$RETURN")"
teardown

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-013
for screen in "$KIOSK" \
    com.android.systemui/com.android.systemui.keyguard.KeyguardActivity \
    com.android.systemui/com.android.systemui.globalactions.GlobalActionsActivity \
    com.example.dialer/com.android.phone.EmergencyDialer \
    com.example.clock/com.example.clock.alarms.AlarmActivity \
    com.example.dialer/com.example.dialer.incall.InCallActivity \
    com.example.dialer/.InCallActivity; do
    r=$(calls 'am start')
    echo "$screen" > "$WORK/dev/fg"
    ticks 2
    check "TC-013 an allowed screen is left in front: $screen" "$r" "$(calls 'am start')"
done
teardown

setup
fixture
kstate LOCKED
ticks 10
for screen in com.example.clock/com.example.clock.alarms.AlarmActivity com.example.dialer/.InCallActivity; do
    r=$(exact "$RETURN")
    echo "$screen" > "$WORK/dev/fg"
    ticks 1
    echo com.example.chat/com.example.chat.MainActivity > "$WORK/dev/fg"
    ticks 1
    check "TC-014 after $screen ends on a non-allowed screen the kiosk is returned" "$((r + 1))" "$(exact "$RETURN")"
done
teardown

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-017
echo "$KIOSK" > "$WORK/dev/fg"
m=$(mutations)
l=$(logtext)
ticks 20
check "TC-017 foreground checks with the kiosk in front write no log" "$l" "$(logtext)"
check "TC-017 foreground checks with the kiosk in front make no mutating call" "$m" "$(mutations)"
teardown

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-018
for screen in com.example.dialer/com.android.phone.EmergencyDialer com.example.clock/com.example.clock.alarms.AlarmActivity \
    com.example.dialer/.InCallActivity com.example.emergency/com.example.emergency.SosActivity; do
    echo "$screen" > "$WORK/dev/fg"
    ticks 2
done
kiosk_maintain
check "TC-018 no mutating call touches the clock, phone or emergency apps" "0" \
    "$(grep -E '^(pm|cmd|am|settings|input|svc|wm) ' "$WORK/calls" | grep -vE '^(cmd role get-role-holders|cmd package|dumpsys)' |
        grep -cE 'com\.example\.(clock|dialer|emergency)' || true)"
check "TC-018 no call to settings, keys or windows" "0" "$(grep -cE '^(settings|input|svc|wm) ' "$WORK/calls" || true)"
teardown

# ---- kiosk: playback and new apps ----

setup
fixture
echo "com.example.music 3" > "$WORK/dev/playing"
kstate LOCKED
ticks 10
check "TC-019 a playing app is not suspended" "com.example.browser com.example.chat" "$(suspended)"
check "TC-019 a playing app is not remembered as suspended" "com.example.browser com.example.chat" "$(remembered)"
check "TC-019 playback is read from dumpsys media_session" "yes" "$(yes_no grep -q '^dumpsys media_session' "$WORK/calls")"
teardown

setup
fixture
echo "com.example.music 3" > "$WORK/dev/playing"
kstate LOCKED
ticks 10
kiosk_maintain
check "TC-020 an app still playing at the next cycle stays unsuspended" "com.example.browser com.example.chat" "$(suspended)"
teardown

for variant in paused stopped removed; do
    setup
    fixture
    before=$(snapshot)
    echo "com.example.music 3" > "$WORK/dev/playing"
    kstate LOCKED
    ticks 10
    case "$variant" in
        paused) echo "com.example.music 2" > "$WORK/dev/playing" ;;
        stopped) echo "com.example.music 1" > "$WORK/dev/playing" ;;
        removed) : > "$WORK/dev/playing" ;;
    esac
    kiosk_maintain
    check "TC-021 playback $variant: the app is suspended at the next cycle" "$BCM" "$(suspended)"
    check "TC-021 playback $variant: the app is remembered as suspended" "$BCM" "$(remembered)"
    kstate NORMAL
    ticks 10
    check "TC-021 playback $variant: NORMAL unsuspends it" "$before" "$(snapshot)"
    teardown
done

setup
fixture
echo "com.example.music 3" > "$WORK/dev/playing"
kstate LOCKED
ticks 10
echo com.example.music/com.example.music.PlayerActivity > "$WORK/dev/fg"
ticks 2
check "TC-022 the playing app's screen returns the kiosk" "1" "$(exact "$RETURN")"
teardown

setup
fixture
echo "com.example.music 3" > "$WORK/dev/playing"
kstate LOCKED
ticks 10
given_hardened TC-023 "com.example.browser com.example.chat"
kstate NORMAL
ticks 10
check "TC-023 a playing app not suspended by hardening gets no pm unsuspend" "0" \
    "$(exact 'pm unsuspend --user 0 com.example.music')"
teardown

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 10
echo com.example.newapp >> "$WORK/dev/apps"
kiosk_maintain
check "TC-024 a new icon app is suspended at the next cycle" "$BCM com.example.newapp" "$(suspended)"
check "TC-024 a new icon app is remembered as suspended" "$BCM com.example.newapp" "$(remembered)"
kstate NORMAL
ticks 10
check "TC-024 NORMAL unsuspends the new app" "$before" "$(snapshot)"
teardown

setup
fixture
kstate LOCKED
ticks 10
echo com.example.newservice >> "$WORK/dev/pkgs"
kiosk_maintain
check "TC-025 a new package without icon and an updated minimum-list app are not suspended" "0 0" \
    "$(exact 'pm suspend --user 0 com.example.newservice') $(exact 'pm suspend --user 0 com.example.dialer')"
check "TC-025 the suspended set is unchanged" "$BCM" "$(suspended)"
teardown

# ---- kiosk: boot ----

setup
fixture
kstate LOCKED
ticks 10
check "TC-026 the agent's directory records hardening as applied" "yes" "$(yes_no test -e "$ATALAYA_DIR/kiosk/applied")"
check "TC-026 the agent's directory records the real launcher" "com.example.launcher" \
    "$(cat "$ATALAYA_DIR/kiosk/launcher" 2>/dev/null)"
check "TC-026 the agent's directory records the suspended set" "$BCM" "$(remembered)"
kstate NORMAL
fresh_agent 't 10'
check "TC-026 a new agent process reads the record back and restores the launcher" "com.example.launcher" "$(home)"
check "TC-026 once restored the record says not applied" "no" "$(yes_no test -e "$ATALAYA_DIR/kiosk/applied")"
teardown

setup
fixture
kstate LOCKED
ticks 10
reboot_device ""
rm -f "$KIOSK_STATE_FILE"
start_service
check "TC-027 after a reboot hardening is re-applied without waiting for the locator" \
    "com.jorge.locator disabled $BCM" "$(home) $(bar) $(suspended)"
teardown

setup
fixture
echo com.example.chat > "$WORK/dev/suspended"
before=$(snapshot)
kstate LOCKED
ticks 10
given_hardened TC-028
reboot_device com.example.chat
rm -f "$KIOSK_STATE_FILE"
# shellcheck disable=SC2016  # the steps expand in the new agent process
fresh_agent 't 10; echo NORMAL > "$KIOSK_STATE_FILE"; t 10'
check "TC-028 a reboot then NORMAL restores the recorded launcher and set" "$before" "$(snapshot)"
teardown

setup
fixture
kstate LOCKED
ticks 10
reboot_device ""
rm -f "$KIOSK_STATE_FILE"
m=$(mutations)
# shellcheck disable=SC2016  # the steps expand in the new agent process
fresh_agent 't 10; m=$(grep -cE "^(pm (suspend|unsuspend)|cmd role (add|remove)-role-holder|cmd statusbar|am start -n) " "$WORK/calls"); echo "$m" > "$WORK/after-boot"; echo LOCKED > "$KIOSK_STATE_FILE"; t 10'
check "TC-029 a reboot then LOCKED: hardening stays applied" "com.jorge.locator disabled $BCM" "$(home) $(bar) $(suspended)"
check "TC-029 the boot re-applied hardening" "yes" "$(yes_no test "$(cat "$WORK/after-boot")" -gt "$m")"
check "TC-029 LOCKED after the boot adds no mutating call" "$(cat "$WORK/after-boot")" "$(mutations)"
teardown

setup
fixture
start_service
check "TC-030 boot without recorded hardening and NORMAL: no hardening call" "0" "$(mutations)"
kstate LOCKED
ticks 10
check "TC-030 a later LOCKED applies hardening" "com.jorge.locator disabled $BCM" "$(home) $(bar) $(suspended)"
teardown

# ---- kiosk: failures and log ----

setup
fixture
echo com.example.chat > "$WORK/dev/refuse-suspend"
kstate LOCKED
ticks 10
check "TC-031 a refused package is not suspended, the others are" "com.example.browser com.example.music" "$(suspended)"
check "TC-031 a refused package is not remembered" "com.example.browser com.example.music" "$(remembered)"
check "TC-031 a refusal logs exactly one line" "1" "$(logcount 'kiosk: some packages cannot be suspended')"
check "TC-031 the log does not name the refused package" "0" "$(logcount 'com.example.chat')"
kiosk_maintain
ticks 5
kiosk_maintain
check "TC-031 a refused package is not retried" "1" "$(exact 'pm suspend --user 0 com.example.chat')"
check "TC-031 further cycles add no refusal line" "1" "$(logcount 'kiosk: some packages cannot be suspended')"
kstate NORMAL
ticks 10
kstate LOCKED
ticks 10
check "TC-031 a new application logs the refusal again" "2" "$(logcount 'kiosk: some packages cannot be suspended')"
teardown

for step in bar home; do
    setup
    fixture
    touch "$WORK/dev/fail-$step"
    kstate LOCKED
    ticks 1
    if [ "$step" = bar ]; then
        check "TC-032 bar fails: home and suspension are applied" "com.jorge.locator $BCM" "$(home) $(suspended)"
    else
        check "TC-032 home fails: bar and suspension are applied" "disabled $BCM" "$(bar) $(suspended)"
    fi
    check "TC-032 $step fails: one log line" "1" "$(logcount "kiosk: step $step failed")"
    h=$(exact "$HOME_LOCATOR")
    b=$(calls 'cmd statusbar send-disable-flag')
    s=$(calls 'pm suspend')
    ticks 1
    if [ "$step" = bar ]; then
        check "TC-032 bar fails: the next tick retries only the bar" "$h $((b + 1)) $s" \
            "$(exact "$HOME_LOCATOR") $(calls 'cmd statusbar send-disable-flag') $(calls 'pm suspend')"
    else
        check "TC-032 home fails: the next tick retries only home" "$((h + 1)) $b $s" \
            "$(exact "$HOME_LOCATOR") $(calls 'cmd statusbar send-disable-flag') $(calls 'pm suspend')"
    fi
    n=$(loglines)
    rm -f "$WORK/dev/fail-$step"
    ticks 1
    check "TC-032 $step works again: hardening is complete" "com.jorge.locator disabled $BCM" "$(home) $(bar) $(suspended)"
    check "TC-032 $step works again: no further log line" "$n" "$(loglines)"
    teardown
done

setup
fixture
kstate LOCKED
ticks 10
kstate NORMAL
ticks 10
check "TC-035 the log has one line for the application and one for the removal" "2" "$(loglines)"
check "TC-035 the application line is timestamped" "1" \
    "$(logtext | grep -cE '^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2} kiosk hardening applied$' || true)"
check "TC-035 the removal line is timestamped" "1" \
    "$(logtext | grep -cE '^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2} kiosk hardening removed$' || true)"
check "TC-035 the log names no package, id or session" "0" "$(logtext | grep -ciE 'com\.|fake-id|ownerUid|launcher' || true)"
teardown

# ---- kiosk: scope and regression ----

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-037
kstate NORMAL
ticks 10
check "TC-037 hardening never stops or disables the locator" "0" \
    "$(grep -cE '^(am force-stop|am kill|pm disable|pm uninstall|pm clear)' "$WORK/calls" || true)"
teardown

setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-038
: > "$WORK/calls"
out=$(check_once "")
check "TC-038 with hardening applied, the first watchdog cycle still grants the eight permissions" "8" \
    "$(calls 'pm grant com.jorge.locator')"
check "TC-038 with hardening applied, a stopped locator is still started idle" \
    "am start-foreground-service -n com.jorge.locator/.LocationService -a com.jorge.locator.action.BOOT" \
    "$(grep '^am' "$WORK/calls")"
touch "$WORK/running"
: > "$WORK/calls"
check_once "$out" > /dev/null
check "TC-038 with hardening applied, a quiet cycle stays quiet" "0 0" "$(calls 'pm grant') $(calls am)"
teardown

setup
fixture
echo WATCH_INTERVAL=60 > "$ATALAYA_CONF"
load_config
kstate LOCKED
ticks 1
echo com.example.newapp >> "$WORK/dev/apps"
ticks 40
check "TC-039 kiosk maintenance does not run at the fast cadence" "0" "$(exact 'pm suspend --user 0 com.example.newapp')"
ticks 80
check "TC-039 kiosk maintenance runs every WATCH_INTERVAL" "1" "$(exact 'pm suspend --user 0 com.example.newapp')"
check "TC-039 the kiosk ticks never run the watchdog work" "0 0" "$(calls 'pm grant') $(calls 'am start-foreground-service')"
teardown

# ---- kiosk: contract ----

setup
fixture
printf 'LOCKED\n' > "$KIOSK_STATE_FILE"
ticks 10
check "TC-044 the file LOCKED\\n applies hardening" "com.jorge.locator disabled $BCM" "$(home) $(bar) $(suspended)"
teardown

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 10
given_hardened TC-045
printf 'NORMAL\n' > "$KIOSK_STATE_FILE"
ticks 10
check "TC-045 the file NORMAL\\n removes hardening" "$before" "$(snapshot)"
teardown

for variant in absent empty lowercase spaces twolines unknown digit; do
    setup
    fixture
    case "$variant" in
        absent) rm -f "$KIOSK_STATE_FILE" ;;
        empty) : > "$KIOSK_STATE_FILE" ;;
        lowercase) printf 'locked\n' > "$KIOSK_STATE_FILE" ;;
        spaces) printf 'LOCKED  \n' > "$KIOSK_STATE_FILE" ;;
        twolines) printf 'LOCKED\nNORMAL\n' > "$KIOSK_STATE_FILE" ;;
        unknown) printf 'UNKNOWN\n' > "$KIOSK_STATE_FILE" ;;
        digit) printf '1\n' > "$KIOSK_STATE_FILE" ;;
    esac
    ticks 130
    check "TC-046 an unreadable state ($variant) is never LOCKED: no call, nothing suspended, no log" "0  0" \
        "$(mutations) $(suspended) $(loglines)"
    teardown
done

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 1
rm -f "$KIOSK_STATE_FILE"
ticks 39
: > "$KIOSK_STATE_FILE"
ticks 40
printf 'garbage\n' > "$KIOSK_STATE_FILE"
ticks 39
check "TC-047 unreadable state within the start-up grace (119 ticks): hardening stays" \
    "0 com.jorge.locator disabled $BCM" \
    "$(grep -cE '^(pm unsuspend|cmd statusbar send-disable-flag none|cmd role remove-role-holder)' "$WORK/calls" || true) $(home) $(bar) $(suspended)"
ticks 1
check "TC-047 unreadable state at the 120th tick: hardening is removed" "$before" "$(snapshot)"
check "TC-047 the removal is logged once" "1" "$(logcount 'kiosk hardening removed')"
teardown

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 10
given_hardened TC-048
rm -f "$WORK/apk"
ticks 5
check "TC-048 locator uninstalled with the file still LOCKED: hardening removed within 5 ticks" "$before" "$(snapshot)"
teardown

setup
fixture
rm -f "$WORK/apk"
kstate LOCKED
ticks 10
check "TC-048 locator not installed and a stale LOCKED file: no hardening call" "0" "$(mutations)"
teardown

setup
fixture
kstate LOCKED
touch -t 202001010000 "$KIOSK_STATE_FILE"
sum=$(cksum < "$KIOSK_STATE_FILE")
meta=$(ls -ln "$KIOSK_STATE_FILE")
ticks 10
given_hardened TC-049
check "TC-049 the state file is unchanged after hardening" "$sum $meta" "$(cksum < "$KIOSK_STATE_FILE") $(ls -ln "$KIOSK_STATE_FILE")"
printf 'NORMAL\n' > "$KIOSK_STATE_FILE"
touch -t 202001010000 "$KIOSK_STATE_FILE"
sum=$(cksum < "$KIOSK_STATE_FILE")
meta=$(ls -ln "$KIOSK_STATE_FILE")
ticks 10
check "TC-049 the state file is unchanged and present after restoration" "$sum $meta" \
    "$(cksum < "$KIOSK_STATE_FILE" 2>/dev/null) $(ls -ln "$KIOSK_STATE_FILE" 2>/dev/null)"
check "TC-049 no faked command is given the state file" "0" "$(grep -c 'locator-state' "$WORK/calls" || true)"
teardown

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 10
kstate NORMAL
ticks 1
check "TC-050 flapping: NORMAL restores in one tick" "$before " "$(snapshot) $(remembered)"
kstate LOCKED
ticks 1
check "TC-050 flapping: LOCKED applies in one tick, record consistent" "com.jorge.locator disabled $BCM $BCM" \
    "$(home) $(bar) $(suspended) $(remembered)"
kstate NORMAL
ticks 1
check "TC-050 flapping: the final state equals the snapshot" "$before " "$(snapshot) $(remembered)"
teardown

setup
fixture
kstate LOCKED
ticks 10
echo com.example.browser/.Main > "$WORK/dev/fg"
ticks 2
check "TC-051 the kiosk is returned with the contract's exact component, once" "1 1" \
    "$(exact 'am start -n com.jorge.locator/com.jorge.locator.kiosk.ClockLockActivity') $(calls 'am start')"
teardown

setup
fixture
kstate LOCKED
ticks 10
for screen in "$KIOSK" "$ALIAS"; do
    echo "$screen" > "$WORK/dev/fg"
    r=$(calls 'am start')
    l=$(logtext)
    ticks 2
    check "TC-052 the kiosk component is left in front: $screen" "$r $l" "$(calls 'am start') $(logtext)"
done
echo com.jorge.locator/com.jorge.locator.MainActivity > "$WORK/dev/fg"
r=$(exact "$RETURN")
ticks 2
check "TC-052 another locator screen is not the kiosk: it is returned" "$((r + 1))" "$(exact "$RETURN")"
teardown

setup
fixture
kstate LOCKED
ticks 10
check "TC-053 the locator package is made home role holder exactly once" "1 com.jorge.locator" \
    "$(exact "$HOME_LOCATOR") $(home)"
kstate NORMAL
ticks 10
check "TC-053 NORMAL gives the home role back to the launcher" "com.example.launcher" "$(home)"
teardown

setup
fixture
echo LOCATOR_PACKAGE=com.example.otherloc > "$ATALAYA_CONF"
load_config
sed 's/^com\.jorge\.locator$/com.example.otherloc/' "$WORK/dev/apps" > "$WORK/dev/apps.tmp"
mv "$WORK/dev/apps.tmp" "$WORK/dev/apps"
kstate LOCKED
ticks 10
check "TC-054 the home role holder follows LOCATOR_PACKAGE" "com.example.otherloc" "$(home)"
echo com.example.browser/.Main > "$WORK/dev/fg"
ticks 2
check "TC-054 the return follows LOCATOR_PACKAGE with the fixed class" "1" \
    "$(exact 'am start -n com.example.otherloc/com.jorge.locator.kiosk.ClockLockActivity')"
echo com.example.otherloc/com.jorge.locator.kiosk.KioskHome > "$WORK/dev/fg"
r=$(calls 'am start')
ticks 2
check "TC-054 the alias of LOCATOR_PACKAGE is allowed in front" "$r" "$(calls 'am start')"
teardown

setup
fixture
touch "$WORK/dev/fail-home"
kstate LOCKED
ticks 1
check "TC-055 a locator without the home alias: bar and suspension still applied" "disabled $BCM" "$(bar) $(suspended)"
check "TC-055 the home failure is logged once" "1" "$(logcount 'kiosk: step home failed')"
check "TC-055 the failure line names no package" "0" "$(logtext | grep 'step home failed' | grep -c 'com\.' || true)"
n=$(loglines)
ticks 3
check "TC-055 each tick while LOCKED retries home once" "4" "$(exact "$HOME_LOCATOR")"
check "TC-055 the retries add no log line" "$n" "$(loglines)"
rm -f "$WORK/dev/fail-home"
ticks 1
check "TC-055 home completes at the next tick once it works" "com.jorge.locator" "$(home)"
check "TC-055 the success adds no log line" "$n" "$(loglines)"
teardown

setup
fixture
kstate NORMAL
fresh_agent 't 10'
check "TC-056 boot with nothing recorded and a stale NORMAL: no hardening call" "0" "$(mutations)"
kstate LOCKED
ticks 10
check "TC-056 once the file reads LOCKED, hardening is applied within 10 ticks" \
    "com.jorge.locator disabled $BCM" "$(home) $(bar) $(suspended)"
teardown

setup
fixture
before=$(snapshot)
kstate LOCKED
ticks 10
reboot_device ""
h=$(exact "$HOME_LOCATOR")
# shellcheck disable=SC2016  # the steps expand in the new agent process
fresh_agent 't 10; cp "$WORK/calls" "$WORK/calls-locked"; echo NORMAL > "$KIOSK_STATE_FILE"; t 10'
check "TC-056 boot with hardening recorded and a stale LOCKED: re-applied once" "1" \
    "$(($(grep -cxF -- "$HOME_LOCATOR" "$WORK/calls-locked" || true) - h))"
check "TC-056 a later NORMAL restores the device" "$before" "$(snapshot)"
teardown

# ---- kiosk: documentation ----

readme="$here/../README.md"
for phrase in "## Kiosk hardening" "10 s" "2 s" "minimum list" "allowed screens" "dumpsys media_session" \
    "kiosk-state" "/data/adb/atalaya/kiosk/" "restor" "send-disable-flag none" \
    "Recents" "notification shade" "suspended app" "normal dialer" "emergency call" "alarm" "incoming call" \
    "pause" "NORMAL" "reboot"; do
    check "TC-041 agent/README.md covers: $phrase" "yes" "$(yes_no grep -qiF -- "$phrase" "$readme")"
done
check "TC-043 the manual checklist (not automated) runs on the reference device, Android 14" "yes" \
    "$(yes_no grep -qF 'Android 14' "$readme")"

# TC-020: the module as it is passes both checks.
check "TC-020 the module never talks to the network" "" "$(network_hits "$module")"
check "TC-020 the module never captures (camera, microphone, screen, messages)" "" "$(capture_hits "$module")"

# TC-009, TC-010 (the suite runs under sh and busybox sh): a command word and a URL in one line.
copy_module
plant service.sh 'curl https://x'
check "TC-009 TC-010 curl https://x in a script fails the network check" "fails" "$(verdict "$(network_hits "$copy")")"
drop_copy

# TC-011: one case per command word and per URL scheme, and the .prop file is scanned too.
for line in 'wget x' 'nc host 1' 'ncat host 1' 'socat x y' 'telnet host' 'http://example.invalid' \
    'https://example.invalid'; do
    copy_module
    plant service.sh "$line"
    check "TC-011 '$line' in a script fails the network check" "fails" "$(verdict "$(network_hits "$copy")")"
    drop_copy
done
copy_module
plant module.prop 'updateJson=https://example.invalid'
check "TC-011 a URL in the .prop file fails the network check" "fails" "$(verdict "$(network_hits "$copy")")"
drop_copy

# TC-012: words that only contain a command name are not network commands.
copy_module
plant service.sh '# incense function snc'
check "TC-012 incense, function and snc do not fail the network check" "passes" \
    "$(verdict "$(network_hits "$copy")")"
drop_copy

# TC-013, TC-014 (the suite runs under sh and busybox sh).
copy_module
plant service.sh 'screencap'
check "TC-013 TC-014 screencap in a script fails the capture check" "fails" "$(verdict "$(capture_hits "$copy")")"
drop_copy

# TC-015: one case per term, case-insensitive.
for line in 'screenrecord' 'camera' 'audio' 'record' 'sms' 'mmssms' 'content query' 'SCREENCAP' 'Camera'; do
    copy_module
    plant service.sh "$line"
    check "TC-015 '$line' in a script fails the capture check" "fails" "$(verdict "$(capture_hits "$copy")")"
    drop_copy
done

# TC-016: nested scripts are scanned; files that are neither scripts nor .prop are not.
copy_module
plant lib/nested.sh 'screencap'
check "TC-016 screencap in a nested lib script fails the capture check" "fails" \
    "$(verdict "$(capture_hits "$copy")")"
drop_copy
copy_module
plant notes.txt 'screencap'
check "TC-016 screencap in a non-script file passes the capture check" "passes" \
    "$(verdict "$(capture_hits "$copy")")"
drop_copy

# TC-017: a search that cannot read a file never counts as clean. As root a mode-000 file stays readable, so
# a grep that prints nothing and exits 2 stands for the error; the test count is the same either way.
copy_module
chmod 000 "$copy/service.sh"
# shellcheck disable=SC2329 # the grep stub is called by network_hits and capture_hits
if [ "$(id -u)" -eq 0 ]; then
    net=$(grep() { return 2; }; network_hits "$copy")
    cap=$(grep() { return 2; }; capture_hits "$copy")
else
    net=$(network_hits "$copy")
    cap=$(capture_hits "$copy")
fi
check "TC-017 an unreadable script fails both checks" "fails fails" "$(verdict "$net") $(verdict "$cap")"
drop_copy

# TC-017: an empty module (nothing found to scan) is not clean.
SCOPE=$(mktemp -d)
check "TC-017 a module with no files to scan fails both checks" "fails fails" \
    "$(verdict "$(network_hits "$SCOPE")") $(verdict "$(capture_hits "$SCOPE")")"
rm -rf "$SCOPE"

# TC-018: a grep that rejects its options (exit 2, empty output, as busybox grep with --include) fails both.
# shellcheck disable=SC2329 # the grep stub is called by network_hits and capture_hits
check "TC-018 a grep that errors fails both checks" "fails fails" \
    "$(grep() { return 2; }; verdict "$(network_hits "$module")") $(grep() { return 2; }; verdict "$(capture_hits "$module")")"

# TC-019: a grep that finds nothing (exit 1, empty output) passes both.
# shellcheck disable=SC2329 # the grep stub is called by network_hits and capture_hits
check "TC-019 a grep that finds nothing passes both checks" "passes passes" \
    "$(grep() { return 1; }; verdict "$(network_hits "$module")") $(grep() { return 1; }; verdict "$(capture_hits "$module")")"

# TC-021: an offender fails the check; once removed, the same copy passes again.
copy_module
cp "$copy/service.sh" "$SCOPE/service.sh.orig"
plant service.sh 'curl https://x'
first=$(verdict "$(network_hits "$copy")")
cp "$SCOPE/service.sh.orig" "$copy/service.sh"
check "TC-021 a planted offender fails, and passes once removed" "fails passes" \
    "$first $(verdict "$(network_hits "$copy")")"
drop_copy

# ---- anti-theft alerts (#151, #244) ----

# TC-071f: agent/README.md lists the eight permissions, says "eight", and keeps the declared-only rule.
for p in $ALL; do
    check "TC-071f agent/README.md names $p" "yes" "$(yes_no grep -qF "$p" "$readme")"
done
check "TC-071f agent/README.md says eight permissions" "yes" "$(yes_no grep -qi 'eight' "$readme")"
check "TC-071f agent/README.md keeps the rule that only declared permissions count" "yes" \
    "$(yes_no grep -qF 'Only declared permissions count' "$readme")"

# TC-071g: with the new permissions the module still never captures nor talks to the network, and only grants: no
# SMS sending, no call placing, no telephony service.
check "TC-071g the module with the eight permissions never talks to the network" "" "$(network_hits "$module")"
check "TC-071g the module with the eight permissions never captures" "" "$(capture_hits "$module")"
check "TC-071g the module never sends an SMS or places a call" "" \
    "$(cat "$module"/*.sh "$module"/lib/*.sh | grep -iE 'service call|content://|telecom|android\.intent\.action\.CALL|am start.*CALL|(^|[^_.[:alnum:]])sms([^_[:alnum:]]|$)' || true)"
copy_module
plant service.sh 'service call isms 5'
check "TC-071g 'service call isms' in a script still fails the capture check" "fails" \
    "$(verdict "$(capture_hits "$copy")")"
drop_copy
copy_module
plant service.sh 'echo android.permission.SEND_SMS'
check "TC-071g the permission name android.permission.SEND_SMS alone passes the capture check" "passes" \
    "$(verdict "$(capture_hits "$copy")")"
drop_copy

# TC-075 (contract): the agent is not a party of the device-API contract of the anti-theft alerts.
for term in 'anti-theft-alerts' 'RELOAD_ANTI_THEFT' 'pending' 'activation_id' 'not_sent_offline'; do
    check "TC-075 the module never mentions $term" "" \
        "$(cat "$module"/*.sh "$module"/lib/*.sh | grep -F -- "$term" || true)"
done

# ---- anti-theft alarm (#261, part of #199): the agent is not a party of the alarm contract ----

# TC-101 (contract): no network command or URL, none of the contract's routes; a planted report post fails it.
check "TC-101 the module with the alarm contract never talks to the network" "" "$(network_hits "$module")"
for term in '/commands/' '/anti-theft-alarm/' '/ack' '/reports'; do
    check "TC-101 the module never mentions the contract route $term" "" \
        "$(cat "$module"/*.sh "$module"/lib/*.sh | grep -F -- "$term" || true)"
done
copy_module
plant service.sh 'curl http://x/anti-theft-alarm/dev-a/reports'
check "TC-101 a planted alarm report post fails the network check" "fails" "$(verdict "$(network_hits "$copy")")"
drop_copy

# TC-102 (contract): no capture, no sound or siren playback; planted audio and record still fail.
check "TC-102 the module with the alarm contract never captures" "" "$(capture_hits "$module")"
check "TC-102 the module never plays a sound or a siren" "" \
    "$(cat "$module"/*.sh "$module"/lib/*.sh | grep -iE 'siren|ringtone|SOUND_ALARM|STOP_ALARM|cmd media|media play|keyevent|volume' || true)"
for line in 'audio' 'record'; do
    copy_module
    plant service.sh "$line"
    check "TC-102 '$line' in a script still fails the capture check" "fails" "$(verdict "$(capture_hits "$copy")")"
    drop_copy
done

# TC-103 (contract): full watchdog cycles (locator present, removed and reinstalled, kiosk applied and restored) never
# issue an alarm, sound, volume or key call.
alarm_calls() {
    grep -iE 'SOUND_ALARM|STOP_ALARM|ringtone|audio|cmd media|settings put system volume|input keyevent' \
        "$WORK/calls" || true
}
setup
fixture
install_fake_locator
out=$(check_once "")
touch "$WORK/running"
out=$(check_once "$out")
rm -f "$WORK/apk" "$WORK/app/base.apk"
out=$(check_once "$out")
kstate LOCKED
ticks 10
kiosk_maintain
check_once "$out" > /dev/null
kstate NORMAL
ticks 10
check "TC-103 watchdog and kiosk cycles make no alarm, sound, volume or key call" "" "$(alarm_calls)"
check "TC-103 the cycles touch no settings or input" "0" "$(grep -cE '^(settings|input) ' "$WORK/calls" || true)"
teardown

# TC-104 (contract): only the declared ones among the eight are granted; no permission is added for the alarm.
setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
fake_permissions "$FIVE SEND_SMS" ""
check_once "" > /dev/null
check "TC-104 a locator declaring six of the eight gets exactly those six grants" \
    "$(for p in $FIVE SEND_SMS; do echo "pm grant com.jorge.locator android.permission.$p"; done | sort)" \
    "$(grep '^pm grant' "$WORK/calls" | sort)"
teardown
setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
: > "$WORK/granted"
check_once "" > /dev/null
check "TC-104 unreadable permission state: exactly the eight are granted, nothing for the alarm" \
    "$(for p in $ALL; do echo "pm grant com.jorge.locator android.permission.$p"; done | sort)" \
    "$(grep '^pm grant' "$WORK/calls" | sort)"
teardown

# TC-105: with the kiosk applied, the alarm screen, the emergency dialer and an incoming call stay in front.
setup
fixture
kstate LOCKED
ticks 10
given_hardened TC-105
for screen in com.example.clock/com.example.clock.alarms.AlarmActivity \
    com.example.dialer/com.android.phone.EmergencyDialer com.example.dialer/.InCallActivity; do
    r=$(calls 'am start')
    echo "$screen" > "$WORK/dev/fg"
    ticks 2
    check "TC-105 the alarm-related screen is left in front: $screen" "$r $screen" "$(calls 'am start') $(fg)"
done
teardown

# TC-106 (contract): the README keeps its boundaries and does not mention the alarm commands.
check "TC-106 agent/README.md says the module never talks to the network" "yes" \
    "$(yes_no grep -qiE 'never (talks to|reaches) the network|no network' "$readme")"
check "TC-106 agent/README.md says the agent never touches an alarm, the volume or power keys" "yes" \
    "$(yes_no grep -qF 'never touches the emergency call, SOS, an alarm, the volume or power keys' "$readme")"
check "TC-106 agent/README.md says eight permissions" "yes" "$(yes_no grep -qF 'eight in all' "$readme")"
check "TC-106 agent/README.md does not mention SOUND_ALARM or STOP_ALARM" "" \
    "$(grep -E 'SOUND_ALARM|STOP_ALARM' "$readme" || true)"

# TC-107: no real-looking fingerprint, hostname, token or coordinates in the agent's files.
check "TC-107 the agent's files hold no fingerprint, token or coordinates" "" \
    "$(cat "$module"/*.sh "$module"/lib/*.sh "$readme" |
        grep -iE '([0-9a-f]{2}:){15,}[0-9a-f]{2}|[0-9a-f]{40,}|bearer [a-z0-9]|-?[0-9]{1,3}\.[0-9]{5,}, *-?[0-9]{1,3}\.[0-9]{5,}' || true)"
check "TC-107 the agent's files name no real hostname" "" \
    "$(cat "$module"/*.sh "$module"/lib/*.sh | grep -iE '[a-z0-9-]+\.(com|net|org|io|dev)(/|$|[^a-z.])' |
        grep -viE 'com\.(jorge|example|android)' || true)"

# ---- documentation (#215) ----

check "TC-023 the README says the suite runs under busybox sh, also with standalone applets" "yes" \
    "$(grep -q 'busybox sh agent/tests/run.sh' "$here/../README.md" && grep -qi 'standalone' "$here/../README.md" \
        && echo yes || echo no)"

# TC-001, TC-002: this suite under `sh` and under `busybox sh` ends with "<N> tests, 0 failures" and exit 0; the
# count does not depend on the shell. TC-022 (no change under agent/module/ or agent/build.sh) and TC-024
# (`shellcheck -x -s sh agent/tests/run.sh` is clean) are gate commands of the pipeline.
echo "$tests tests, $failures failures"
[ "$failures" -eq 0 ]
