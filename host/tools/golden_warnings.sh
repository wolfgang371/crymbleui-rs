#!/bin/sh
# golden_warnings.sh <port> <log>: fails, naming each, on a contract warning crymbleui logged (a line
# `[..._CONTRACT] ..` of <log>, the original's standard error while its goldens were made) that golden_warnings.txt
# does not list for <port>
awk -v port="$1" -F'|' '
  FNR == NR { if ($0 !~ /^#/ && NF >= 3 && $1 == port) frag[++n] = $2; next }
  /^\[[A-Z_]*CONTRACT\]/ {
    ok = 0
    for (i = 1; i <= n; i++) if (index($0, frag[i])) ok = 1
    if (!ok) { print port ": a contract warning golden_warnings.txt does not list: " $0; bad = 1 }
  }
  END { exit bad }' "$(dirname "$0")/golden_warnings.txt" "$2"
