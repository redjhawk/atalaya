# Blocking review findings (round 1)

## R1-01 [spec] `atalaya.db:1`

Unrelated binary artifact in the PR. Issue #13 asks for batch intake, idempotency and the README contract; nothing asks for a database file at the repository root, and the technical specification's 'Files to change' lists only the migration, server/src/telemetry.rs, server/src/telemetry/batch.rs and server/README.md. Evidence: commit 32420ec (test(verify)) adds the 45 KiB SQLite file `atalaya.db`, the default path from server/src/config.rs:83 (`PathBuf::from("atalaya.db")`) used when the server ran from the repository root during verification. It is outside the paths the code stages may edit. A server database stores enrolled device fingerprints, fixes and samples by design, so this file very likely contains them (not inspected). AGENTS.md rule 5 says never to put device credentials or location data in source control, and the project rules forbid committing certificate fingerprints. Even if the values are fake, a committed runtime database can later pick up real data and conflicts with every run. Fix: add `atalaya.db` to `<change folder>/delete.txt` so it is removed from the branch. Ask a human to add `*.db` (with `-wal`/`-shm`) to `.gitignore`, and make verification set `ATALAYA_DATABASE_PATH` to a temporary directory.

Triage: Confirmed: commit 32420ec (verify) adds the 45 KiB SQLite file `atalaya.db` at the repository root (`git ls-files` lists it, `.gitignore` does not ignore it). It is a run artifact unrelated to issue #13, outside every component, and it stores a device fingerprint, so it is unrelated work mixed into the PR and conflicts with AGENTS.md rule 5. The fix is to list `atalaya.db` in the change folder's delete.txt; the path lies outside the code stages' editable paths, so a human may have to remove it if the pipeline will not.

## R1-02 [standards] `atalaya.db:1`

AGENTS.md 'Delivery rules' 2 and 5, and the project rule 'Never write credentials, hostnames, certificate fingerprints or real location data': commit 32420ec (verify stage) adds a SQLite database at the repository root. It holds a device row ('verify-phone' with fingerprint 1111…1111) and the full schema. It is a run artifact, it sits outside every component and outside the paths the code stages may edit (server/src/**, server/tests/**, …), and it holds a fingerprint, even though a fake one. Fix: list `atalaya.db` in the change folder's delete.txt, and have the verify run use a temporary path (as the integration tests do with TempDir) so that no database lands in the working tree.

Triage: Same defect as R1-01, seen on the standards axis: the committed `atalaya.db` from the verify run holds a device row with a fingerprint. The same fix covers it: list `atalaya.db` in delete.txt.

