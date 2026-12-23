# Test cases: number normalization for any region (#197)

Component: `locator` only (JVM tests with the existing `CallsRig` fakes: agenda, emergency detector, clock, role; no
device, no network). Specification: `docs/specifications/locator-call-screening/functional.md`
(FR-CALLSCREEN-026 to 030). Use case: UC-CALLSCREEN-011. IDs start at TC-101 to stay clear of the TC numbers of #133.

Verdict literals: A = allowed (outgoing established / incoming rings), B = blocked (outgoing cut / incoming rejected).
Every row is checked in four ways unless stated: outgoing and incoming, in `EXPLICIT_LIST` and in `ALL_CONTACTS`
(the listed number is placed in the fake agenda). Expected values are literals written in the case, not recomputed.

## Cases

| ID | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-101 | FR-CALLSCREEN-026; UC-CALLSCREEN-011 (A1) | unit | Given `EXPLICIT_LIST` `["+34600000001"]`, region `JP`. When outgoing `+34 600 00 00 01` and incoming `0034600000001` arrive. Then both A. | `+` and `00` prefixes; region the old table did not know; formatting spaces. |
| TC-102 | FR-CALLSCREEN-026, 008; UC-CALLSCREEN-011 (A1) | unit | Given the same list, regions `JP`, `ES`, `FR`, `GB`, `US`, `ZZ`. When incoming `+34600000001` and `0034600000001`. Then A for every region; and with listed `+34600000001`, `+34600000002` is B for every region. | Same result with any default region; near-miss number blocked. |
| TC-103 | FR-CALLSCREEN-027; UC-CALLSCREEN-011 (main) | unit | Given `EXPLICIT_LIST` `["+81312345678"]`, region `JP`. When outgoing `03-1234-5678`. Then A. When outgoing `03-1234-5679`. Then B. | Region outside ES/FR/PT/GB/US/CA; one digit different. |
| TC-104 | FR-CALLSCREEN-027; UC-CALLSCREEN-011 (main) | unit | Given region `JP`, listed `+81312345678`. When incoming `03-1234-5678`, `0312345678`, `+81 3 1234 5678`. Then all three A; incoming `03-1234-5679` B. | Same number written three ways; incoming direction. |
| TC-105 | FR-CALLSCREEN-027; UC-CALLSCREEN-011 | unit | Given `ALL_CONTACTS`, region `JP`, agenda entry `03-1234-5678`. When incoming `+81312345678` and outgoing `03-1234-5678`. Then A for both; outgoing `03-1234-5679` B. | Agenda number read with the policy region. |
| TC-106 | FR-CALLSCREEN-027; UC-CALLSCREEN-011 | unit | Given listed numbers and regions: `DE` listed `+4930123456`, dialled `030 123456` → A; `AU` listed `+61212345678`, dialled `(02) 1234 5678` → A; `BR` listed `+551123456789`, dialled `(11) 2345-6789` → A; each with a one-digit-different dialled number → B. | Several other regions, trunk prefix and area-code punctuation. |
| TC-107 | FR-CALLSCREEN-028; UC-CALLSCREEN-011 (A2) | unit | Given region `GB`, listed `+441632960001` and `+44169770123`. When dialled `01632 960 001`, `1632 960 001`, `016977 0123`, `16977 0123`. Then all four A, outgoing and incoming. | Two national lengths; with and without the trunk `0`. |
| TC-108 | FR-CALLSCREEN-028; UC-CALLSCREEN-011 (A2) | unit | Given `ALL_CONTACTS`, region `GB`, agenda entry `016977 0123`. When incoming `+44169770123`. Then A. When incoming `+44169770124`. Then B. | Variable-length number from the agenda; near miss. |
| TC-109 | FR-CALLSCREEN-028; UC-CALLSCREEN-011 (A2) | unit | Given region `FR`, listed `+33612345678`. When dialled `06 12 34 56 78` and `6 12 34 56 78`. Then A; `06 12 34 56 79` B. | Trunk `0` optional in another region. |
| TC-110 | FR-CALLSCREEN-029; UC-CALLSCREEN-011 (E1) | unit | Given region `ES`, listed `+34600000`, plus an agenda entry `600 00 00` in a second rig. When dialled `600 00 00` (7 digits). Then B in every mode and direction, although the digits equal the national part of the listed number. | Length impossible in the region; digits coincide with the allowed number. |
| TC-111 | FR-CALLSCREEN-029; UC-CALLSCREEN-011 (E1) | unit | Given region `ES`, listed `+34600000001`. When dialled `600 00 00 01 23` (too long) and `6000` (too short). Then B. Dialled `600 00 00 01` still A. | Too long and too short; valid control. |
| TC-112 | FR-CALLSCREEN-029, 002, 003; UC-CALLSCREEN-011 (E1) | unit | Given `ES`, restriction active, outgoing `600 00 00` with no matching list. Then the outgoing is cut (B) and the incoming of the same digits is rejected (B); with policy `OFF` the same two calls are A. | Unnormalizable number blocked only while the restriction is active. |
| TC-113 | FR-CALLSCREEN-029; UC-CALLSCREEN-011 (E2) | unit | Given region `ZZ` (accepted by the server), listed `+34600000001`. When dialled `600 00 00 01`, `0600000001`. Then B in all four ways. | Region without a numbering plan; digits match a listed national part. |
| TC-114 | FR-CALLSCREEN-029, 026; UC-CALLSCREEN-011 (E2) | unit | Given region `ZZ`, listed `+34600000001`. When outgoing `+34 600 00 00 01` and incoming `0034600000001`. Then A. | International numbers still work with an unknown region. |
| TC-115 | FR-CALLSCREEN-029, 005; UC-CALLSCREEN-011 | unit | Given `ALL_CONTACTS`, region `ES`, agenda `[600 00 00 (impossible), 600 00 00 01]`. When incoming `+34600000001` then a call of `600 00 00`. Then A for the first, B for the second: the unnormalizable agenda number is ignored and does not crash or allow anything. | Mixed agenda; ignored entry. |
| TC-116 | FR-CALLSCREEN-029; UC-CALLSCREEN-011 | unit | Given each of an empty string, `abc`, `+`, `00`, `++34600000001`, region `ES`, `EXPLICIT_LIST` `["+34600000001"]`. When dialled. Then B for each and no exception. | Garbage and empty input. |
| TC-117 | FR-CALLSCREEN-029; UC-CALLSCREEN-011 | unit | Given lower-case region `jp` or empty region `""` or three letters `JPN` in a stored policy, listed `+81312345678`. When dialled `03-1234-5678`. Then B and no exception; `+81 3 1234 5678` is A. | Malformed region value never throws and never allows a national number. |
| TC-118 | FR-CALLSCREEN-030; UC-CALLSCREEN-011 (A3) | unit | Given region `US`, listed `+15555550101`. When dialled `(555) 555-0101`. Then A; `555-0102` B. | Unassigned (555) number still normalizes. |
| TC-119 | FR-CALLSCREEN-030, 008; UC-CALLSCREEN-011 (A3) | unit | Rerun the literal rows of the existing RegionTest (TC-011, TC-012, TC-013 of #133: ES/FR `600 00 00 01`; `+34`, `0034`; `+1 555 555 0101` with `ES` B; FR `06 12 34 56 78`). Then each gives the same verdict as before this change. | Regression of existing behaviour; those tests stay green unchanged. |
| TC-120 | FR-CALLSCREEN-026, 027, 028, 029; UC-CALLSCREEN-011 | integration | Given a rig with the real screening service path and a saved policy applied through `UPDATE_CALL_POLICY` from the local test server: `EXPLICIT_LIST` `["+81312345678"]`, region `JP`, no network afterwards. When the person dials `03-1234-5678`, then `03-1234-5679`, and an incoming `+81 3 1234 5678` arrives. Then A, B, A, with no request to the server for the decisions. | Full flow with a policy region changed by command; offline decision (FR-CALLSCREEN-009). |
| TC-121 | FR-CALLSCREEN-027; UC-CALLSCREEN-011 | integration | Given policy region `JP` saved, the screener restarted from storage. When the person dials `03-1234-5678` with listed `+81312345678`. Then A; the saved policy file holds no dialled number. | Restart keeps the region; no call data saved (FR-CALLSCREEN-018 not regressed). |
| TC-122 | FR-CALLSCREEN-025; UC-CALLSCREEN-011 | unit | Given `apps/locator/README.md`. When read by the docs test. Then the call-screening section says numbers normalize with the default region according to the numbering plan of any region, and mentions that a number not valid in the region is blocked while the restriction is active. | Documentation requirement touched by #197. |

## Coverage

| Requirement | Cases |
|---|---|
| FR-CALLSCREEN-026 | TC-101, TC-102, TC-114, TC-120 |
| FR-CALLSCREEN-027 | TC-103, TC-104, TC-105, TC-106, TC-120, TC-121 |
| FR-CALLSCREEN-028 | TC-107, TC-108, TC-109, TC-120 |
| FR-CALLSCREEN-029 | TC-110, TC-111, TC-112, TC-113, TC-114, TC-115, TC-116, TC-117, TC-120 |
| FR-CALLSCREEN-030 | TC-118, TC-119 |
| FR-CALLSCREEN-025 (modified line) | TC-122 |
| FR-CALLSCREEN-008 (existing, same results) | TC-102, TC-119 |

| Use case | Cases |
|---|---|
| UC-CALLSCREEN-011 | all of TC-101 to TC-122 |

## Notes for the test stage

- The existing `RegionTest.kt` stays as is; new cases go in a new test class in `apps/locator/app/src/test/java/com/jorge/locator/calls/`, using `CallsRig`, `policy(...)`, `out(...)` and `inc(...)`.
- Expected verdicts are the literals above (e.g. `+81312345678`); do not compute them with the library in the test.
- The numbers use obviously fake examples; none is a real person's number.
- The library `libphonenumber` came to `main` in PR #210; `main` must be merged before the implementation uses it. Tests must pass whichever way the implementation normalizes.
