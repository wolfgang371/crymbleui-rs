#!/usr/bin/env bash
# PROBE ONLY (.github/workflows/prebuilt-probe.yml): the run's one page - every row the jobs recorded (record.sh), in
# the order of the probes, then a row for each job, or matrix leg, that recorded nothing (it failed before its record
# step, or never ran), with the job's result; then each job's overall result (NEEDS: `needs.<job>.result`).
#
#   NEEDS='<toJSON(needs)>' IMAGES='<the images input>' INPUTS='<toJSON(inputs)>' summary.sh <outcome-dir>
#
# Markdown on standard output. Exit 1 when any row is FAIL, a record is missing, a job that did not succeed shows a
# NOT RUN row (a setup step without a row of its own failed: the job's NOT RUN rows are then all it says), or any job
# did not succeed: the run's last job is then red too.
set -uo pipefail
dir=$1
echo "## Prebuilt engine, phase 0: the probes run on GitHub"
echo
echo "Can the engine ship as files a user's cargo links, with nothing else installed? Inputs of this run:"
echo
echo '```'
jq -r 'to_entries[] | "\(.key) = \(.value)"' <<< "${INPUTS:-"{}"}" 2> /dev/null || echo "${INPUTS:-}"
echo '```'
echo
echo "| probe | question | result | the line that proves it |"
echo "|---|---|---|---|"
bad=0
# each job's result by its id, the jobs in NEEDS's order
declare -A job_result
jobs=()
while IFS=$'\t' read -r job result; do
  [ -n "$job" ] && { jobs+=("$job"); job_result[$job]=$result; }
done < <(jq -r 'to_entries[] | "\(.key)\t\(.value.result)"' <<< "${NEEDS:-"{}"}")
rows=$(ls -1 "$dir"/*.tsv 2> /dev/null | sort)
for f in $rows; do
  # the file's job: <job>.tsv, or c-distros-<image>.tsv for a leg of the matrix job
  job=$(basename "$f" .tsv)
  case "$job" in c-distros-*) job=c-distros ;; esac
  jr=${job_result[$job]:-unknown}
  while IFS=$'\t' read -r probe question result evidence; do
    evidence=${evidence//\`/\'}
    if [ "$result" = "NOT RUN" ] && [ "$jr" != success ]; then
      result="NOT RUN (job $jr)"
      bad=1
    fi
    echo "| $probe | $question | **$result** | \`$evidence\` |"
    [ "$result" = FAIL ] && bad=1
  done < "$f"
done
# who recorded nothing: each job by its id, the matrix job by each of its images
for job in "${jobs[@]}"; do
  result=${job_result[$job]}
  if [ "$job" = c-distros ]; then
    for image in $(jq -r '.[]' <<< "${IMAGES:-[]}"); do
      slug=${image//[\/:]/-}
      [ -s "$dir/c-distros-$slug.tsv" ] && continue
      echo "| 0c $image | the job's leg | **NO RECORD** | job result: $result |"
      bad=1
    done
  elif [ ! -s "$dir/$job.tsv" ]; then
    echo "| $job | the whole job | **NO RECORD** | job result: $result |"
    bad=1
  fi
done
echo
echo "| job | result |"
echo "|---|---|"
for job in "${jobs[@]}"; do
  echo "| $job | **${job_result[$job]}** |"
  [ "${job_result[$job]}" = success ] || bad=1
done
echo
echo "PASS = the step's answer is yes; FAIL = no, or the step broke (the evidence says which); NOT RUN = a step it"
echo "depends on failed (bad when its job did not succeed). The logs and the artefacts of each job hold the rest."
exit $bad
