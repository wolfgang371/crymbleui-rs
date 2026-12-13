#!/usr/bin/env bash
# The engine directory of a prebuilt engine crate (`rust/crymbleui-engine-<target>/engine/`), as the release fills it
# before it packages the crates: the engine library, every library it links statically, its vocabulary, the LINK
# DESCRIPTION (host/docs/link_description.md: the one place the link of a packaged crate is written) and the licence
# notices of everything bundled.
#
#   engine-set.sh linux   <out> <host> <libpcre2-8.a>
#   engine-set.sh windows <out> <host> <lib-dir>...
#
# <host> is a host/ directory after the release library was built in it (with crymbleui installed, lib/crymble-ui).
#
# linux: bin/release/ (libcrymbleui.a, .vocab, .link: `make -C host lib PROFILE=release`, the stock compiler); the
#   compiler's own libgc.a (the first -L directory of the .link line that holds one: where the compile found it);
#   crymbleui's baseline static SFML and CSFML (locallib/*/lib/linux-glibc2.35-static, checked against their
#   SHA256SUMS); <libpcre2-8.a>, the baseline system's (Ubuntu 22.04's libpcre2-dev). The description's order is the one
#   GNU ld needs (it links archives in one pass): CSFML before the SFML it calls, SFML graphics, window, system; then
#   pcre2 and the collector the engine calls; then the system libraries by the names the loader asks for, so the user
#   needs no development package. libstdc++ is named: the gcc driver rustc links with does not add it, and SFML needs
#   it. OpenGL is not linked (SFML loads it at run time); libm, libdl, libpthread come with Rust's own link.
# windows: bin/release-msvc/ (crymbleui.lib, .vocab, .link: the release's Windows job, --static). Every `<name>.lib`
#   the compiler's line names, in its order, is looked for in the <lib-dir>s (crymbleui's vendored SFML and CSFML, the
#   compiler's own library directory), then in the line's own `/LIBPATH:` directories: found (and not in Microsoft's
#   Visual Studio or Windows SDK directories) it is copied and described `static`, else it is the system's or the C
#   runtime's and described `system` (the linker's own search path finds it). The libraries the engine bundles (gc,
#   pcre2-8, freetype, sfml-*, csfml-*) are never the system's: one not found stops the script, named. Names are
#   written in lower case (a copy of the Windows SDK on a case-sensitive file system holds the lower-case names).
# Both refuse an engine that links iconv (it is compiled without, tools/compile.sh: no LGPL library in the crate).
#
# Prints the description, the files and their sizes raw and as one `tar | gzip -9` against crates.io's 10 MiB limit.
set -euo pipefail
usage() { echo "usage: engine-set.sh linux <out> <host> <libpcre2-8.a> | windows <out> <host> <lib-dir>..." >&2; exit 2; }
[ $# -ge 4 ] || usage
kind=$1 out=$2 host=$3
shift 3
repo=$(cd "$(dirname "$0")/.." && pwd)
crymbleui=$host/lib/crymble-ui
die() { echo "engine-set: $*" >&2; exit 1; }
[ -d "$crymbleui/locallib" ] || die "$crymbleui/locallib: crymbleui is not installed in $host (shards install)"
rm -rf "$out" && mkdir -p "$out/notices"
desc=$out/link-description.txt

# the licence texts: what every engine bundles, then the platform's own
notices() {
  {
    echo "# What this engine crate bundles, and under which licence"
    echo
    echo "| component | in the engine | licence | text |"
    echo "|---|---|---|---|"
    echo "| crymbleui-rs (the host) and crymbleui | the engine library | MIT | \`notices/crymbleui-rs-LICENSE\` |"
    echo "| Crystal's standard library and runtime | the engine library | Apache-2.0 | \`notices/crystal-LICENSE.txt\`, \`notices/crystal-NOTICE.md\` |"
    echo "| bdwgc, the Boehm-Demers-Weiser collector | $1 | MIT-style (Boehm-GC) | \`notices/bdwgc.txt\` |"
    echo "| PCRE2 | $2 | BSD-3-Clause | \`notices/pcre2.txt\` |"
    echo "| SFML (graphics, window, system) | $3 | Zlib | \`notices/SFML-license.md\` |"
    echo "| CSFML (graphics, window, system) | $4 | Zlib | \`notices/CSFML-license.md\` |"
    echo "| Cousine Regular (Google), MODIFIED by crymbleui: one glyph (U+21BA) added from DejaVu Sans Mono | the engine library (crymbleui compiles the font file into it) | Apache-2.0; the added glyph: Bitstream Vera licence | \`notices/FONTS.md\` (crymbleui's statement of the modification and of both notices), \`notices/Apache-2.0.txt\`; both notices are also in the font's own name table |"
    [ -z "${5:-}" ] || echo "| FreeType | $5 | FTL | \`notices/freetype.txt\` |"
  } > "$out/NOTICES.md"
  cp "$repo/LICENSE" "$out/notices/crymbleui-rs-LICENSE"
  cp "$repo/tools/notices/crystal-LICENSE.txt" "$repo/tools/notices/crystal-NOTICE.md" "$repo/tools/notices/bdwgc.txt" \
    "$repo/tools/notices/pcre2.txt" "$repo/tools/notices/Apache-2.0.txt" "$out/notices/"
  cp "$crymbleui/resources/FONTS.md" "$out/notices/FONTS.md"
  cp "$crymbleui/locallib/sfml3/share/doc/SFML/license.md" "$out/notices/SFML-license.md"
  cp "$crymbleui/locallib/csfml3/share/CSFML/license.md" "$out/notices/CSFML-license.md"
  [ -z "${5:-}" ] || cp "$repo/tools/notices/freetype.txt" "$out/notices/"
}

case "$kind" in
  linux)
    [ $# -eq 1 ] || usage
    pcre2=$1
    bin=$host/bin/release
    for f in libcrymbleui.a libcrymbleui.vocab libcrymbleui.link; do [ -f "$bin/$f" ] || die "no $bin/$f (make -C host lib PROFILE=release)"; done
    [ -f "$pcre2" ] || die "no $pcre2"
    # its own file name in the crate and in the description (one word: an archive's name)
    pcre2_name=$(basename "$pcre2")
    grep -qE '^lib[A-Za-z0-9_.+-]+\.a$' <<< "$pcre2_name" || die "$pcre2: not an archive's name (lib<name>.a, no space)"
    if nm -u "$bin/libcrymbleui.a" | grep -E ' (lib)?iconv(_open|_close)?$'; then die "$bin/libcrymbleui.a calls iconv (above)"; fi
    gc=""
    # the line's words as a POSIX shell reads them (the compiler quotes a word that needs it: '-L/a dir')
    while IFS= read -r w; do
      w=${w//\'/}
      d=${w#-L}
      [ "$d" != "$w" ] || continue
      if [ -f "$d/libgc.a" ]; then gc=$d/libgc.a; break; fi
    done < <(grep -oE "([^ ']|'[^']*')+" "$bin/libcrymbleui.link" || true)
    [ -n "$gc" ] || die "no libgc.a in the -L directories of $bin/libcrymbleui.link"
    cp "$bin/libcrymbleui.a" "$bin/libcrymbleui.vocab" "$pcre2" "$gc" "$out/"
    {
      echo "# The libraries after the engine (libcrymbleui.a, linked whole), in link order: host/docs/link_description.md"
      for lib in csfml3:libcsfml sfml3:libsfml; do
        set_dir=$crymbleui/locallib/${lib%%:*}/lib/linux-glibc2.35-static
        (cd "$set_dir" && sha256sum -c --quiet SHA256SUMS) >&2 || die "$set_dir: the archives are not those of its SHA256SUMS"
        for part in graphics window system; do
          found=$(cd "$set_dir" && ls -1 "${lib#*:}-$part"*.a 2> /dev/null || true)
          [ "$(printf '%s\n' "$found" | grep -c .)" = 1 ] || die "$set_dir: not exactly one ${lib#*:}-$part*.a (${found//$'\n'/ })"
          cp "$set_dir/$found" "$out/"
          echo "static $found"
        done
      done
      echo "static $pcre2_name"
      echo "static libgc.a"
      for name in libX11.so.6 libXrandr.so.2 libXcursor.so.1 libXi.so.6 libudev.so.1 libfreetype.so.6 libstdc++.so.6; do
        echo "system $name"
      done
    } > "$desc"
    notices "libgc.a (Crystal's)" "libpcre2-8.a" "the libsfml-*-s.a" "the libcsfml-*-s.a"
    ;;
  windows)
    bin=$host/bin/release-msvc
    for f in crymbleui.lib libcrymbleui.vocab libcrymbleui.link; do [ -f "$bin/$f" ] || die "no $bin/$f (the release's Windows job)"; done
    line=$(tr -d '\r' < "$bin/libcrymbleui.link")
    # the words after ` /link ` (a quoted word kept whole) that end in `.lib`; one given with a directory has that
    # directory looked in first for it, and it is a directory looked in for every name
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
      grep -qiE '^[A-Za-z0-9_.+-]+\.lib$' <<< "$n" || die "a .lib word that names no library: $w"
      names+="$n"$'\n'
    done < <(sed 's/.* \/link //' <<< "$line" | grep -oE '"[^"]*"|[^ ]+' || true)
    names=$(awk 'NF && !seen[tolower($0)]++' <<< "$names")
    [ -n "$names" ] || die "no library in the line: $line"
    if grep -qix 'iconv.lib' <<< "$names"; then die "the line names iconv.lib: the engine was not compiled without iconv"; fi
    dirs=("$@")
    while IFS= read -r d; do
      [ -n "$d" ] || continue
      if command -v cygpath > /dev/null; then d=$(cygpath -u "$d"); fi
      dirs+=("$d")
    done < <(grep -oiE '/LIBPATH:("[^"]*"|[^ ]+)' <<< "$line" | sed -E 's/^[^:]*://; s/^"//; s/"$//' || true)
    dirs+=(${own_dirs[@]+"${own_dirs[@]}"})
    cp "$bin/crymbleui.lib" "$bin/libcrymbleui.vocab" "$out/"
    {
      echo "# The libraries after the engine (crymbleui.lib, linked whole), in link order: host/docs/link_description.md"
      for n in $names; do
        found=""
        search=("${dirs[@]}")
        [ -z "${own[${n,,}]:-}" ] || search=("${own[${n,,}]}" "${dirs[@]}")
        for d in "${search[@]}"; do
          found=$(find "$d" -maxdepth 1 -iname "$n" -type f 2> /dev/null | head -n 1 || true)
          [ -n "$found" ] && break
        done
        lower=$(tr '[:upper:]' '[:lower:]' <<< "$n")
        if [ -n "$found" ] && ! grep -qiE 'Windows Kits|Microsoft Visual Studio' <<< "$found"; then
          cp "$found" "$out/$lower"
          echo "static $lower"
        elif grep -qiE '^(gc|pcre2-8[a-z0-9_-]*|freetype[a-z0-9_-]*|sfml-[a-z0-9_-]+|csfml-[a-z0-9_-]+)\.lib$' <<< "$n"; then
          die "$n, a library the engine bundles, is in no directory looked in: ${dirs[*]}"
        else
          echo "system $lower"
        fi
      done
    } > "$desc"
    notices "gc.lib (Crystal's)" "pcre2-8.lib (Crystal's)" "the sfml-*.lib" "the csfml-*.lib" "freetype.lib"
    ;;
  *) usage ;;
esac

cat "$desc"
ls -l "$out" "$out/notices"
raw=$(find "$out" -maxdepth 1 \( -name '*.a' -o -name '*.lib' \) -exec cat {} + | wc -c | tr -d ' ')
packed=$(tar -C "$out" -cf - . | gzip -9 | wc -c | tr -d ' ')
echo "engine-set: $kind: $(grep -c '^static ' "$desc") archives beside the engine, $(grep -c '^system ' "$desc") system libraries;" \
  "$raw bytes raw, $packed bytes as one tar | gzip -9 (crates.io's limit per crate: 10485760)"
[ "$packed" -lt 10485760 ] || die "the set alone is over crates.io's limit"
