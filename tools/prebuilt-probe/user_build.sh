#!/usr/bin/env bash
# PROBE ONLY (.github/workflows/prebuilt-probe.yml): builds and runs the program make_toy.sh made, as its user would.
#
#   user_build.sh <work-dir> <arm> <evidence-file>
#
# The environment is the arm's: CRYMBLEUI_LIB_DIR (the engine's directory), PHASE0_LINK_DESC (the link description;
# unset: the crate's own link), RUSTFLAGS only when the arm sets it - an exported RUSTFLAGS, even an empty one, would
# override the rustflags of a project's .cargo/config.toml, which the Windows arm is about.
# It builds the program's headless test (its own target directory per arm), runs it, then runs a COPY of the binary
# from another directory (no build tree beside it, no loader path), and for an ELF binary reads what it needs from the
# system: NEEDED, the linker that made it, the newest glibc/libstdc++ versions it binds. One line per finding goes to
# the evidence file, the verdict line last. The test count expected is the test file's own number of #[test].
# Exit 0 only when both runs pass every test and (ELF) no bundled library is needed at run time; the arm `bfd` (GNU ld)
# also fails when the binary's .comment names LLD: then the arm did not test GNU ld at all.
set -euo pipefail
[ $# -eq 3 ] || { echo "usage: user_build.sh <work-dir> <arm> <evidence-file>" >&2; exit 2; }
work=$1 arm=$2 ev=$3
mkdir -p "$(dirname "$ev")"
note() { echo "$*"; echo "$*" >> "$ev"; }
cd "$work/app"
expected=$(grep -c '#\[test\]' tests/headless.rs)
target=$work/target-$arm
echo "== arm $arm: RUSTFLAGS=${RUSTFLAGS-<unset>} CRYMBLEUI_LIB_DIR=${CRYMBLEUI_LIB_DIR-<unset>} PHASE0_LINK_DESC=${PHASE0_LINK_DESC-<unset>}"
cargo --version
rustc --version

# the build; on failure its first error and the most frequent undefined symbols (the linker's verdict) are the evidence
log=$work/$arm.cargo.log
if ! cargo test --test headless --no-run --target-dir "$target" > "$log" 2>&1; then
  cat "$log"
  undefined=$(grep -oE 'undefined (reference|symbol)[^,]*' "$log" | sort | uniq -c | sort -rn | head -n 4 | tr -s ' \n' ' ' || true)
  note "$arm: BUILD FAILED: $(grep -m1 -E '^error' "$log" || echo 'no error line') ${undefined}"
  exit 1
fi
cat "$log"
# the binary's path, from cargo's own record (a JSON line; the build is done, nothing is rebuilt)
exe=$(cargo test --test headless --no-run --target-dir "$target" --message-format=json 2>/dev/null |
  grep -o '"executable":"[^"]*"' | grep -E 'headless-[0-9a-f]+(\.exe)?"$' | tail -n 1 |
  sed -e 's/^"executable":"//' -e 's/"$//' -e 's/\\\\/\\/g' || true)
[ -n "$exe" ] || { note "$arm: the build named no headless test binary"; exit 1; }
if command -v cygpath > /dev/null; then exe=$(cygpath -u "$exe"); fi
echo "$exe" > "$work/$arm.exe-path"
note "$arm: built $exe"

# a run: the test binary's last `test result:` line, and the number passed
run() {
  local out status=0
  out=$("$@" 2>&1) || status=$?
  echo "$out" | tail -n 40
  result=$(grep 'test result:' <<< "$out" | tail -n 1 || true)
  passed=$(sed -nE 's/.* ([0-9]+) passed.*/\1/p' <<< "$result")
  [ "$status" = 0 ] && [ "${passed:-0}" = "$expected" ]
}
ok=1
run "$exe" || ok=0
first="${passed:-0}/$expected passed"
elsewhere=$work/elsewhere-$arm
rm -rf "$elsewhere" && mkdir -p "$elsewhere"
cp "$exe" "$elsewhere/"
copy=$elsewhere/$(basename "$exe")
cd "$elsewhere"
run env -u LD_LIBRARY_PATH "$copy" || ok=0
second="${passed:-0}/$expected passed"
cd "$work/app"
note "$arm: run in place: ${first}; the copy in another directory: ${second}"

facts=""
if [ "$(head -c 4 "$exe" | od -An -c | tr -d ' ')" = '177ELF' ]; then
  needed=$(objdump -p "$exe" | awk '/NEEDED/ { print $2 }' | tr '\n' ' ' || true)
  linker=$(readelf -p .comment "$exe" 2> /dev/null | grep -oE 'Linker: LLD [0-9.]+' | head -n 1 || true)
  newest=$(objdump -T "$exe" | grep -oE '(GLIBC|GLIBCXX|CXXABI)_[0-9.]+' | sort -u |
    awk -F_ '{ v[$1] = v[$1] " " $2 } END { for (f in v) print f, v[f] }' |
    while read -r fam vers; do echo "${fam}_$(tr ' ' '\n' <<< "$vers" | sort -V | tail -n 1)"; done | sort | tr '\n' ' ' || true)
  runpath=$(readelf -d "$exe" | grep -oE '(RPATH|RUNPATH).*' | tr -s ' ' || true)
  newest=${newest% }
  # what the engine bundles: CSFML, SFML, the collector, pcre2 (libgcc_s is the compiler's own runtime, not gc)
  bundled=$(tr ' ' '\n' <<< "$needed" | grep -E '^(libc?sfml-|libgc\.|libpcre2-)' | tr '\n' ' ' || true)
  note "$arm: NEEDED: $needed"
  note "$arm: linker: ${linker:-GNU ld (no LLD in .comment)}; newest versions bound: $newest; ${runpath:-no RPATH/RUNPATH}"
  if [ -n "$bundled" ]; then note "$arm: a bundled library is needed at run time: $bundled"; ok=0; fi
  if [ "$arm" = bfd ] && [ -n "$linker" ]; then note "$arm: the GNU ld arm was linked by $linker, not GNU ld"; ok=0; fi
  facts="; NEEDED $needed; ${linker:-GNU ld}; binds $newest"
fi
if [ "$ok" = 1 ]; then
  note "$arm: PASS: $first, the copy too${facts}"
else
  note "$arm: FAIL: in place ${first}; copy: ${second}${facts}"
  exit 1
fi
