#!/usr/bin/env bash
# PROBE ONLY (.github/workflows/prebuilt-probe.yml): one row of the run's summary, appended to a job's outcome file.
#
#   record.sh <outcome.tsv> <probe> <question> <step outcome> <evidence-file>
#
# <step outcome> is a step's `outcome` (success, failure, skipped, cancelled), so a step that ran with
# continue-on-error still reports its failure. The evidence is the last non-empty line of <evidence-file>, the line
# the step wrote to prove its answer. Tabs and `|` are replaced: the summary is a Markdown table.
set -uo pipefail
[ $# -eq 5 ] || { echo "usage: record.sh <outcome.tsv> <probe> <question> <step outcome> <evidence-file>" >&2; exit 2; }
case "$4" in
  success) result=PASS ;;
  failure) result=FAIL ;;
  skipped) result="NOT RUN" ;;
  cancelled) result=CANCELLED ;;
  *) result="$4" ;;
esac
evidence="(no evidence written)"
if [ -s "$5" ]; then
  evidence=$(grep -v '^[[:space:]]*$' "$5" | tail -n 1 | tr '\t|\r' '  ' | cut -c1-500)
fi
mkdir -p "$(dirname "$1")"
printf '%s\t%s\t%s\t%s\n' "$(tr '\t|' '  ' <<< "$2")" "$(tr '\t|' '  ' <<< "$3")" "$result" "$evidence" >> "$1"
echo "$2 | $result | $evidence"
