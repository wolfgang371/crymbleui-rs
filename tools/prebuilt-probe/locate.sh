#!/usr/bin/env bash
# PROBE ONLY (.github/workflows/prebuilt-probe.yml): where a downloaded artefact put a file.
#
#   locate.sh <download-dir> <file-name>
#
# An artefact keeps its files' paths relative to the uploaded paths' common directory, so a consumer does not trust
# one layout: it looks the file up by name. Prints the one path found; when there is none, or more than one, says so
# on standard error with everything that was downloaded, and exits 1.
set -uo pipefail
[ $# -eq 2 ] || { echo "usage: locate.sh <download-dir> <file-name>" >&2; exit 2; }
found=$(find "$1" -name "$2" -type f 2> /dev/null)
if [ -n "$found" ] && [ "$(grep -c . <<< "$found")" = 1 ]; then
  echo "$found"
  exit 0
fi
{
  echo "locate: $(grep -c . <<< "$found") files named $2 under $1 (one expected); what was downloaded there:"
  find "$1" 2> /dev/null | sed 's/^/  /' || true
  [ -d "$1" ] || echo "  ($1 does not exist)"
} >&2
exit 1
