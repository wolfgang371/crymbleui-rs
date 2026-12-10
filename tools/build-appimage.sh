#!/usr/bin/env bash
# The Linux showcase as a portable AppImage: the release binary of `cargo run -p ports --bin showcase` with the
# SFML 3 / CSFML 3 shared libraries it loads (crymbleui's vendored ones) and their non-system dependencies.
#
#   tools/build-appimage.sh [<output directory>]      default: target/appimage
#   Output: <output directory>/crymbleui-rs-showcase-linux-x86_64.AppImage
#
# Packs, does not build. Before it, from the repository's root:
#   make -C host lib PROFILE=release                       (host/ set up: host/lib/crymble-ui installed)
#   (cd rust && cargo build --release -p ports --bin showcase)
#
# No runtime resources: crymbleui compiles its font and themes into the library (read_file), and the showcase
# embeds its one image (include_bytes!). The binary carries no path to the SFML libraries (cargo puts them on the
# loader path of `cargo run` only), so crymbleui's setup.sh puts them on LD_LIBRARY_PATH for linuxdeploy, which
# walks ldd, copies the dependency closure into the AppDir and points the binary's RPATH at it. Host libraries
# (libGL, libX11, libxcb, the GL driver stack) stay out, as the AppImage excludelist says: the user's system brings
# them. The AppImage needs libfuse2 at run time, or `--appimage-extract-and-run`.
#
# The tools: LINUXDEPLOY and APPIMAGETOOL name them; unset, they are downloaded into the output directory (they are
# AppImages themselves; GitHub's runners have no FUSE, so they run extract-and-run). APPIMAGE_RUNTIME names the
# runtime appimagetool puts in front of the image; unset, appimagetool downloads it. No branded icon: AppImage
# tooling requires one, so a plain placeholder square is generated.
set -euo pipefail
root=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)
die() { echo "build-appimage.sh: $*" >&2; exit 1; }

out=$(realpath -m "${1:-$root/target/appimage}")
name=crymbleui-rs-showcase-linux-x86_64.AppImage
bin=$root/rust/target/release/showcase
cui=$root/host/lib/crymble-ui
[ -x "$bin" ] || die "no $bin: run (cd rust && cargo build --release -p ports --bin showcase) first"
[ -f "$cui/setup.sh" ] || die "no $cui/setup.sh: set up host/ (make -C host lib PROFILE=release) first"

# shellcheck source=/dev/null
source "$cui/setup.sh"
export APPIMAGE_EXTRACT_AND_RUN=1

appdir=$out/AppDir
rm -rf "$appdir" "$out/$name"
mkdir -p "$out"

fetch() { # variable name, file, url: the tool the variable names, else a download (kept for a re-run)
  local given=${!1:-}
  if [ -n "$given" ]; then
    [ -x "$given" ] || die "$1=$given is not executable"
    echo "$given"
  else
    [ -s "$out/$2" ] || wget -qO "$out/$2" "$3" || { rm -f "$out/$2"; die "downloading $3 failed"; }
    chmod +x "$out/$2"
    echo "$out/$2"
  fi
}
linuxdeploy=$(fetch LINUXDEPLOY linuxdeploy \
  https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage)
appimagetool=$(fetch APPIMAGETOOL appimagetool \
  https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage)

# The placeholder icon, 256x256: linuxdeploy matches its basename against the desktop entry's Icon=
python3 -I - "$out/showcase.png" <<'PY'
import struct, sys, zlib
w = h = 256
rows = b"".join(b"\x00" + bytes((0x2d, 0x32, 0x37)) * w for _ in range(h))
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) \
    + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
open(sys.argv[1], "wb").write(png)
PY

cat > "$out/showcase.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=crymbleui-rs Showcase
Exec=showcase
Icon=showcase
Categories=Development;
Terminal=false
DESKTOP

"$linuxdeploy" --appdir "$appdir" --executable "$bin" \
  --desktop-file "$out/showcase.desktop" --icon-file "$out/showcase.png"

runtime=()
[ -z "${APPIMAGE_RUNTIME:-}" ] || runtime=(--runtime-file "$APPIMAGE_RUNTIME")
ARCH=x86_64 "$appimagetool" "${runtime[@]}" "$appdir" "$out/$name"

echo "OK: $out/$name ($(du -h "$out/$name" | cut -f1))"
