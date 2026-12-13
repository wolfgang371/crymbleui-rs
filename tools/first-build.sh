#!/usr/bin/env bash
# A user's first build: a fresh `cargo new` program that adds crymbleui from the packaged `.crate` files alone - served
# from a local directory registry in place of crates.io, offline - builds, runs headless, and runs again as a copy in
# another directory. It needs cargo, a C compiler and the runtime libraries; it reads nothing of the repository but the
# crate's headless test, which becomes the program's test (public API only).
#
#   first-build.sh <crates-dir> <work-dir> [--crt-static | --expect-crt-stop | --gnu-ld]
#
# <crates-dir> holds the packaged crates (crymbleui-<v>.crate and its engines). <work-dir>/registry is made from them
# (tools/crate-files.sh registry). The program, <work-dir>/app-<arm>, gets `cargo add crymbleui@=<v>` and a
# .cargo/config.toml that replaces crates.io with that registry.
#   --crt-static       Windows: the program's .cargo/config.toml also holds the two lines the README asks for
#                      (`[target.x86_64-pc-windows-msvc]`, `rustflags = ["-C", "target-feature=+crt-static"]`)
#   --expect-crt-stop  Windows, without them: the build must stop in crymbleui's build script, naming those lines
#   --gnu-ld           Linux: the program is linked by GNU ld (`-fuse-ld=bfd` in its .cargo/config.toml), the linker
#                      the link description's order and `-bundle` exist for - rustc's default on x86_64 Linux is
#                      rust-lld since 1.90. The binary must not carry LLD's `Linker: LLD` mark in its .comment (the
#                      flag stood). The release runs this arm with the workspace's rust-version, the oldest Rust the
#                      crate claims.
# For an ELF program it reports what the binary needs from the system: NEEDED (no bundled library may be among
# them), the newest glibc/libstdc++ versions it binds, RPATH. Last line: `first-build: PASS ...` or `... FAIL ...`;
# exit 0 only on PASS.
set -euo pipefail
usage() { echo "usage: first-build.sh <crates-dir> <work-dir> [--crt-static | --expect-crt-stop | --gnu-ld]" >&2; exit 2; }
[ $# -ge 2 ] && [ $# -le 3 ] || usage
crates=$(cd "$1" && pwd) work=$2 mode=${3:-}
case "$mode" in "" ) arm=default ;; --crt-static) arm=crt-static ;; --expect-crt-stop) arm=without ;; --gnu-ld) arm=gnu-ld ;; *) usage ;; esac
repo=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$work" && work=$(cd "$work" && pwd)
fail() { echo "first-build: FAIL ($arm): $*"; exit 1; }
# a path native programs read on every system (Git's bash on Windows: D:/a/..., not /d/a/...)
native() { if command -v cygpath > /dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
cargo --version && rustc --version
echo "crystal: $(command -v crystal || echo 'not on PATH')"

# the registry (the same for every arm)
version=$(cd "$crates" && ls crymbleui-[0-9]*.crate 2> /dev/null | sed -n 's/^crymbleui-\(.*\)\.crate$/\1/p')
[ "$(grep -c . <<< "$version")" = 1 ] || fail "not exactly one crymbleui-<version>.crate in $crates: $(ls "$crates")"
reg=$work/registry
bash "$repo/tools/crate-files.sh" registry "$crates" "$reg"

# the program
app=$work/app-$arm
rm -rf "$app"
(cd "$work" && cargo new --vcs none --bin --name first_build "app-$arm")
mkdir -p "$app/.cargo" "$app/tests"
{
  printf '[source.crates-io]\nreplace-with = "release-candidate"\n\n[source.release-candidate]\ndirectory = "%s"\n' "$(native "$reg")"
  [ "$arm" != crt-static ] || printf '\n[target.x86_64-pc-windows-msvc]\nrustflags = ["-C", "target-feature=+crt-static"]\n'
  [ "$arm" != gnu-ld ] || printf '\n[target.x86_64-unknown-linux-gnu]\nrustflags = ["-C", "link-arg=-fuse-ld=bfd"]\n'
} > "$app/.cargo/config.toml"
cat "$app/.cargo/config.toml"
(cd "$app" && cargo add --offline "crymbleui@=$version")
cp "$repo/rust/crymbleui/tests/headless.rs" "$app/tests/headless.rs"
expected=$(grep -c '#\[test\]' "$app/tests/headless.rs")
log=$work/$arm.cargo.log
cd "$app"

if [ "$arm" = without ]; then
  if cargo test --offline --test headless --no-run > "$log" 2>&1; then cat "$log"; fail "built without the two lines"; fi
  cat "$log"
  grep -qF 'rustflags = ["-C", "target-feature=+crt-static"]' "$log" || fail "the build failed, but not naming the two lines"
  echo "first-build: PASS ($arm): the build stops in crymbleui's build script, naming the two lines: $(grep -m1 -oE 'crymbleui: [^:]*' "$log")"
  exit 0
fi

cargo test --offline --test headless --no-run > "$log" 2>&1 || { cat "$log"; fail "the build: $(grep -m1 -E '^error' "$log" || echo 'no error line')"; }
cat "$log"
grep -A1 -x 'name = "crymbleui"' Cargo.lock | grep -qx "version = \"$version\"" || fail "Cargo.lock does not name crymbleui $version"
exe=$(cargo test --offline --test headless --no-run --message-format=json 2> /dev/null |
  grep -o '"executable":"[^"]*"' | grep -E 'headless-[0-9a-f]+(\.exe)?"$' | tail -n 1 |
  sed -e 's/^"executable":"//' -e 's/"$//' -e 's/\\\\/\\/g' || true)
[ -n "$exe" ] || fail "cargo named no headless test binary"
if command -v cygpath > /dev/null; then exe=$(cygpath -u "$exe"); fi
echo "$exe" > "$work/$arm.exe-path"
echo "built: $exe"

# a run: the binary's last `test result:` line must count every test as passed
run() {
  local out status=0
  out=$("$@" 2>&1) || status=$?
  echo "$out" | tail -n 40
  passed=$(grep 'test result:' <<< "$out" | tail -n 1 | sed -nE 's/.* ([0-9]+) passed.*/\1/p')
  [ "$status" = 0 ] && [ "${passed:-0}" = "$expected" ]
}
ok=1
run "$exe" || ok=0
first="${passed:-0}/$expected passed"
elsewhere=$work/elsewhere-$arm
rm -rf "$elsewhere" && mkdir -p "$elsewhere"
cp "$exe" "$elsewhere/"
cd "$elsewhere"
run env -u LD_LIBRARY_PATH "./$(basename "$exe")" || ok=0
second="${passed:-0}/$expected passed"

facts=""
if [ "$(head -c 4 "$exe" | od -An -c | tr -d ' ')" = '177ELF' ]; then
  # without them a check below would pass unseen (the LLD mark, a bundled library)
  for tool in objdump readelf; do
    command -v "$tool" > /dev/null || fail "no $tool on PATH (binutils): it reads what the binary needs and which linker linked it"
  done
  needed=$(objdump -p "$exe" | awk '/NEEDED/ { print $2 }' | tr '\n' ' ')
  newest=$(objdump -T "$exe" | grep -oE '(GLIBC|GLIBCXX|CXXABI)_[0-9.]+' | sort -u |
    awk -F_ '{ v[$1] = v[$1] " " $2 } END { for (f in v) print f, v[f] }' |
    while read -r fam vers; do echo "${fam}_$(tr ' ' '\n' <<< "$vers" | sort -V | tail -n 1)"; done | sort | tr '\n' ' ')
  runpath=$(readelf -d "$exe" | grep -oE '(RPATH|RUNPATH).*' | tr -s ' ' || true)
  # what the engine bundles: CSFML, SFML, the collector, pcre2 (libgcc_s is the C compiler's runtime, not gc)
  # the linker: LLD marks what it links in .comment, GNU ld does not
  linker=$(readelf -p .comment "$exe" 2> /dev/null | grep -oE 'Linker: LLD[^]]*' | head -n 1 || true)
  linker=${linker:-no LLD mark (GNU ld)}
  bundled=$(tr ' ' '\n' <<< "$needed" | grep -E '^(libc?sfml-|libgc\.|libpcre2-|libcrymbleui)' | tr '\n' ' ' || true)
  echo "NEEDED: $needed"
  echo "newest versions bound: $newest; ${runpath:-no RPATH/RUNPATH}"
  echo "linker: $linker"
  if [ -n "$bundled" ]; then echo "a bundled library is needed at run time: $bundled"; ok=0; fi
  if [ "$arm" = gnu-ld ] && [[ "$linker" == Linker:* ]]; then echo "linked by LLD, not GNU ld: $linker"; ok=0; fi
  facts="; NEEDED $needed; binds ${newest% }; $linker"
fi
[ "$ok" = 1 ] || fail "in place ${first}; the copy ${second}${facts}"
echo "first-build: PASS ($arm): crymbleui $version from the packaged crates, offline; ${first}, the copy in another directory ${second}${facts}"
