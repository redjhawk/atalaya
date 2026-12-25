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
    : > "$WORK/calls"
    for cmd in pm am pidof getprop dumpsys; do
        cat > "$WORK/bin/$cmd" <<FAKE
#!/bin/sh
echo "$cmd \$*" >> "\$WORK/calls"
case "$cmd \$1" in
    "pm path") [ -f "\$WORK/apk" ] && echo "package:\$(cat "\$WORK/apk")" ;;
    "pm install" | "pm install-multiple")
        [ -f "\$WORK/pm-install-fails" ] && exit 1
        reinstalled=\$(ls "\$ATALAYA_DIR"/apk/*.apk 2>/dev/null | head -n 1)
        [ -n "\$reinstalled" ] && printf '%s\n' "\$reinstalled" > "\$WORK/apk" ;;
    "pidof "*) [ -f "\$WORK/running" ] && echo 1234 ;;
    "getprop "*) echo 1 ;;
    "dumpsys "*) [ -f "\$WORK/granted" ] && cat "\$WORK/granted" ;;
    "am "*) [ ! -f "\$WORK/am-fails" ] ;;
esac
exit 0
FAKE
        chmod +x "$WORK/bin/$cmd"
    done
    # `am` must be able to fail.
    cat > "$WORK/bin/am" <<'FAKE'
#!/bin/sh
echo "am $*" >> "$WORK/calls"
[ ! -f "$WORK/am-fails" ]
FAKE
    chmod +x "$WORK/bin/am"
    # `cmd role`: the call-screening role holder lives in $WORK/role_holder; the read or the assignment can fail.
    cat > "$WORK/bin/cmd" <<'FAKE'
#!/bin/sh
echo "cmd $*" >> "$WORK/calls"
case "$1 $2" in
    "role get-role-holders")
        [ -f "$WORK/role_read_fails" ] && exit 1
        [ -f "$WORK/role_holder" ] && cat "$WORK/role_holder" ;;
    "role add-role-holder")
        [ -f "$WORK/role_add_fails" ] && exit 1
        for last in "$@"; do :; done
        printf '%s\n' "$last" > "$WORK/role_holder" ;;
esac
exit 0
FAKE
    chmod +x "$WORK/bin/cmd"
    export ROLE_FAILED_FILE="$WORK/adb/role-failed"
    # By default the locator already holds the call-screening role, so a quiet cycle stays quiet.
    echo com.jorge.locator > "$WORK/role_holder"
    PATH="$WORK/bin:$PATH"
    # busybox sh runs its applets before PATH: the fakes must win in every shell (#215).
    use_fakes_as_functions "$WORK/bin"
    # By default the locator declares the five permissions and all are granted.
    fake_permissions "$ALL" "$ALL"
    # shellcheck source=agent/module/lib/agent.sh
    . "$module/lib/agent.sh"
}

teardown() { rm -rf "$WORK"; }

ALL="ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION ACCESS_BACKGROUND_LOCATION POST_NOTIFICATIONS ACTIVITY_RECOGNITION"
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
check "first cycle grants the five permissions" "5" "$(calls 'pm grant com.jorge.locator')"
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
check "an updated locator gets its permissions again" "5" "$(calls 'pm grant')"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
fake_permissions "$ALL" "ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION POST_NOTIFICATIONS ACTIVITY_RECOGNITION"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "a revoked permission is granted again on the next cycle" "5" "$(calls 'pm grant')"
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
check "unreadable permission state counts as missing: every permission is granted" "5" "$(calls 'pm grant')"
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
check "TC-004 an updated locator gets its permissions" "5" "$(calls 'pm grant')"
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
check "TC-007 a failed assignment does not stop the permissions" "5" "$(calls 'pm grant')"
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
check "TC-014 a revoked permission with the role held is granted again" "5" "$(calls 'pm grant')"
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

check "TC-013 the module uses no role other than call screening" "" \
    "$(cat "$module"/*.sh "$module"/lib/*.sh | grep 'cmd role' | grep -v 'CALL_SCREENING_ROLE' || true)"
check "TC-013 the call-screening role is the only role constant" "" \
    "$(cat "$module"/*.sh "$module"/lib/*.sh | grep -oE 'android\.app\.role\.[A-Z_]+' | grep -vx 'android.app.role.CALL_SCREENING' || true)"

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

# ---- documentation (#215) ----

check "TC-023 the README says the suite runs under busybox sh, also with standalone applets" "yes" \
    "$(grep -q 'busybox sh agent/tests/run.sh' "$here/../README.md" && grep -qi 'standalone' "$here/../README.md" \
        && echo yes || echo no)"

# TC-001, TC-002: this suite under `sh` and under `busybox sh` ends with "<N> tests, 0 failures" and exit 0; the
# count does not depend on the shell. TC-022 (no change under agent/module/ or agent/build.sh) and TC-024
# (`shellcheck -x -s sh agent/tests/run.sh` is clean) are gate commands of the pipeline.
echo "$tests tests, $failures failures"
[ "$failures" -eq 0 ]
