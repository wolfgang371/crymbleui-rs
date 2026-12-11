#!/usr/bin/env bash
# A LOCAL developer tool: the showcase as ONE self-contained Windows executable (x86_64-pc-windows-msvc), built on
# Linux, to test the Windows build here (under Wine) without a Windows machine. What it builds is for testing, not for
# publishing: it links against Microsoft's SDK and C runtime as xwin fetches them, and the release builds its Windows
# download on a Windows machine with Microsoft's own tools instead (.github/workflows/release.yml).
#
# The host library is compiled by Crystal for the MSVC target (tools/compile.sh, as on every system), archived with
# llvm-lib, and the Rust program linked by LLVM's lld-link against the Windows SDK and the MSVC C runtime, the runtime
# libraries of Crystal's official Windows package and crymbleui's vendored static SFML/CSFML. Everything is linked
# statically, the C runtime too (Crystal `--static`, Rust `+crt-static`): the executable needs only the DLLs every
# Windows has. The showcase is a program of the Windows GUI subsystem (no console window; ports/src/bin/showcase.rs).
#
#   XWIN_ACCEPT_LICENSE=true tools/win-cross-build.sh <deps-dir> [release|debug]
#
# <deps-dir> receives what is downloaded (outside the repository; about 2 GB with xwin's cache, which may be removed
# afterwards): xwin, the SDK and C runtime (`xwin/`), Crystal's Windows package (`crystal-win/`). Setting
# XWIN_ACCEPT_LICENSE=true accepts Microsoft's licence for the SDK and C runtime files xwin downloads; they are for
# building here and must not be committed or redistributed. Every step is skipped when its result is there already.
#
# Writes host/bin/<profile>-msvc/ (crymbleui.lib, libcrymbleui.link, libcrymbleui.vocab: what rust/crymbleui/build.rs
# reads for an MSVC target) and, for release, rust/target/x86_64-pc-windows-msvc/release/showcase.exe. With `debug`
# only the library: `cargo test --target x86_64-pc-windows-msvc` with the environment printed at the end.
#
# Needs: curl, tar, unzip, sha256sum, lld-link, llvm-lib, llvm-objdump, wine (runs the vocabulary dump, built for
# Windows, so the handshake compares the Windows library's own vocabulary), crystal 1.22.2 (the version whose Windows
# package is fetched), shards, cargo and rustup. host/ set up as the README says (`shards install`: host/lib/crymble-ui).
set -euo pipefail

XWIN_VERSION=0.10.0
XWIN_SHA256=d870eb4b2f390878af6da1ccd3cf321d22fcb72720984853b4be732ae597fc88
CRYSTAL_VERSION=1.22.2
CRYSTAL_ZIP=crystal-$CRYSTAL_VERSION-windows-x86_64-msvc-unsupported.zip
CRYSTAL_SHA256=0d9d7202d3fd3f95712a6137d0e5f3c866408ef65339acbb3d6c3a9dc2623fd1
TARGET=x86_64-pc-windows-msvc

