# Test cases: optional FDN hardening (issue #136)

The change only edits `docs/OPERATIONS.md`. No component code changes, so there is no HTTP, UI or device flow to drive. The
cases are content checks on the real file, `docs/OPERATIONS.md`, extracted as the FDN section (from its heading to the next
heading of the same or a higher level). Level "integration" means the check reads the real file; there are no mocks. They
can run as a repository-level check that reads the file, or as a reviewer checklist. Expected values are literals written
here, not derived from the section text.

| TC | FR / UC | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-FDN-001, UC-FDN-001 | integration | Given `docs/OPERATIONS.md`. When the headings are listed. Then exactly one heading mentions «marcación fija» or «FDN», and that heading or the first sentence under it contains the word «opcional». | A heading with FDN but no "opcional" in either place fails. Two FDN sections fail (the operator must find one place). |
| TC-002 | FR-FDN-002, UC-FDN-001 | integration | Given the FDN section. When read. Then it says that outgoing calls and SMS are limited to a list of numbers stored on the SIM, and that the limit still applies if the SIM is moved to another phone («otro móvil»). | Both ideas must be present, not only one. It stays within about two sentences for this explanation. |
| TC-003 | FR-FDN-003, UC-FDN-001 | integration | Given the FDN section. When read. Then it says it is an «extra» and «independiente» layer, that Atalaya does not need it, and that locator, agent, server and panel work the same with it on or off. | All four components are named: locator, agente, server, panel. |
| TC-004 | FR-FDN-004, UC-FDN-001, UC-FDN-002 | integration | Given the FDN section. When read. Then it says it is «no se gestiona en remoto», that no component activates it, deactivates it, changes its list or shows its status, and that any change is made by hand on the device. | Each of the four verbs/effects (activar, desactivar, cambiar la lista, mostrar el estado) is present. The statement also appears in the deactivation part, not only in the intro (UC-FDN-002). |
| TC-005 | FR-FDN-005, UC-FDN-001 | integration | Given the FDN section. When the activation steps are read. Then it says activation is «manual» and «una sola vez», on the device and with the PIN2. The steps form a numbered list that starts from the device's call settings. The step that adds allowed numbers to the list comes before the step that turns FDN on with the PIN2. | Order check: the position of the "add numbers" step is lower than the "activate" step. A note says menu names vary by Android version. A note says the SIM or the operator may not support it. |
| TC-006 | FR-FDN-006, UC-FDN-001 | integration | Given the FDN section. When read. Then it says to add the numbers the device must call or send SMS to before activating, and warns that a call or SMS to a number not in the list does not go out. | The warning covers both calls and SMS. The text uses placeholders for the numbers (see TC-010). |
| TC-007 | FR-FDN-007, UC-FDN-001, UC-FDN-002 | integration | Given the FDN section. When read. Then it warns that the PIN2 differs from the SIM PIN, that it locks after several failed attempts, and that the PUK2 from the operator is then needed. It says the PIN2 and PUK2 are kept outside the repository and not written in issues. | The warning is before the activation step or next to it, and also applies to deactivation (UC-FDN-002). The words PIN2 and PUK2 are both present. |
| TC-008 | FR-FDN-008, UC-FDN-001 | integration | Given the FDN section. When the check part is read. Then it describes three checks: a call to a listed number goes out, a call to an unlisted number does not go out, and the locator status screen still shows «Conexión de comandos: conectada» with mobile data. It tells the operator not to use an emergency number for the test. | The exact literal «Conexión de comandos: conectada» is present. The text does not suggest calling an emergency number as the unlisted-number test. |
| TC-009 | FR-FDN-009, UC-FDN-002 | integration | Given the FDN section. When the undo part is read. Then it says to turn FDN off from the same menu with the PIN2. | Undo is also by hand on the device (links to TC-004). It mentions nothing about a remote or panel option. |
| TC-010 | FR-FDN-010, UC-FDN-001, UC-FDN-002 | integration | Given the FDN section. When searched with these patterns: a run of 7 or more digits (allowing spaces, dashes and a leading `+`), `PIN2` or `PUK2` followed by `:`/`=` and a digit, and 4 to 8 digit codes next to PIN/PUK. Then there are 0 matches. Every number and code in the section is written as `<…>` (for example `<número permitido>`, `<PIN2>`). | Placeholders such as `<PIN2>` do not count as a match. The step count digits in the numbered list («1.», «2.») do not count. An ICCID, IMSI or IMEI-like value (15 or more digits) is also 0 matches. |
| TC-011 | FR-FDN-001, FR-FDN-003, FR-FDN-004, UC-FDN-001 | integration | Given the repository diff against `main`. When the changed files are listed. Then the only changed paths are `docs/OPERATIONS.md`, factory documents under `docs/changes/`, `docs/specifications/`, `docs/use-cases/`, `docs/FUNCTIONAL_SPECIFICATIONS.md` and `docs/GLOSSARY.md`. No file under `server/`, `apps/locator/` or `agent/` changes. | Guards the exclusion «no code changes»: a new FDN route, setting or status field in any component fails. |
| TC-012 | FR-FDN-001, FR-FDN-010, UC-FDN-001 | integration | Given `docs/OPERATIONS.md` after the change. When the rest of the file (outside the FDN section) is compared with `main`. Then the other sections are unchanged and the FDN section uses the same `<…>` placeholder style as them. | A link or table of contents entry, if the file has one, points to the new section. |
| TC-013 | FR-FDN-001 to FR-FDN-010, UC-FDN-001, UC-FDN-002 | end-to-end (reader walkthrough) | Given only `docs/OPERATIONS.md`. When a reviewer follows the section as the operator: reads that it is optional, adds a listed number, activates, runs the three checks, then deactivates. Then each of the three tasks (activate, check, deactivate) can be done without another source, except the exact menu names of the device's Android version. | Reviewer finds no step that refers to a panel, server, locator or agent action to change FDN. Reviewer finds no real number, PIN2 or PUK2. |

## Coverage

| FR | Cases |
|---|---|
| FR-FDN-001 | TC-001, TC-011, TC-012, TC-013 |
| FR-FDN-002 | TC-002, TC-013 |
| FR-FDN-003 | TC-003, TC-011, TC-013 |
| FR-FDN-004 | TC-004, TC-011, TC-013 |
| FR-FDN-005 | TC-005, TC-013 |
| FR-FDN-006 | TC-006, TC-013 |
| FR-FDN-007 | TC-007, TC-013 |
| FR-FDN-008 | TC-008, TC-013 |
| FR-FDN-009 | TC-009, TC-013 |
| FR-FDN-010 | TC-010, TC-012, TC-013 |
