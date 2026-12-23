# No feature path for #197

The change is confined to the locator (`apps/locator/`): how it normalizes call and contact numbers with the policy's default region (FR-CALLSCREEN-026 to FR-CALLSCREEN-030). The server and its contract do not change, so the verify stage, which only reaches the running server over HTTP, has no surface to drive. The behaviour is covered by the locator's JVM tests (acceptance criterion 4 of `docs/specifications/locator-call-screening/functional.md`) and the manual checklist in `apps/locator/README.md`.

Answers taken from the trusted comments: the owner points to `libphonenumber`, already added to `main` by PR #210, for number normalization (question 1, option a), so questions 2 and 3 no longer apply. Question 4 had a stated default with no objection: a national number that cannot be normalized is still cut or rejected (FR-CALLSCREEN-029).

Note for later stages: the library entry came to `main` in PR #210 after this branch last merged `main`; the branch needs `main` merged again before the library can be used.
