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
    : > "$WORK/calls"
    for cmd in pm am pidof getprop dumpsys; do
        cat > "$WORK/bin/$cmd" <<FAKE
#!/bin/sh
echo "$cmd \$*" >> "\$WORK/calls"
case "$cmd \$1" in
    "pm path") [ -f "\$WORK/apk" ] && echo "package:\$(cat "\$WORK/apk")" ;;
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
    # By default the four permissions are granted, as dumpsys prints them.
    for p in ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION ACCESS_BACKGROUND_LOCATION POST_NOTIFICATIONS; do
        echo "      android.permission.$p: granted=true, flags=[ USER_SENSITIVE_WHEN_GRANTED ]"
    done > "$WORK/granted"
    # shellcheck source=agent/module/lib/agent.sh
    . "$module/lib/agent.sh"
}

teardown() { rm -rf "$WORK"; }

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
check "first cycle grants the four permissions" "4" "$(calls 'pm grant com.jorge.locator')"
check "the background permission is one of them" "1" \
    "$(calls 'pm grant com.jorge.locator android.permission.ACCESS_BACKGROUND_LOCATION')"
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
check "an updated locator gets its permissions again" "4" "$(calls 'pm grant')"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
sed -i 's/ACCESS_BACKGROUND_LOCATION: granted=true/ACCESS_BACKGROUND_LOCATION: granted=false/' "$WORK/granted"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "a revoked permission is granted again on the next cycle" "4" "$(calls 'pm grant')"
teardown

setup
echo /data/app/locator-1/base.apk > "$WORK/apk"
touch "$WORK/running"
: > "$WORK/granted"
check_once "package:/data/app/locator-1/base.apk" > /dev/null
check "unreadable permission state counts as missing" "4" "$(calls 'pm grant')"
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
