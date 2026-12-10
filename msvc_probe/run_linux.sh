#!/usr/bin/env bash
# The toy on Linux, as the Windows workflow runs it on MSVC: toy.cr compiled with -Dwithout_main --cross-compile into
# one object, archived as libtoy.a, the printed link line kept as toy.link, then the Rust `main` built against both
# (cargo) and run twice: called from the main thread, and from a thread Rust spawned (`--thread`).
# Then, for the record, the line the compiler prints for the same file cross-compiled to x86_64-pc-windows-msvc,
# without and with --static (only the object is made; nothing is linked): the libraries Crystal names on MSVC.
#
#   msvc_probe/run_linux.sh            output under target/msvc_probe/ of the repository
#
# Uses `crystal` and `cargo` on PATH; wrap it in a memory cap where the machine asks for one. Exit 0 = both runs
# printed TOY PASS.
set -euo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
out="$repo/target/msvc_probe"
mkdir -p "$out/lib" "$out/msvc"
cd "$out/lib"

echo "== crystal: $(crystal --version | head -1)"
crystal build "$repo/msvc_probe/toy.cr" -Dwithout_main --cross-compile -o toy > build.log 2>&1 || { cat build.log; exit 1; }
cat build.log
grep -E '^cc ' build.log > toy.link
rm -f libtoy.a && ar rcs libtoy.a toy.o && rm toy.o
echo "== toy.link: $(cat toy.link)"

echo "== cargo build"
TOY_LIB_DIR="$out/lib" CARGO_TARGET_DIR="$out/cargo" cargo build --manifest-path "$repo/msvc_probe/toy/Cargo.toml" \
  > "$out/cargo.log" 2>&1 || { cat "$out/cargo.log"; exit 1; }
grep 'toy link' "$out/cargo.log"
status=0
for arg in "" --thread; do
  echo "== run ${arg:-(main thread)}"
  "$out/cargo/debug/toy" $arg || status=1
done

cd "$out/msvc"
for flag in "" --static; do
  echo "== the MSVC line, cross-compiled ${flag:-without --static}"
  crystal build "$repo/msvc_probe/toy.cr" -Dwithout_main --cross-compile --target x86_64-pc-windows-msvc $flag -o toy \
    > build.log 2>&1 || { cat build.log; exit 1; }
  grep -F '/link' build.log
done
exit $status
