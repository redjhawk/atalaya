# shellcheck shell=sh
# Helpers of agent/tests/run.sh, sourced by it. See docs/specifications/agent-test-suite/technical.md.

# use_fakes_as_functions <dir>: make every fake in <dir> win over busybox applets and PATH in the current shell
# (TS-AGENTTEST-001). A function comes before applets and PATH in dash and busybox sh; the body expands <dir> at
# definition time, and the names are the fixed file names of the fakes.
use_fakes_as_functions() {
    for fake in "$1"/*; do
        [ -f "$fake" ] || continue
        cmd=${fake##*/}
        eval "$cmd() { \"$fake\" \"\$@\"; }"
    done
}

# scan <grep flags> <ERE> <find tests...>: print the matching module files, or why the search failed. Empty
# output means clean; a find error, no file to scan or a grep error is never clean (TS-AGENTTEST-002).
scan() {
    flags=$1 pattern=$2 dir=$3
    shift 3
    list=$(mktemp)
    if ! find "$dir" -type f \( "$@" \) > "$list" 2>/dev/null; then
        echo "find failed on $dir"
    elif [ ! -s "$list" ]; then
        echo "no files to scan in $dir"
    else
        while IFS= read -r file; do
            grep "$flags" -- "$pattern" "$file" > /dev/null 2>&1
            case $? in
                0) echo "$file" ;;
                1) ;;
                *) echo "grep failed on $file" ;;
            esac
        done < "$list"
    fi
    rm -f "$list"
}

# network_hits <module dir>: print the module files (*.sh, *.prop) that talk to the network, or why the search
# failed. Empty output means clean (TS-AGENTTEST-002).
network_hits() {
    scan -qE '(^|[^[:alnum:]_])(curl|wget|nc|ncat|socat|telnet)([^[:alnum:]_]|$)|https?://' "$1" \
        -name '*.sh' -o -name '*.prop'
}

# capture_hits <module dir>: print the module scripts (*.sh) that capture, or why the search failed. Empty output
# means clean (TS-AGENTTEST-002).
capture_hits() {
    scan -qiE 'screencap|screenrecord|camera|audio|record|sms|mmssms|content query' "$1" -name '*.sh'
}
