#!/usr/bin/env bash
# Plays tools/engine-set.sh linux on a made-up host/ in a directory whose path holds a space: tiny archives in place of
# the engine and the baseline SFML/CSFML set, the collector in a -L directory with a space that the line names quoted
# as the Crystal compiler quotes it ('-L<dir>'), pcre2 given under another file name than libpcre2-8.a. The
# description must name the files the crate holds, and the notices must be complete.
#
#   test-engine-set.sh [<scratch-dir>]   (default: target/engine-set test, beside the repository's other test output)
#
# Last line `engine-set test: N ok, 0 failed`, exit 0 only then.
set -u
repo=$(cd "$(dirname "$0")/.." && pwd)
base=${1:-$repo/target/engine-set test}
work="$base/a dir"
rm -rf -- "$work" && mkdir -p "$work" || exit 2
work=$(cd "$work" && pwd)
host=$work/host
cui=$host/lib/crymble-ui
ok=0 failed=0
check() { # <description> <command...>
  local what=$1; shift
  if "$@"; then ok=$((ok + 1)); echo "ok   $what"; else failed=$((failed + 1)); echo "FAIL $what"; fi
}
archive() { # <file> : a real archive of one tiny object
  printf 'int %s(void) { return 0; }\n' "f_$RANDOM" | cc -c -x c - -o "$work/o.o" && ar rc "$1" "$work/o.o" && rm -f "$work/o.o"
}
mkdir -p "$host/bin/release" "$work/gc dir" "$work/pcre dir" "$cui/resources" \
  "$cui/locallib/sfml3/share/doc/SFML" "$cui/locallib/csfml3/share/CSFML"
archive "$host/bin/release/libcrymbleui.a"
echo "vocab" > "$host/bin/release/libcrymbleui.vocab"
archive "$work/gc dir/libgc.a"
archive "$work/pcre dir/libpcre2-8-baseline.a"
echo "cc bin/release/crymbleui.o -o bin/release/crymbleui -L/nonexistent '-L$work/gc dir' -lpcre2-8 -lgc" \
  > "$host/bin/release/libcrymbleui.link"
for lib in sfml csfml; do
  d=$cui/locallib/${lib}3/lib/linux-glibc2.35-static
  mkdir -p "$d"
  for part in graphics window system; do archive "$d/lib$lib-$part-s.a"; done
  (cd "$d" && sha256sum ./*.a > SHA256SUMS)
done
echo "SFML licence" > "$cui/locallib/sfml3/share/doc/SFML/license.md"
echo "CSFML licence" > "$cui/locallib/csfml3/share/CSFML/license.md"
echo "the fonts" > "$cui/resources/FONTS.md"

out=$work/engine
bash "$repo/tools/engine-set.sh" linux "$out" "$host" "$work/pcre dir/libpcre2-8-baseline.a" > "$work/log" 2>&1
status=$?
cat "$work/log"
desc=$out/link-description.txt
check "engine-set.sh exits 0" [ "$status" = 0 ]
check "pcre2 is described by the file the crate holds" grep -qx 'static libpcre2-8-baseline.a' "$desc"
check "that file is in the crate" test -f "$out/libpcre2-8-baseline.a"
check "the collector is taken from the quoted -L directory with a space" cmp -s "$work/gc dir/libgc.a" "$out/libgc.a"
check "every static line names a file of the crate" \
  bash -c 'while read -r k f; do [ "$k" != static ] || [ -f "$1/$f" ] || exit 1; done < "$1/link-description.txt"' _ "$out"
check "the font's notice is shipped and listed" bash -c '[ -f "$1/notices/FONTS.md" ] && grep -q Cousine "$1/NOTICES.md"' _ "$out"

# a pcre2 archive whose name is no archive name the description can hold is refused
mv "$work/pcre dir/libpcre2-8-baseline.a" "$work/pcre dir/lib pcre2.a"
if bash "$repo/tools/engine-set.sh" linux "$out" "$host" "$work/pcre dir/lib pcre2.a" > "$work/log2" 2>&1; then got=0; else got=1; fi
check "a pcre2 file name with a space is refused, named" bash -c '[ "$1" = 1 ] && grep -q "lib pcre2.a" "$2"' _ "$got" "$work/log2"

echo "engine-set test: $ok ok, $failed failed"
[ "$failed" = 0 ]
