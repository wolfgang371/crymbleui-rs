#!/usr/bin/env bash
# PROBE ONLY (.github/workflows/prebuilt-probe.yml): the Windows stage-1 engine set, as the plan's engine crate would
# carry it in its first stage on Windows (the static C runtime only).
#
#   win_engine_set.sh <out-dir> <engine-dir> <lib-dir>...
#
# <engine-dir> holds what the engine job built: crymbleui.lib, libcrymbleui.vocab and libcrymbleui.link (the link
# line the compiler printed). Every `<name>.lib` that line names is looked for in the <lib-dir>s (crymbleui's vendored
# SFML and CSFML, the compiler's own library directory), then in the line's own `/LIBPATH:` directories: found, it is
# copied into the set - it is what the program needs from the build machine; not found (or found only in Microsoft's
# Visual Studio or Windows SDK directories), it is the system's or the C runtime's (the linker's own search path).
# The libraries the engine bundles (gc, pcre2-8, freetype, sfml-*, csfml-*) are never the system's: one of them not
# found is an error, named.
# The set's libcrymbleui.link is the compiler's line reduced to those library names: the build machine's
# directories (`/LIBPATH:`), the object and the linker options are left out, so the crate's own MSVC branch (which
# reads such a line and refuses a C runtime that does not match) finds every bundled library in the set's directory
# and nothing on this machine. That reduced line stands in for the plan's generated description on Windows.
# Prints the bundled and the system names, the count, the sizes raw and as one `tar | gzip -9`; exit 1 when the line
# names iconv.lib (the engine is built without iconv), names no library, has a `.lib` word that names no library, or
# a bundled library is not found.
set -euo pipefail
[ $# -ge 3 ] || { echo "usage: win_engine_set.sh <out-dir> <engine-dir> <lib-dir>..." >&2; exit 2; }
out=$1 engine=$2
shift 2
rm -rf "$out" && mkdir -p "$out"
line=$(cat "$engine/libcrymbleui.link")
# the words after ` /link ` (a quoted word kept whole) that end in `.lib`, each reduced to its file name: a word given
# with a directory (`C:\x\gc.lib`) has that directory looked in first for it, and it is a directory looked in for
# every name; a `.lib` word whose name is still no bare library name stops the script, named
names="" own_dirs=()
declare -A own=()
while IFS= read -r w; do
  w=${w//\"/}
  [[ "${w,,}" == *.lib ]] || continue
  n=${w##*[\\/]}
  if [ "$n" != "$w" ]; then
    d=${w%[\\/]*}
    if command -v cygpath > /dev/null; then d=$(cygpath -u "$d"); fi
    own[${n,,}]=$d
    own_dirs+=("$d")
  fi
  grep -qiE '^[A-Za-z0-9_.+-]+\.lib$' <<< "$n" || { echo "win_engine_set: a .lib word that names no library: $w"; exit 1; }
  names+="$n"$'\n'
done < <(sed 's/.* \/link //' <<< "$line" | tr -d '\r' | grep -oE '"[^"]*"|[^ ]+' || true)
names=$(awk 'NF && !seen[tolower($0)]++' <<< "$names")
[ -n "$names" ] || { echo "win_engine_set: no library name in the line: $line"; exit 1; }
# the line's own library directories (`/LIBPATH:"C:\x"` or `/LIBPATH:C:\x`), in this shell's form where it has one
dirs=("$@")
while IFS= read -r d; do
  [ -n "$d" ] || continue
  if command -v cygpath > /dev/null; then d=$(cygpath -u "$d"); fi
  dirs+=("$d")
done < <(tr -d '\r' <<< "$line" | grep -oiE '/LIBPATH:("[^"]*"|[^ ]+)' | sed -E 's/^[^:]*://; s/^"//; s/"$//' || true)
dirs+=(${own_dirs[@]+"${own_dirs[@]}"})
echo "looked for in:       ${dirs[*]}"
bundled="" system="" missing=""
for n in $names; do
  found=""
  search=("${dirs[@]}")
  [ -z "${own[${n,,}]:-}" ] || search=("${own[${n,,}]}" "${dirs[@]}")
  for d in "${search[@]}"; do
    found=$(find "$d" -maxdepth 1 -iname "$n" -type f 2> /dev/null | head -n 1 || true) # a directory that is not there: nothing found
    [ -n "$found" ] && break
  done
  # Microsoft's own directories hold the system's and the C runtime's libraries, never one to bundle
  if [ -n "$found" ] && ! grep -qiE 'Windows Kits|Microsoft Visual Studio' <<< "$found"; then
    cp "$found" "$out/"
    bundled="$bundled $(basename "$found")"
    echo "bundled: $n <- $found"
  elif grep -qiE '^(gc|pcre2-8[a-z0-9_-]*|freetype[a-z0-9_-]*|sfml-[a-z0-9_-]+|csfml-[a-z0-9_-]+)\.lib$' <<< "$n"; then
    missing="$missing $n"
  else
    system="$system $n"
  fi
done
if [ -n "$missing" ]; then
  echo "VERDICT: a library the engine bundles is not in any directory looked in:$missing"
  exit 1
fi
cp "$engine/crymbleui.lib" "$engine/libcrymbleui.vocab" "$out/"
echo "cl.exe /nologo crymbleui.obj /link $(echo $names)" > "$out/libcrymbleui.link"
echo "the line:            $line"
echo "the set's line:      $(cat "$out/libcrymbleui.link")"
echo "bundled (copied):   $bundled"
echo "system / C runtime: $system"
count=$(ls -1 "$out"/*.lib | wc -l | tr -d ' ')
raw=$(cat "$out"/*.lib | wc -c | tr -d ' ')
packed=$(tar -C "$out" -cf - . | gzip -9 | wc -c | tr -d ' ')
ls -l "$out"
if grep -qi '^iconv\.lib$' <<< "$names"; then
  echo "VERDICT: the line names iconv.lib: the engine was not built without iconv"
  exit 1
fi
echo "VERDICT: $count .lib files (crymbleui.lib +$bundled), $raw bytes raw, $packed bytes as one tar | gzip -9 (crates.io: 10485760); system:$system"
