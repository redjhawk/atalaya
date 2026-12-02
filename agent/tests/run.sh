#!/bin/sh
# Tests of the agent's scripts through their behaviour: the commands they run (pm, am) against fakes that record
# each call, and the files they write. Runs with any POSIX sh: `sh agent/tests/run.sh`, `busybox sh agent/tests/run.sh`.
set -u
here=$(cd "$(dirname "$0")" && pwd)
module="$here/../module"
failures=0
tests=0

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
    PATH="$WORK/bin:$PATH"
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
check "same APK and running: no pm grant and no start" "0 0" "$(calls 'pm grant') $(calls am)"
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
check "an undeclared permission does not count as missing" "0 0" "$(calls 'pm grant') $(grep -c . "$ATALAYA_LOG" 2>/dev/null || echo 0)"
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

# ---- log ----

setup
LOG_LIMIT=100
i=0
while [ $i -lt 20 ]; do log "line $i"; i=$((i + 1)); done
check "the log is rotated once past its limit" "yes" \
    "$([ -f "$ATALAYA_LOG.1" ] && [ "$(wc -c < "$ATALAYA_LOG")" -le 130 ] && echo yes || echo no)"
teardown

# ---- scope (SCOPE.md, ADR 0003) ----

check "the module never talks to the network" "" \
    "$(grep -rlE '\b(curl|wget|nc|ncat|socat|telnet)\b|https?://' "$module" --include='*.sh' --include='*.prop')"
check "the module never captures (camera, microphone, screen, messages)" "" \
    "$(grep -rliE 'screencap|screenrecord|camera|audio|record|sms|mmssms|content query' "$module" --include='*.sh')"

echo "$tests tests, $failures failures"
[ "$failures" -eq 0 ]
