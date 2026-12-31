# Test cases: issue #217

The change corrects one path in `docs/specifications/agent-test-suite/technical.md`. It has no use case (see `no-use-cases.md`) and no running-system behaviour (see `no-feature-path.md`). The cases check the documents and the repository files.

| ID | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-AGENTTEST-011 | unit (document check) | Given `docs/specifications/agent-test-suite/technical.md`, when it is searched for `agent/tests/support.sh`, then it matches at least once, in the bullet that lists `use_fakes_as_functions`, `scan`, `network_hits` and `capture_hits`. | The path is the full `agent/tests/support.sh`, not a bare `support.sh`. |
| TC-002 | FR-AGENTTEST-011 | unit (document check) | Given the same file, when it is searched for `support.inc`, then there are 0 matches. | Any spelling of the old name counts, in code spans and in plain text. |
| TC-003 | FR-AGENTTEST-011 | unit (repository check) | Given the repository, when the path `agent/tests/support.sh` is looked up, then the file exists, and `agent/tests/support.inc` does not. | Guards against the specification naming a file that was renamed again. |
| TC-004 | FR-AGENTTEST-011 | unit (document check) | Given `technical.md` before and after the change, when the two are compared, then the only difference is the path on the line that mentions the helper file. The rest of that line (the helper function names and the explanation of `setup`) is unchanged, and no file under `agent/` changes. | The change touches no code and no test. |
