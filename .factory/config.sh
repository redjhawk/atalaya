# Agent factory configuration for Atalaya. Sourced (bash) by .factory/core/bin/*.
# This file is the project's: the installer creates it once and updates never touch it. Every setting is
# documented in .factory/config.example.sh.

# ---- repository ----
FACTORY_BASE_BRANCH=main
FACTORY_LABEL=ai-dev

# ---- documentation layout ----
FACTORY_DOCS=docs                   # specifications/, use-cases/, changes/, adr/, GLOSSARY.md

# ---- the project, as the agents see it ----
# Two components are open to the factory: the server and the locator. Until the factory supports components
# (redjhawk/customfactory#52) both share these settings, and every run checks both suites. The agent (agent/)
# is a privileged Magisk module that always needs a human.
FACTORY_STACK="Two components. (1) Rust server in server/ (Axum on Tokio, SQLx with SQLite, serde), built as a static x86_64-unknown-linux-musl binary. Integration tests in server/tests/ run the routers in process against a temporary SQLite database. (2) Kotlin Android app in apps/locator/ (package com.jorge.locator, one app module, Gradle with the version catalog apps/locator/gradle/libs.versions.toml, minSdk 31, reference device on Android 14). JVM unit tests in apps/locator/app/src/test/ exercise external behaviour through fakes (location source, clock, a local HTTP/WebSocket server with OkHttp MockWebServer); there is no device or emulator. A change touches only the component its issue names; issues prefixed [#2] are server, [#1] are locator."
FACTORY_TEST_HINT="Server: cargo fmt --check --manifest-path server/Cargo.toml; cargo clippy --manifest-path server/Cargo.toml --all-targets --locked --offline -- -D warnings; cargo test --manifest-path server/Cargo.toml --locked --offline. Always pass --manifest-path server/Cargo.toml instead of changing directory. Locator: apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest. Always pass -p apps/locator and --offline instead of changing directory."
FACTORY_REQUIRED_TOOLS=(cargo curl java)

# Paths the test author and the developer may edit. Dependency manifests (Cargo.toml, Cargo.lock) are
# sensitive and stay with a human.
FACTORY_CODE_PATHS=("server/src/**" "server/tests/**" "server/migrations/**" "server/static/**" "server/README.md" "apps/locator/app/src/**" "apps/locator/README.md")
# Commands they may run. Nothing else runs.
FACTORY_CODE_COMMANDS=("Bash(cargo test:*)" "Bash(cargo check:*)" "Bash(cargo build:*)" "Bash(cargo clippy:*)" "Bash(cargo fmt:*)" "Bash(cargo run:*)" "Bash(apps/locator/gradlew:*)")
# Test files: locked after the TDD red gate. Server tests live in server/tests/, never inside server/src/;
# locator tests live in apps/locator/app/src/test/.
FACTORY_TEST_FILE_PATTERN='^(server/tests/.*\.rs|apps/locator/app/src/test/.*\.kt)$'
FACTORY_LOCKED_EXTRA=("server/rust-toolchain.toml")

# ---- what the factory never merges on its own ----
# AGENTS.md requires a human for privileged Magisk changes, production deployment, authentication, secret
# handling and SOS behavior. Paths first: the privileged agent, the locator's build and dependency files, the
# project boundary, the manual setup guide and the runner manifests.
FACTORY_SENSITIVE_PATTERN='^(agent/|apps/locator/(gradle/|gradlew|gradle\.properties|settings\.gradle\.kts|build\.gradle\.kts|app/build\.gradle\.kts)|factory/|SCOPE\.md$|docs/SETUP\.md$|docs/agents/|server/rust-toolchain\.toml$)'
# Then one-way doors. Schema migrations are hard to undo. The content pattern also catches code that touches
# device identity, secrets or SOS, wherever it lives, so those changes wait for a human too.
FACTORY_ONE_WAY_PATHS='(^|/)migrations/'
FACTORY_ONE_WAY_PATTERN='\b(CREATE|ALTER|DROP)[[:space:]]+(TABLE|INDEX|COLUMN|SCHEMA|DATABASE)\b|fingerprint|certificate|authenticat|authoriz|credential|secret|token|\bsos\b'

# ---- stages ----
# All stages run. The verify stage is enabled by project_start below.

# ---- commands ----

# Gradle 8.10 does not run on the runner's default JDK (25). GitHub's runners also ship JDK 21: use it for the
# whole run, so that the setup, the gates and the agents' own Gradle commands share it. Elsewhere JAVA_HOME
# stays as it is.
if [ -n "${JAVA_HOME_21_X64:-}" ]; then
  export JAVA_HOME=$JAVA_HOME_21_X64
  export PATH=$JAVA_HOME/bin:$PATH
fi

# Fetch the crates and the Gradle dependencies once, with network, so that tests and builds run offline
# afterwards. The Gradle build also downloads the Android build tools and lint into the Gradle cache.
project_setup() {
  cargo fetch --locked --manifest-path server/Cargo.toml &&
    apps/locator/gradlew -p apps/locator --no-daemon -q assembleDebug lintDebug testDebugUnitTest
}

# The whole suite: it must fail at the TDD red gate and pass at the green gate. Runs without credentials.
project_tests() {
  cargo fmt --check --manifest-path server/Cargo.toml &&
    cargo clippy --manifest-path server/Cargo.toml --all-targets --locked --offline -- -D warnings &&
    cargo test --manifest-path server/Cargo.toml --locked --offline &&
    apps/locator/gradlew -p apps/locator --offline -q assembleDebug lintDebug testDebugUnitTest
}

# New tests must be formatted before they are locked. $1: the test files.
project_red_checks() { cargo fmt --check --manifest-path server/Cargo.toml; }

# ---- verify stage: an agent drives the feature path on the running server ----
# The database sits in an ignored folder, and the test device named in the verify prompt is enrolled before
# the server starts: the verify agent may only run curl.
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

# Reasoning effort: medium for the specification stages, low for everything else
# (tests, implementation, verification, reviews, triage, merge and repair).
FACTORY_EFFORT=low
FACTORY_EFFORT_SPEC=medium
FACTORY_EFFORT_USECASES=medium
FACTORY_EFFORT_TESTCASES=medium
FACTORY_EFFORT_TECHSPEC=medium
