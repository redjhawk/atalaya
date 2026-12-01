# ADR 0004: Timestamped Server Releases

Without this ADR, a competent agent would publish server binaries under `latest`, a semantic version unrelated to the deployment time, or an ambiguous local timestamp, making it difficult to identify, reproduce or roll back an installation on the T310.

## Status

Accepted

## Decision

Server releases use a UTC timestamp as the release version, in the exact `YYYYMMDDHHMMSS` form. For example, `20261130230155` means 2026-11-30 23:01:55 UTC. The GitHub release tag is `server-vYYYYMMDDHHMMSS`, and the static x86_64 musl binary asset is named `atalaya-server-x86_64-linux-YYYYMMDDHHMMSS`.

The timestamp identifies the published server build; it is not a semantic-version guarantee. A release is created once for a reviewed commit and must not be recreated under the same version. The release includes the binary and a separate `SHA256SUMS` file for integrity verification. The T310 deployment downloads and verifies the exact version named by the operator before installing it.

## Consequences

- The deployed and rollback versions are unambiguous and lexically sortable.
- UTC avoids timezone and daylight-saving ambiguity.
- `latest` is never used as an installation identifier.
- The release process must verify that the timestamp tag does not already exist and that the binary matches the T310 architecture and SHA-256 checksum.
- The chosen format is easy to read and automate but intentionally has one-second resolution; a process that needs simultaneous independent builds must wait for a different UTC second or reject the collision instead of overwriting a release.
