# Locked test problem: TC-122

`AlarmPrivacyTest` test `TC-122 the alarm tests and README section use only fake ids, times and no real-looking data`
fails on the alarm test files themselves, whatever the implementation does:

```
java.lang.AssertionError: expected:<[]> but was:<[java.io, java.io, java.io]>
```

The hostname pattern `\b[a-z0-9-]+\.(com|net|org|es|io|dev)\b` matches the Java package `java.io` in the imports of
the locked test files:

- `AlarmHarness.kt`: `import java.io.Closeable`, `import java.io.File`
- `AlarmPrivacyTest.kt`: `import java.io.File`

The README alarm section has no match. Fix the test: skip `import`/`package` lines, or exclude package names such as
`java.io` from the hostname pattern (for example require the match not to be followed by `.`, or not be preceded by
`import `).

Everything else in the suite passes with the implementation (783 tests, 1 failed: this one).
