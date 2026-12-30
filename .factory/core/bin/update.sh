#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# Update the agent factory of this repository to a newer release.
#
#   .factory/core/bin/factory update [--check] [--ref vX.Y.Z] [--repo <url>] [--summary <file>] [--dry-run]
#
# Finds the latest release of the factory's repository (the manifest's, or --repo), or takes --ref (a release tag
# vX.Y.Z), downloads it, checks its SHA256SUMS, and runs that release's own installer on this repository: what the
# new version installs is decided by the new version. Your configuration and local extensions are never touched, except that
# the installer rewrites folder command rules in config.sh into their working form; files you edited are merged (see
# install.sh). Prints the upgrade notes of every version in between.
#   --check     only say whether an update exists: the last line is "available <tag>" or "up-to-date <tag>"
#   --summary   also write a Markdown summary (versions, upgrade and optional notes, what the installer did), for a pull request
set -euo pipefail

fail() { printf 'factory update: %s\n' "$*" >&2; exit 1; }
# A ref is a release tag vX.Y.Z, nothing else: the command line and the factory-update workflow share this rule.
TAG_RE='^v[0-9]+\.[0-9]+\.[0-9]+$'
check_ref() {
  [[ $1 =~ $TAG_RE ]] ||
    fail "invalid ref '$1': expected a release tag in the format vX.Y.Z (for example v0.8.2), or no --ref for the latest release"
}

CHECK=0 REF="" REPO="" SUMMARY="" DRY=""
while [ $# -gt 0 ]; do
  case $1 in
    --check) CHECK=1 ;;
    --ref) [ $# -ge 2 ] || fail "--ref needs a value (a release tag vX.Y.Z)"; REF=$2; shift ;;
    --repo) REPO=$2; shift ;;
    --summary) SUMMARY=$2; shift ;;
    --dry-run) DRY=--dry-run ;;
    -h|--help) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
  shift
done
[ -z "$REF" ] || check_ref "$REF"

cd "$(git rev-parse --show-toplevel)"
MANIFEST=.factory/manifest.tsv
[ -f "$MANIFEST" ] || fail "no $MANIFEST: the factory was not installed by its installer"
CURRENT=$(sed -n 's/^# version //p' "$MANIFEST" | head -1)
# The repository the factory came from: --repo, the manifest's "# repo" line, or the URL of its "# source" line
# (manifests of 0.1.0 have only that).
[ -n "$REPO" ] || REPO=$(sed -n 's/^# repo //p' "$MANIFEST" | head -1)
[ -n "$REPO" ] || REPO=$(sed -n 's|^# source \(https://[^@]*\)@.*|\1|p' "$MANIFEST" | head -1)
[ -n "$REPO" ] || REPO=${FACTORY_REPO_URL:-}
[ -n "$REPO" ] || fail "the manifest does not say where the factory comes from: pass --repo https://github.com/<owner>/<repo>"
REPO=${REPO%/}; REPO=${REPO%.git}
SLUG=${REPO#https://github.com/}

latest_tag() {
  if command -v gh >/dev/null && gh api "repos/$SLUG/releases/latest" -q .tag_name 2>/dev/null; then return; fi
  curl -fsSL "https://api.github.com/repos/$SLUG/releases/latest" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -1
}
[ -n "$REF" ] || REF=$(latest_tag) || true
[ -n "$REF" ] || fail "no release found in $REPO"
check_ref "$REF"
WANT=${REF#v}

newer() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1)" = "$2" ]; } # newer <a> <b>: b > a
if [ "$CHECK" = 1 ]; then
  echo "installed ${CURRENT:-unknown}, latest release $REF ($REPO)"
  if newer "${CURRENT:-0}" "$WANT"; then echo "available $REF"; else echo "up-to-date $REF"; fi
  exit 0
fi

TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
asset="agent-factory-$REF.tar.gz"
curl -fsSL "$REPO/releases/download/$REF/$asset" -o "$TMP/$asset" || fail "could not download $asset from the release $REF of $REPO"
curl -fsSL "$REPO/releases/download/$REF/SHA256SUMS" -o "$TMP/SHA256SUMS" || fail "the release $REF has no SHA256SUMS"
listed=$(awk -v f="$asset" '$2 == f || $2 == "*" f {print $1}' "$TMP/SHA256SUMS")
got=$( (command -v sha256sum >/dev/null && sha256sum || shasum -a 256) <"$TMP/$asset" | cut -d' ' -f1)
[ -n "$listed" ] && [ "$got" = "$listed" ] || fail "checksum mismatch for $asset (SHA256SUMS: ${listed:-none}, downloaded: $got)"
mkdir "$TMP/src"; tar -xzf "$TMP/$asset" -C "$TMP/src" --strip-components=1
[ -x "$TMP/src/install.sh" ] || fail "$asset has no install.sh"

echo "updating the agent factory from ${CURRENT:-unknown} to $REF ($REPO)"
"$TMP/src/install.sh" --target . --from "$TMP/src" --repo "$REPO" --ref "$REF" $DRY | tee "$TMP/report.txt"

# Release notes: the changelog sections of the versions after the installed one, up to the new one.
notes() {
  awk -v from="${CURRENT:-0}" -v to="$WANT" '
    function newer(a, b,   x, y, i, n) { n = split(a, x, "."); split(b, y, ".")
      for (i = 1; i <= 3; i++) { if ((y[i] + 0) > (x[i] + 0)) return 1; if ((y[i] + 0) < (x[i] + 0)) return 0 } return 0 }
    /^## [0-9]+\.[0-9]+\.[0-9]+/ { v = $2; on = newer(from, v) && !newer(to, v) }
    on' "$TMP/src/CHANGELOG.md" 2>/dev/null
}
printf '\n'; notes

if [ -n "$SUMMARY" ]; then
  {
    printf 'Updates the agent factory from **%s** to **%s** (%s), with `factory update`.\n\n' "${CURRENT:-unknown}" "$REF" "$REPO"
    printf '## Release notes\n\n'
    notes | sed 's/^## /### /; s/^### Upgrade notes/#### Upgrade notes/; s/^### Optional notes/#### Optional notes/'
    printf '\n## What the installer did\n\n```\n'; grep -vE '^ *unchanged ' "$TMP/report.txt"; printf '```\n\n'
    pending=$(git ls-files -o --exclude-standard | grep '\.factory-new$' || true)
    if [ -n "$pending" ]; then
      printf '## To merge by hand\n\nThese files were edited in this repository and changed upstream in ways that conflict. Each one is kept as it was; the merge, with conflict markers, is beside it. Resolve it into the file and delete the `.factory-new`:\n\n'
      sed 's/^/- `/; s/$/`/' <<<"$pending"; printf '\n'
    fi
    printf 'This pull request changes `.factory/` and possibly `.github/workflows/`: review it, let the checks run, and merge it. With the repository variable `FACTORY_UPDATES=auto`, the factory merges it itself once the checks pass, unless files are left to merge by hand or a release has upgrade notes. Changes in flight resume with the new version.\n'
  } >"$SUMMARY"
fi
