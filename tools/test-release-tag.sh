#!/usr/bin/env bash
# Plays tools/release-tag.sh: which tag is a stable release, which a release candidate, which none; and the filter the
# publish job reads the newest stable release with. Run by hand: `bash tools/test-release-tag.sh`; last line
# `release-tag: N ok, 0 failed`, exit 0 only then.
set -u
script="${RELEASE_TAG:-$(cd "$(dirname "$0")" && pwd)/release-tag.sh}"
ok=0 failed=0
want() { # <expected output, or "refused"> <tag>
  local got
  if got=$(bash "$script" "$2" 2> /dev/null); then :; else got=refused; fi
  if [ "$got" = "$1" ]; then ok=$((ok + 1)); echo "ok   $2 -> $got"; else failed=$((failed + 1)); echo "FAIL $2 -> $got (want $1)"; fi
}
want stable v0.2.1
want stable v1.0.0
want stable v10.20.30
want candidate v0.3.0-rc.1
want candidate v0.3.0-rc1
want candidate v1.0.0-alpha
want candidate v1.0.0-0.3.7
want refused v1.0
want refused v1
want refused 0.3.0
want refused v0.3.0-
want refused v0.3.0+build.1
want refused v0.3.0-rc.1+build
want refused "v0.3.0 rc"
want refused vX.Y.Z
want refused ""

# the filter: stable tags only, in their input order
got=$(printf '%s\n' v0.1.0 v0.2.0-rc.1 v0.2.0 junk v1.0 v0.10.0 | bash "$script" --stable | tr '\n' ' ')
if [ "$got" = "v0.1.0 v0.2.0 v0.10.0 " ]; then ok=$((ok + 1)); echo "ok   --stable -> $got"; else
  failed=$((failed + 1)); echo "FAIL --stable -> $got"; fi
# a usage error is not a verdict
if bash "$script" > /dev/null 2>&1; then failed=$((failed + 1)); echo "FAIL no argument accepted"; else ok=$((ok + 1)); echo "ok   no argument refused"; fi
# one rule: SEMVER_RE of release-tag.sh is the pattern text of scripts/publish.sh's (scripts/ is not in the public
# tree: there nothing is compared)
pattern() { sed -n "s/^SEMVER_RE='\([^']*\)'.*/\1/p" "$1"; }
publish="$(cd "$(dirname "$0")/.." && pwd)/scripts/publish.sh"
if [ -f "$publish" ]; then
  mine=$(pattern "$script") theirs=$(pattern "$publish")
  if [ -n "$mine" ] && [ "$(grep -c . <<< "$mine")" = 1 ] && [ "$mine" = "$theirs" ]; then
    ok=$((ok + 1)); echo "ok   SEMVER_RE is scripts/publish.sh's: $mine"
  else
    failed=$((failed + 1)); echo "FAIL SEMVER_RE drifted: release-tag.sh '$mine', scripts/publish.sh '$theirs' - one pattern, both files"
  fi
else
  echo "note no scripts/publish.sh in this tree: SEMVER_RE not compared"
fi
echo "release-tag: $ok ok, $failed failed"
[ "$failed" = 0 ]
