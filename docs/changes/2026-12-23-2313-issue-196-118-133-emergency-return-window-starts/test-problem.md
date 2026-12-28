# Locked test problem

Test: `CallsPrivacyTest` › `TC-069 the window store writes only one instant`
(`apps/locator/app/src/test/java/com/jorge/locator/calls/CallsPrivacyTest.kt`).

The test extracts the arguments with `Regex("writeAtomically\\(([^)]*)\\)")` and expects
`listOf("file, endMs.toString()")`. The capture group `[^)]*` cannot contain `)`, so it can never equal a value
that ends in `)`. With the call the technical specification prescribes, `writeAtomically(file, endMs.toString())`,
the group captures `file, endMs.toString(` and the assertion fails:

```
expected:<[file, endMs.toString()]> but was:<[file, endMs.toString(]>
```

No source text can satisfy both the regex and the expected value.

Suggested fix (either):
- expect `listOf("file, endMs.toString(")`; or
- capture to the end of the line, e.g. `Regex("writeAtomically\\((.*)\\)\\s*$", RegexOption.MULTILINE)`.

Everything else passes: the implementation (`ReturnWindowStore.kt`, `CallScreener.kt`, `LocationService.kt`,
README) is in place and the other 623 tests pass with
`apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest`.
