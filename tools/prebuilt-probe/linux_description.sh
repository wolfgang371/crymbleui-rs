#!/usr/bin/env bash
# PROBE ONLY (.github/workflows/prebuilt-probe.yml): writes <dir>/link-description.txt for the Linux engine set in
# <dir>, the file the plan's release would generate (format: probe_link.rs). It stands in for that generator.
#
#   linux_description.sh <dir>
#
# The order is the one phase 0 measured for GNU ld, which links archives in one pass: CSFML before the SFML it calls,
# SFML graphics, window, system, then pcre2 and the collector the engine calls, then the system libraries by the
# names the loader asks for. libstdc++ is named: the gcc driver rustc links with does not add it, and static SFML
# needs it. OpenGL is not linked (SFML loads it at run time); libm, libdl, libpthread come from Rust's own link.
# An archive is found by its stem (`libcsfml-graphics*.a`: CSFML's static name may carry a suffix): exactly one each.
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: linux_description.sh <dir>" >&2; exit 2; }
dir=$1
desc=$dir/link-description.txt
missing=""
{
  for stem in libcsfml-graphics libcsfml-window libcsfml-system libsfml-graphics libsfml-window libsfml-system; do
    found=$(cd "$dir" && ls -1 "$stem"*.a 2> /dev/null || true)
    if [ "$(printf '%s\n' "$found" | grep -c .)" != 1 ]; then missing="$missing $stem*.a(${found//$'\n'/,})"; continue; fi
    echo "static $found"
  done
  for file in libpcre2-8.a libgc.a; do
    if [ -f "$dir/$file" ]; then echo "static $file"; else missing="$missing $file"; fi
  done
  for name in libX11.so.6 libXrandr.so.2 libXcursor.so.1 libXi.so.6 libudev.so.1 libfreetype.so.6 libstdc++.so.6; do
    echo "system $name"
  done
} > "$desc"
cat "$desc"
[ -z "$missing" ] || { echo "linux_description: not exactly one archive for:$missing"; exit 1; }
