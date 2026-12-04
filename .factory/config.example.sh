# Reference of every setting of the agent factory, with an example value. Managed by the installer: it is
# replaced on each update, so do not edit it. Copy what you need to .factory/config.sh.

# ---- repository ----
FACTORY_BASE_BRANCH=main            # the branch the factory merges into
FACTORY_LABEL=ai-dev                # the label that starts the factory on an issue
# FACTORY_TRUSTED_ACTORS=owner      # comma-separated GitHub logins whose issues and comments are instructions (default: the repository owner)

# ---- documentation layout (all under FACTORY_DOCS) ----
FACTORY_DOCS=docs                   # specifications/, use-cases/, changes/, adr/, GLOSSARY.md
# FACTORY_API_CONTRACT=API.md       # a canonical API contract file the spec stages keep current (optional)

# ---- the project, as the agents see it ----
FACTORY_STACK="describe the stack here, e.g. TypeScript + Node backend, React frontend, PostgreSQL"
FACTORY_TEST_HINT="npm test, npm run build"   # the commands the agents run, in words
FACTORY_REQUIRED_TOOLS=(node npm)  # checked before a run

# Paths the test author and the developer may edit (Claude Code Edit globs). Sensitive paths are refused.
FACTORY_CODE_PATHS=("src/**" "tests/**")
# Commands they may run (Claude Code Bash rules). Nothing else runs.
FACTORY_CODE_COMMANDS=("Bash(npm test:*)" "Bash(npm run build)" "Bash(npx vitest:*)")
# Test files (extended regex): locked after the TDD red gate.
FACTORY_TEST_FILE_PATTERN='(\.(test|spec)\.[cm]?[jt]sx?)$'
# Files the gates execute that must not change after the red gate either (globs), e.g. the test runner config.
FACTORY_LOCKED_EXTRA=("vitest.config.*" "playwright.config.*")

# ---- what the factory never merges on its own ----
# Always protected: CI, the factory, agent instructions and skills, dependency manifests. Add your own (regex):
FACTORY_SENSITIVE_PATTERN='^(deploy/|infra/|Dockerfile$)'
# FACTORY_DEPENDENCY_PATTERN='(^|/)(package(-lock)?\.json|go\.(mod|sum)|...)$'   # dependency manifests (default: the common ones of npm, Go, Rust, Python, Ruby, PHP)
# FACTORY_SENSITIVE_EXCEPT='^deploy/README\.md$'   # narrows your own patterns (never the core list or the skills)
# One-way doors: hard to undo after the merge, so a human merges them (regex on paths / on added lines).
# FACTORY_ONE_WAY_PATHS='(^|/)migrations?/'
# FACTORY_ONE_WAY_PATTERN='\b(CREATE|ALTER|DROP)[[:space:]]+(TABLE|INDEX|COLUMN|SCHEMA|DATABASE)\b'

# ---- stages ----
# FACTORY_SKIP_STAGES="usecases techspec"   # optional stages: usecases, techspec, verify
# FACTORY_SMALL_LABEL=factory:small   # an issue with this label skips usecases and techspec (a small change)
# Reasoning effort of the agents: low, medium (default), high, xhigh or max. One setting for all of them, and one
# per agent that overrides it, named after the agent in capitals: SPEC USECASES TESTCASES TECHSPEC TESTS IMPLEMENT
# VERIFY REVIEW_SPEC REVIEW_STANDARDS TRIAGE MERGE REPAIR TICKETS. Also repository variables of the same names.
# FACTORY_EFFORT=medium
# FACTORY_EFFORT_IMPLEMENT=high
# Model of the agents. Each has a default: Opus for spec, tests, implement, verify, review-spec, triage, repair;
# Sonnet (about half the cost) for usecases, testcases, techspec, review-standards, merge, tickets, whose work a gate
# or a later agent checks. FACTORY_MODEL sets one model for all of them; FACTORY_MODEL_<AGENT> one agent's (named as
# for the effort). Also repository variables of the same names.
# FACTORY_MODEL=claude-opus-5-5
# FACTORY_MODEL_TECHSPEC=claude-opus-5-5
# FACTORY_MAX_BUDGET_USD=5   # the most one agent session may spend (claude --max-budget-usd); unset: no cap
# FACTORY_PROMPT_CACHE_TTL=5m   # prompt cache of each agent's session: 5m (default; cheaper writes) or 1h
# FACTORY_SKILL_DIRS=".agents/skills .claude/skills project-skills skills"   # where the project's skills live (read, never edited)
# FACTORY_SKILL_EXCLUDE="grilling prototype"   # skills to leave out of the agents' prompts (user-invoked ones always are)
# FACTORY_LOG_NOISE='^\[WebServer\]'        # gate output lines to hide in issue comments (regex)
# FACTORY_LIMIT_PATTERN='RESOURCE_EXHAUSTED|my-gateway: budget spent'   # more account-limit messages (regex), added to .factory/core/limits.tsv
# FACTORY_TICKETS_MAX=12          # factory tickets: the most use cases one request is split into
# FACTORY_TICKETS_MAX_TURNS=60    # factory tickets: the agent's turn limit

