#!/usr/bin/env bash
# What a release tag is: the one place the release workflow (.github/workflows/release.yml) decides it.
#
#   release-tag.sh <tag>     prints `stable` for v<major>.<minor>.<patch> and `candidate` for the same with a SemVer
#                            pre-release part (v0.3.0-rc.1); any other tag is refused (a message, exit 1)
#   release-tag.sh --stable  reads tags, one per line, and prints the stable ones in their order
#
# The versions are those scripts/publish.sh accepts, with the `v` it tags them with: SEMVER_RE below is its line's
# pattern, the same text (X.Y.Z, optionally -<pre-release>; no build metadata) - tools/test-release-tag.sh fails when
# the two differ. A stable tag's GitHub release is made public by the workflow's `publish` job; a candidate's stays a
# DRAFT (nothing public, the crates attached to the draft), so a release can be tried end to end before one is made
# public. Tested by tools/test-release-tag.sh.
set -euo pipefail
SEMVER_RE='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$'
# a release tag: `v` and a version; stable without a pre-release part
kind() {
  local v=${1#v}
  if [ "$1" = "v$v" ] && [[ "$v" =~ $SEMVER_RE ]]; then
    if [[ "$v" == *-* ]]; then echo candidate; else echo stable; fi
  fi
}
[ $# -eq 1 ] || { echo "usage: release-tag.sh <tag> | --stable" >&2; exit 2; }
if [ "$1" = --stable ]; then
  while IFS= read -r tag; do if [ "$(kind "$tag")" = stable ]; then echo "$tag"; fi; done
  exit 0
fi
k=$(kind "$1")
if [ -n "$k" ]; then
  echo "$k"
else
  echo "release-tag: '$1' is not a release tag (v<major>.<minor>.<patch>, optionally -<pre-release>)" >&2
  exit 1
fi
