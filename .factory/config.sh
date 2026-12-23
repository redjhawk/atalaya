# Agent factory configuration for Atalaya. Sourced (bash) by .factory/core/bin/*.
# This file is the project's: the installer creates it once and updates never touch it. Every setting is
# documented in .factory/config.example.sh.

# ---- repository ----
FACTORY_BASE_BRANCH=main

# ---- documentation layout ----
FACTORY_DOCS=docs                   # specifications/, use-cases/, changes/, adr/, GLOSSARY.md

# ---- the project, as the agents see it: three components ----
# A change is bound to the components its technical specification names (docs/MONOREPOS.md of the factory): only
# that component's stack, permissions, suite and live system apply. A change to more than one needs a contract and
# is split into one sub-issue per component. agent/ (the privileged Magisk module) is a component the factory
# builds, but never merges: agent/ is a one-way path below, so a human reviews it and checks it on the device, as
# AGENTS.md requires for privileged Magisk changes.
FACTORY_COMPONENTS=("server=server/" "locator=apps/locator/" "agent=agent/")

component_server() {
  FACTORY_STACK="Rust server in server/ (Axum on Tokio, SQLx with SQLite, serde), built as a static x86_64-unknown-linux-musl binary. Integration tests in server/tests/ run the routers in process against a temporary SQLite database; browser tests drive the panel pages in headless Chrome."
  FACTORY_TEST_HINT="cargo fmt --check --manifest-path server/Cargo.toml; cargo clippy --manifest-path server/Cargo.toml --all-targets --locked --offline -- -D warnings; cargo test --manifest-path server/Cargo.toml --locked --offline. Always pass --manifest-path server/Cargo.toml instead of changing directory."
  FACTORY_REQUIRED_TOOLS=(cargo curl)
  # Dependency manifests (Cargo.toml, Cargo.lock) are sensitive and stay with a human.
  FACTORY_CODE_PATHS=("server/src/**" "server/tests/**" "server/migrations/**" "server/static/**" "server/README.md")
  FACTORY_CODE_COMMANDS=("Bash(cargo test:*)" "Bash(cargo check:*)" "Bash(cargo build:*)" "Bash(cargo clippy:*)" "Bash(cargo fmt:*)" "Bash(cargo run:*)")
  # Server tests live in server/tests/, never inside server/src/. Locked after the TDD red gate.
  FACTORY_TEST_FILE_PATTERN='^server/tests/.*\.rs$'
  FACTORY_LOCKED_EXTRA=("server/rust-toolchain.toml")

  # Fetch the crates once, with network, so that tests and builds run offline afterwards.
  project_setup() { cargo fetch --locked --manifest-path server/Cargo.toml; }
  # The suite: it must fail at the TDD red gate and pass at the green gate. Runs without credentials.
  project_tests() {
    cargo fmt --check --manifest-path server/Cargo.toml &&
      cargo clippy --manifest-path server/Cargo.toml --all-targets --locked --offline -- -D warnings &&
      cargo test --manifest-path server/Cargo.toml --locked --offline
  }
  # New tests must be formatted before they are locked. $1: the test files.
  project_red_checks() { cargo fmt --check --manifest-path server/Cargo.toml; }

  # Verify stage: an agent drives the feature path on the running server. The database sits in an ignored folder,
  # and the test device named in the verify prompt is enrolled before the server starts: the verify agent may only
  # run curl.
  project_start() {
    local cargo=(cargo run --locked --offline --manifest-path server/Cargo.toml)
    rm -rf .atalaya-verify && mkdir -p .atalaya-verify
    export ATALAYA_DATABASE_PATH=.atalaya-verify/atalaya.db
    "${cargo[@]}" -- device add verify-phone "Verify phone" "$(printf '0123456789abcdef%.0s' 1 2 3 4)" >&2
    "${cargo[@]}"
  }
  project_ready() { curl -fs http://127.0.0.1:8080/healthz >/dev/null; }
  FACTORY_VERIFY_URL=http://127.0.0.1:8080
  FACTORY_VERIFY_COMMANDS=("Bash(curl:*)")
}

component_locator() {
  FACTORY_STACK="Kotlin Android app in apps/locator/ (package com.jorge.locator, one app module, Gradle with the version catalog apps/locator/gradle/libs.versions.toml, minSdk 31, reference device on Android 14). JVM unit tests in apps/locator/app/src/test/ exercise external behaviour through fakes (location source, activity recognition, battery, clock, a local HTTP/WebSocket server with OkHttp MockWebServer); there is no device or emulator."
  FACTORY_TEST_HINT="apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest. Always pass -p apps/locator and --offline instead of changing directory."
  FACTORY_REQUIRED_TOOLS=(java)
  # The build and dependency files (build.gradle.kts, gradle/, gradlew) are sensitive and stay with a human.
  FACTORY_CODE_PATHS=("apps/locator/app/src/**" "apps/locator/README.md")
  FACTORY_CODE_COMMANDS=("Bash(apps/locator/gradlew:*)")
  FACTORY_TEST_FILE_PATTERN='^apps/locator/app/src/test/.*\.kt$'

  # Fetch the Gradle dependencies, the Android build tools and lint once, with network. Running the tests also
  # fetches the test runtime, but a red test (an issue branch mid-TDD, or a flaky one) is not a setup failure:
  # setup only proves that everything then builds offline.
  project_setup() {
    apps/locator/gradlew -p apps/locator --no-daemon -q assembleDebug lintDebug testDebugUnitTest ||
      echo "locator setup: tests failed; checking only that it builds offline" >&2
    apps/locator/gradlew -p apps/locator --no-daemon --offline -q assembleDebug lintDebug compileDebugUnitTestKotlin
  }
  project_tests() { apps/locator/gradlew -p apps/locator --offline -q assembleDebug lintDebug testDebugUnitTest; }
  # No project_start: the app runs on a phone the verify stage cannot drive; its tests are the evidence, and the
  # owner checks it on the reference device (docs/OPERATIONS.md).
}

component_agent() {
  FACTORY_STACK="Magisk module in agent/ (atalaya-agent), POSIX sh run as root on the reference device (Samsung XCover, Android 14) by Magisk: service.sh starts a watchdog in module/lib/agent.sh. It must run under dash and busybox sh (no bashisms) and pass shellcheck -s sh. agent/tests/run.sh tests the scripts through their behaviour: fake Android commands (pm, am, dumpsys, pidof, getprop...) in PATH that record every call in \$WORK/calls, state in files, and assertions on the calls and on the files written; there is no device or emulator. A new Android command the module runs needs its fake in agent/tests/run.sh. The module never talks to the network and never captures (a test greps the module for capture commands); see agent/README.md and SCOPE.md."
  FACTORY_TEST_HINT="shellcheck -x -s sh agent/build.sh agent/tests/run.sh agent/module/*.sh agent/module/lib/*.sh agent/module/META-INF/com/google/android/update-binary; sh agent/tests/run.sh; busybox sh agent/tests/run.sh. Run them from the repository root."
  FACTORY_REQUIRED_TOOLS=(sh shellcheck busybox)
  # The built ZIPs (agent/dist/) and build.sh stay with a human.
  FACTORY_CODE_PATHS=("agent/module/**" "agent/tests/**" "agent/README.md")
  FACTORY_CODE_COMMANDS=("Bash(sh agent/tests/run.sh:*)" "Bash(busybox sh agent/tests/run.sh:*)" "Bash(shellcheck:*)")
  FACTORY_TEST_FILE_PATTERN='^agent/tests/.*\.sh$'
  # The runner has shellcheck; busybox is installed as in the Agent workflow.
  project_setup() { command -v busybox >/dev/null || sudo apt-get install -y -qq busybox >/dev/null; }
  project_tests() {
    shellcheck -x -s sh agent/build.sh agent/tests/run.sh agent/module/*.sh agent/module/lib/*.sh \
      agent/module/META-INF/com/google/android/update-binary &&
      sh agent/tests/run.sh && busybox sh agent/tests/run.sh
  }
  # No project_start: the module runs as root on a phone the verify stage cannot drive; its tests are the evidence,
  # and the owner checks every command on the reference device before merging (one-way path below).
}

# ---- what the factory never merges on its own ----
# AGENTS.md requires a human for privileged Magisk changes, production deployment, authentication, secret
# handling and SOS behavior. Paths first: the agent's build script and built ZIPs, the locator's build and
# dependency files, the project boundary, the manual setup guide and the runner manifests.
FACTORY_SENSITIVE_PATTERN='^(agent/(build\.sh$|dist/)|apps/locator/(gradle/|gradlew|gradle\.properties|settings\.gradle\.kts|build\.gradle\.kts|app/build\.gradle\.kts)|factory/|SCOPE\.md$|docs/SETUP\.md$|docs/agents/|server/rust-toolchain\.toml$)'
# Then one-way doors. Schema migrations are hard to undo. The agent's module runs as root on the device: the factory
# builds and tests it, and a human reviews it and checks it on the device before merging (AGENTS.md). The content
# pattern also catches code that touches device identity, secrets or SOS, wherever it lives, so those changes wait
# for a human too.
FACTORY_ONE_WAY_PATHS='(^|/)migrations/|^agent/'
FACTORY_ONE_WAY_PATTERN='\b(CREATE|ALTER|DROP)[[:space:]]+(TABLE|INDEX|COLUMN|SCHEMA|DATABASE)\b|fingerprint|certificate|authenticat|authoriz|credential|secret|token|\bsos\b'

# ---- stages ----
# All stages run. Only the server component has a verify stage (its project_start); the locator and the agent have
# none.

# ---- commands ----

# Gradle 8.10 does not run on the runner's default JDK (25). GitHub's runners also ship JDK 21: use it for the
# whole run, so that the setup, the gates and the agents' own Gradle commands share it. Elsewhere JAVA_HOME
# stays as it is.
if [ -n "${JAVA_HOME_21_X64:-}" ]; then
  export JAVA_HOME=$JAVA_HOME_21_X64
  export PATH=$JAVA_HOME/bin:$PATH
fi

# Reasoning effort: medium for the specification stages, low for everything else
# (tests, implementation, verification, reviews, triage, merge and repair).
FACTORY_EFFORT=low
FACTORY_EFFORT_SPEC=medium
FACTORY_EFFORT_USECASES=medium
FACTORY_EFFORT_TESTCASES=medium
FACTORY_EFFORT_TECHSPEC=medium

# The server suite runs for about 12 minutes on the runner, longer than the 5-minute prompt cache of 0.7: keep the
# cache for an hour so that the agent that runs it does not write its whole context again.
FACTORY_PROMPT_CACHE_TTL=1h