die() { echo "win-cross-build: $*" >&2; exit 1; }
[ $# -ge 1 ] || die "usage: XWIN_ACCEPT_LICENSE=true $0 <deps-dir> [release|debug]"
[ "${XWIN_ACCEPT_LICENSE:-}" = true ] ||
  die "set XWIN_ACCEPT_LICENSE=true to accept Microsoft's licence for the Windows SDK and C runtime xwin downloads"
deps="$(mkdir -p "$1" && cd "$1" && pwd)"
profile="${2:-release}"
case "$profile" in release) mode=--release ;; debug) mode= ;; *) die "the profile is release or debug, not $profile" ;; esac
repo="$(cd "$(dirname "$0")/.." && pwd)"
case "$deps/" in "$repo"/*) die "<deps-dir> must lie outside the repository (nothing downloaded may be committed)" ;; esac
for c in curl tar unzip sha256sum lld-link llvm-lib llvm-objdump wine crystal shards cargo rustup; do
  command -v "$c" > /dev/null || die "$c is not on PATH"
done
crystal --version | head -1 | grep -qF "Crystal $CRYSTAL_VERSION " ||
  die "crystal is not $CRYSTAL_VERSION (its runtime libraries must be the downloaded package's): $(crystal --version | head -1)"
cui="$repo/host/lib/crymble-ui"
[ -d "$cui/locallib/sfml3/lib/win32" ] || die "no crymbleui with its Windows SFML libraries in host/lib: set up host/ first"
cui="$(cd "$cui" && pwd -P)"

fetch() { # <url> <file> <sha256>
  [ -f "$deps/dl/$2" ] || { mkdir -p "$deps/dl" && curl -fsSL -o "$deps/dl/$2.part" "$1" && mv "$deps/dl/$2.part" "$deps/dl/$2"; }
  echo "$3  $deps/dl/$2" | sha256sum -c --quiet - || die "$2: not the expected sha256 $3"
}

echo "== 1. downloads into $deps"
fetch "https://github.com/Jake-Shadle/xwin/releases/download/$XWIN_VERSION/xwin-$XWIN_VERSION-x86_64-unknown-linux-musl.tar.gz" \
  "xwin-$XWIN_VERSION.tar.gz" "$XWIN_SHA256"
[ -x "$deps/xwin-bin/xwin" ] ||
  { mkdir -p "$deps/xwin-bin" && tar -xzf "$deps/dl/xwin-$XWIN_VERSION.tar.gz" -C "$deps/xwin-bin" --strip-components=1; }
# the SDK and the C runtime; splat writes each library under its case variants too (`kernel32.lib`, `KERNEL32.lib`)
[ -d "$deps/xwin/crt/lib/x86_64" ] ||
  "$deps/xwin-bin/xwin" --cache-dir "$deps/xwin-cache" --arch x86_64 splat --output "$deps/xwin"
fetch "https://github.com/crystal-lang/crystal/releases/download/$CRYSTAL_VERSION/$CRYSTAL_ZIP" "$CRYSTAL_ZIP" "$CRYSTAL_SHA256"
[ -f "$deps/crystal-win/lib/gc.lib" ] || unzip -q -o "$deps/dl/$CRYSTAL_ZIP" 'lib/*' -d "$deps/crystal-win"
rustup target add "$TARGET" > /dev/null
x="$deps/xwin"
# the linker's search path, as a Windows developer prompt sets it (lld-link reads LIB)
export LIB="$x/crt/lib/x86_64;$x/sdk/lib/um/x86_64;$x/sdk/lib/ucrt/x86_64"

echo "== 2. the host library for $TARGET ($profile, --static)"
out="$repo/host/bin/$profile-msvc"
work="$repo/target/win-cross/$profile"
mkdir -p "$out" "$work"
cross() { # library|dump: one Crystal compile for the target (tools/compile.sh); the printed link line is its log
  local name="$1" object=
  # the dump is a whole program: here only its object (the library's compile is always one), linked below
  [ "$name" = dump ] && object=--cross-compile
  # shellcheck disable=SC2086 # $mode, $object: empty or one flag
  (cd "$repo/host" && CRYSTAL_LIBRARY_PATH="$deps/crystal-win/lib" sh tools/compile.sh "$name" "$work/$name" \
    --target "$TARGET" --static $object $mode > "$work/$name.log" 2>&1) || { cat "$work/$name.log"; die "$name: the compile failed"; }
  grep -F ' /link ' "$work/$name.log" > "$work/$name.line" || die "$work/$name.log: no link line"
}
cross library
sfml="/LIBPATH:$cui/locallib/sfml3/lib/win32 /LIBPATH:$cui/locallib/csfml3/lib/win32"
echo "$(cat "$work/library.line") $sfml" > "$out/libcrymbleui.link.part"
# the vocabulary: tools/dump.cr built for the target from the same sources, linked as the compiler's line says (its own
# `main`; the line's library names in lower case, as the SDK's copy spells them) and run
cross dump
read -ra words <<< "$(sed 's/.* \/link //' "$work/dump.line")"
args=()
for w in "${words[@]}"; do
  case "$w" in
    /DEBUG* | /PDBALTPATH:* | /INCREMENTAL:*) ;;
    *.lib | *.Lib | *.LIB) args+=("$(tr '[:upper:]' '[:lower:]' <<< "$w")") ;;
    *) args+=("$w") ;;
  esac
done
# shellcheck disable=SC2086 # $sfml: two options
lld-link /nologo /ignore:4099 "$work/dump.obj" "/OUT:$work/dump.exe" "${args[@]}" $sfml > "$work/dump.link.log" 2>&1 ||
  { cat "$work/dump.link.log"; die "the vocabulary dump did not link"; }
WINEDEBUG=-all wine "$work/dump.exe" > "$out/libcrymbleui.vocab.part" || die "the vocabulary dump failed under wine"
cmp -s "$out/libcrymbleui.vocab.part" "$repo/rust/crymbleui/vocab.txt" ||
  echo "win-cross-build: the library's vocabulary differs from rust/crymbleui/vocab.txt: cargo will refuse it" >&2
mv "$out/libcrymbleui.vocab.part" "$out/libcrymbleui.vocab"
mv "$out/libcrymbleui.link.part" "$out/libcrymbleui.link"
rm -f "$out/crymbleui.lib"
llvm-lib "/out:$out/crymbleui.lib" "$work/library.obj"
rm "$work/library.obj" "$work/dump.obj"

linker=(
  CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link
  "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS=-C target-feature=+crt-static -C link-arg=/ignore:4099"
  "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTDOCFLAGS=-C target-feature=+crt-static"
  "LIB=$LIB"
)
if [ "$profile" = debug ]; then
  echo "== the library is in $out; the tests for the target, from rust/ (wine runs them):"
  echo "   env ${linker[*]@Q} CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER=wine cargo test -p crymbleui --target $TARGET"
  exit 0
fi

echo "== 3. the showcase"
(cd "$repo/rust" && env "${linker[@]}" cargo build -p ports --bin showcase --release --target "$TARGET")
exe="$repo/rust/target/$TARGET/release/showcase.exe"
headers="$(llvm-objdump -p "$exe")"
dlls="$(sed -n 's/^ *DLL Name: //p' <<< "$headers")"
echo "$exe: $(stat -c %s "$exe") bytes, imports: $(echo $dlls)"
if grep -qiE '^(vcruntime|msvcp|ucrtbase|api-ms-win-crt-)' <<< "$dlls"; then die "$exe imports the C runtime's DLLs"; fi
grep -qE '^Subsystem.*\(Windows GUI\)' <<< "$headers" || die "$exe is not a program of the Windows GUI subsystem"
echo "== done: $exe"
