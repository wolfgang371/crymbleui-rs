#!/usr/bin/env bash
# Plays the engine crates' build scripts (rust/crymbleui-engine-*/build.rs): a PACKAGE of an engine crate whose
# engine/ holds no complete set must not build - `cargo package` and `cargo publish` verify by building the package,
# so neither ships an empty engine crate -, while the repository's engine crate, engine/ empty, builds. Per engine
# crate: the checkout builds with engine/ empty; `cargo package` refuses engine/ empty and a set whose description
# names a missing archive, each with the build script's message; it packages a complete made-up set (empty files in
# place of the archives: the engine crate links nothing itself). On a copy of rust/ (this working tree's files, every
# engine/ emptied) in a scratch directory; cargo offline, nothing else.
#
#   test-engine-guard.sh [<scratch-dir>]   (default: target/engine-guard-test, beside the repository's other test output)
#
# Last line `engine-guard test: N ok, 0 failed`, exit 0 only then.
set -u
repo=$(cd "$(dirname "$0")/.." && pwd)
base=${1:-$repo/target/engine-guard-test}
ok=0 failed=0
check() { # <what> <command...>
  local what=$1; shift
  if "$@"; then ok=$((ok + 1)); echo "ok   $what"; else failed=$((failed + 1)); echo "FAIL $what"; fi
}
rm -rf "$base" && mkdir -p "$base" && base=$(cd "$base" && pwd)
tar -C "$repo" --exclude=rust/target --exclude='rust/crymbleui-engine-*/engine/*' -cf - rust | tar -xf - -C "$base"
ws=$base/rust

# <crate> <case>: `cargo package` of the crate alone, its own target directory per case (no build script output
# carried over); the log in $base/<crate>.<case>.log
package() {
  (cd "$ws" && cargo package -p "$1" --offline --allow-dirty --target-dir "$base/target-$2") > "$base/$1.$2.log" 2>&1
}
has() { grep -qF -- "$2" "$base/$1"; }

for target in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc; do
  crate=crymbleui-engine-$target
  engine=$ws/$crate/engine
  case $target in *-windows-msvc) library=crymbleui.lib archive=gc.lib ;; *) library=libcrymbleui.a archive=libgc.a ;; esac
  rm -rf "$engine" && mkdir -p "$engine"

  if (cd "$ws" && cargo build -p "$crate" --offline --target-dir "$base/target-checkout") > "$base/$crate.checkout.log" 2>&1
  then got=0; else got=1; fi
  check "$crate: the checkout builds with engine/ empty" [ "$got" = 0 ]

  if package "$crate" empty; then got=0; else got=1; fi
  check "$crate: a package with engine/ empty is refused" [ "$got" = 1 ]
  check "$crate: ... by the build script, naming the description" has "$crate.empty.log" "engine/ holds no complete engine set (no $library; no libcrymbleui.vocab; no link-description.txt)"

  printf '# made up\nstatic %s\nsystem kernel32.lib\n' "$archive" > "$engine/link-description.txt"
  : > "$engine/$library"
  : > "$engine/libcrymbleui.vocab"
  if package "$crate" partial; then got=0; else got=1; fi
  check "$crate: a package whose description names a missing archive is refused" [ "$got" = 1 ]
  check "$crate: ... naming the archive and its line" has "$crate.partial.log" "engine/ holds no complete engine set (no $archive, link-description.txt line 2)"

  : > "$engine/$archive"
  if package "$crate" complete; then got=0; else got=1; fi
  check "$crate: a package with a complete set packages and verifies" [ "$got" = 0 ]
  rm -rf "$engine" && mkdir -p "$engine"
done

# the two build scripts are one, but for the engine library's name
d=$(diff "$ws"/crymbleui-engine-x86_64-unknown-linux-gnu/build.rs "$ws"/crymbleui-engine-x86_64-pc-windows-msvc/build.rs |
  grep '^[<>]' | tr '\n' '|')
check "the two build scripts differ only in the library's name" \
  [ "$d" = '< const LIBRARY: &str = "libcrymbleui.a";|> const LIBRARY: &str = "crymbleui.lib";|' ]

[ "$failed" = 0 ] || echo "logs: $base"
echo "engine-guard test: $ok ok, $failed failed"
[ "$failed" = 0 ]
