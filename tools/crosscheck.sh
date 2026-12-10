#!/usr/bin/env bash
# THE CROSS-CHECK: proves that the Rust half and the Crystal half meet, with no boundary code between them.
#
#   tools/crosscheck.sh            (from anywhere; exit 0 when both halves agree)
#
# 1. Rust: `cargo test -p crymbleui --lib crosscheck -- --ignored` runs rust/crymbleui/src/tests/crosscheck.rs, which
#    writes each case's builds (the todo app, `kinds`, `variants`) and the events Rust expects
#    between them to target/crosscheck/<case>.steps.
# 2. Crystal: host/spec/crosscheck/crosscheck_spec.cr, built as a debug binary into target/crosscheck/, checks that
#    rust/crymbleui/vocab.txt is the dump the host derives, replays every build into crymbleui's real builders,
#    compares pixels and drawn text with the same UI written in the DSL (host/spec/twins/), plays the same acts on
#    both, and checks that crymbleui fires exactly the slots and payloads Rust expects and that each rebuild Rust made
#    after them replays whole.
# Needs: cargo on PATH (or ~/.cargo/bin), crystal, host/ set up (lib/, shard.override.yml), > 8 GB MemAvailable for
# the one Crystal compile.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out=$root/target/crosscheck
rm -rf "$out"
mkdir -p "$out"
export PATH=$HOME/.cargo/bin:$PATH
(cd "$root/rust" && CRYMBLEUI_CROSSCHECK_DIR=$out cargo test -q -p crymbleui --lib crosscheck -- --ignored) > "$out/rust.log" 2>&1 ||
  { echo "crosscheck: the Rust half failed (target/crosscheck/rust.log)"; tail -n 30 "$out/rust.log"; exit 1; }
cd "$root/host"
# shellcheck disable=SC1091
source lib/crymble-ui/setup.sh > /dev/null
crystal build spec/crosscheck/crosscheck_spec.cr -o "$out/crosscheck_spec" > "$out/build.log" 2>&1 ||
  { echo "crosscheck: the Crystal half does not compile (target/crosscheck/build.log)"; tail -n 30 "$out/build.log"; exit 1; }
if CRYMBLEUI_CROSSCHECK_DIR=$out "$out/crosscheck_spec" > "$out/crystal.log" 2>&1; then
  grep -E "examples" "$out/crystal.log"
  echo "crosscheck: the halves meet"
else
  echo "crosscheck: the Crystal half failed (target/crosscheck/crystal.log)"
  grep -E "^ +[0-9]+\)|Expected|got|examples|Error|fired|differ|drawn" "$out/crystal.log" | head -n 40
  exit 1
fi
