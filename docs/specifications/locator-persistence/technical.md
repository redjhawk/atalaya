# Technical specification: the locator comes back if it is removed

Functional specification: `functional.md` (this folder). Origin: issue #94. Contract: `agent/README.md`.
No new ADR: this is the *root persistence* the agent's README already named, with no network and no new trust
(ADR 0002, about downloaded artifacts, still stands; ADR 0003, no server contact, is preserved).

## Where

`agent/module/lib/agent.sh`, POSIX sh (mksh on the device, with toybox `cp`, `sed`, `ls`):

- `LOCATOR_STASH_DIR` (default `/data/adb/atalaya/apk/`): the local copy of the locator's APK files. Overridable in
  tests via the environment.
- `locator_apk_files` prints every installed APK path of the locator (`pm path`, `package:` prefix stripped): base
  and splits.
- `stash_locator` copies those files into `LOCATOR_STASH_DIR` through a `.tmp` sibling renamed into place, so the
  copy is replaced atomically. Silent when the source files are not present (nothing to copy). It logs
  `locator stashed`.
- `stash_present` is true when a copy exists.
- `reinstall_locator` runs `pm install -r` (one file) or `pm install-multiple -r` (splits) against the copy, and logs
  `locator reinstalled` or `locator reinstall failed`. On success it also logs `enrolment needed`: an uninstall
  destroyed the locator's key and certificate, so the reinstalled locator is unenrolled and reports nothing until it
  is enrolled again on site (ADR 0003). The agent infers this from the reinstall, not from reading the locator's
  storage, and cannot re-enrol it (it holds no key or certificate).
- `check_once`:
  - When the locator is not installed and `stash_present`, it calls `reinstall_locator`, re-reads `pm path`, and on
    success treats it as freshly installed (`applied` reset, so permissions are granted and the copy refreshed). On
    failure it returns quietly, the failure already logged (FR-PERSIST-002, FR-PERSIST-003, FR-PERSIST-004).
  - When the locator is not installed and there is no copy, it keeps the old behaviour: `locator not installed`
    (FR-PERSIST-003).
  - When the APK path changed (first sight, install or update), it calls `stash_locator` before granting
    (FR-PERSIST-001).

A quiet cycle (installed, granted, running) changes nothing: the APK path is unchanged, so `stash_locator` is not
called, and the cycle still writes nothing (FR-PERSIST-005).

## Tests

`agent/tests/run.sh`, run with `sh` and `busybox sh`; `shellcheck -x` in CI. The fake `pm` gains `install` and
`install-multiple`, which mark the locator installed again from the copy, or fail when `pm-install-fails` is set. The
fake locator's APK is a real file under the work directory so the agent can copy it. New cases cover: copied on first
sight; a quiet cycle copies nothing; reinstalled and logged after an uninstall; a failed reinstall logged as such and
not doubled with `locator not installed`; and, without a copy, the old `locator not installed` path. The scope tests
(no network, no capture commands in the module) still pass.