# ---- commands (bash functions) ----

# Install dependencies (CI, and the base-branch check in a fresh worktree).
project_setup() { npm ci; }

# The whole suite: it must fail at the TDD red gate and pass at the green gate. Runs without credentials.
project_tests() { npm test && npm run build; }

# Extra checks on the new tests before they are locked (formatting, the runner lists them). $1: the test files.
# project_red_checks() { :; }

# Security scan before merging (FACTORY_SECURITY=0 skips it).
# project_security_scan() { npm audit --omit=dev --audit-level=high; }

# ---- verify stage: an agent drives the feature path on the running system ----
# Define project_start to enable it. It runs in the background, without credentials, and is stopped afterwards.
# project_start() { npm run build && PORT=4173 npm run preview; }   # in the foreground, or one that returns (docker compose up -d)
# project_ready() { curl -fs http://localhost:4173 >/dev/null; }    # polled until it succeeds (FACTORY_VERIFY_WAIT checks, 2 s apart)
# project_stop() { docker compose down; }                           # only for a system that project_start left running elsewhere
# FACTORY_VERIFY_URL=http://localhost:4173
# FACTORY_VERIFY_COMMANDS=("Bash(npx playwright-cli:*)" "Bash(curl:*)")

# ---- monorepos: several components (optional) ----
# Leave this out for one component: the settings above are it. With components, a change is bound to the components
# whose roots its technical specification names; only those settings, permissions, suite and system then apply. A
# change across components is split: its contract first, then one sub-issue per component (core/docs/WORKFLOW.md).
# Step by step: docs/MONOREPOS.md of the factory; a complete example: examples/monorepo/config.sh.
# Per component, in component_<name> (- becomes _): FACTORY_STACK FACTORY_TEST_HINT FACTORY_REQUIRED_TOOLS
# FACTORY_CODE_PATHS (default: "<root>**") FACTORY_CODE_COMMANDS FACTORY_TEST_FILE_PATTERN FACTORY_LOCKED_EXTRA
# FACTORY_VERIFY_URL FACTORY_VERIFY_COMMANDS, and project_setup project_tests project_red_checks project_start
# project_ready project_stop. Without project_start, that component has no verify stage. Everything else is shared.
# FACTORY_COMPONENTS=("server=server/" "locator=apps/locator/")
# component_server() {
#   FACTORY_STACK="Rust HTTP server (axum), SQLite"; FACTORY_TEST_HINT="cargo test"; FACTORY_REQUIRED_TOOLS=(cargo)
#   FACTORY_CODE_COMMANDS=("Bash(cargo test:*)" "Bash(cargo build:*)"); FACTORY_TEST_FILE_PATTERN='^server/tests/.*\.rs$'
#   project_setup() { (cd server && cargo fetch); }
#   project_tests() { (cd server && cargo test); }
#   project_start() { (cd server && cargo run); }
#   project_ready() { curl -fs http://localhost:8080/health >/dev/null; }
# }
# component_locator() {
#   FACTORY_STACK="Kotlin Android app, Gradle"; FACTORY_TEST_HINT="./gradlew test"; FACTORY_REQUIRED_TOOLS=(java)
#   FACTORY_CODE_COMMANDS=("Bash(./gradlew test:*)"); FACTORY_TEST_FILE_PATTERN='^apps/locator/.*/src/test/.*Test\.kt$'
#   project_tests() { (cd apps/locator && ./gradlew test); }   # no project_start: verified through its tests
# }
