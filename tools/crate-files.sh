#!/usr/bin/env bash
# The packaged crates, file by file: what "publish what was tested" compares, and the local registry a user's first
# build (tools/first-build.sh) takes them from.
#
#   crate-files.sh list <file.crate>              every file's SHA-256 and path, sorted - without the two files cargo
#                                                 writes anew on every packaging (Cargo.toml.orig, .cargo_vcs_info.json)
#   crate-files.sh compare <tested> <other>       the two lists equal, else their difference; exit 1
#   crate-files.sh registry <crates-dir> <dir>    <dir> becomes a directory registry of the crates (each unpacked, with
#                                                 the .cargo-checksum.json cargo checks: every file's SHA-256, and the
#                                                 .crate's own as the package's)
#   crate-files.sh repack <crates-dir> <work>     each crate unpacked and packaged again from there, as a publish from
#                                                 the tested files does (cargo cannot upload a given .crate), its
#                                                 dependencies from <work>/registry, then compared with the tested one
#
# A .crate packed again is not the same file (other SHA-256): the comparison is per file.
set -euo pipefail
usage() { echo "usage: crate-files.sh list <crate> | compare <tested> <other> | registry <crates-dir> <dir> | repack <crates-dir> <work>" >&2; exit 2; }
[ $# -ge 2 ] || usage
native() { if command -v cygpath > /dev/null; then cygpath -m "$1"; else echo "$1"; fi; }

# (each member read out of the archive: nothing is unpacked; the paths without the package's own directory)
list() {
  tar -tzf "$1" | grep -v '/$' | LC_ALL=C sort | while IFS= read -r m; do
    f=${m#*/}
    case "$f" in Cargo.toml.orig | .cargo_vcs_info.json) continue ;; esac
    printf '%s  %s\n' "$(tar -xzOf "$1" "$m" | sha256sum | cut -d' ' -f1)" "$f"
  done
}

registry() {
  local crates=$1 reg=$2 c name
  rm -rf "$reg" && mkdir -p "$reg"
  for c in "$crates"/*.crate; do
    name=$(basename "$c" .crate)
    tar -xzf "$c" -C "$reg"
    [ -d "$reg/$name" ] || { echo "crate-files: $c does not unpack into $name/" >&2; exit 1; }
    {
      printf '{"files":{'
      (cd "$reg/$name" && find . -type f | sed 's|^\./||' | LC_ALL=C sort) | {
        sep=""
        while IFS= read -r f; do
          printf '%s"%s":"%s"' "$sep" "$f" "$(sha256sum "$reg/$name/$f" | cut -d' ' -f1)"
          sep=,
        done
      }
      printf '},"package":"%s"}' "$(sha256sum "$c" | cut -d' ' -f1)"
    } > "$reg/$name.checksum" # beside the package while it is listed, so the list does not name the file itself
    mv "$reg/$name.checksum" "$reg/$name/.cargo-checksum.json"
    echo "registry: $name $(sha256sum "$c" | cut -d' ' -f1)"
  done
}

case "$1" in
  list) [ $# -eq 2 ] || usage; list "$2" ;;
  compare)
    [ $# -eq 3 ] || usage
    a=$(list "$2") b=$(list "$3")
    if [ "$a" = "$b" ]; then
      echo "crate-files: $(basename "$3") holds the files of $(basename "$2"): $(grep -c . <<< "$a") files, each the same SHA-256"
    else
      echo "crate-files: $(basename "$3") differs from the tested $(basename "$2") (< tested, > other):"
      diff <(echo "$a") <(echo "$b") || true
      exit 1
    fi
    ;;
  registry) [ $# -eq 3 ] || usage; registry "$2" "$3" ;;
  repack)
    [ $# -eq 3 ] || usage
    crates=$(cd "$2" && pwd)
    mkdir -p "$3" && work=$(cd "$3" && pwd)
    registry "$crates" "$work/registry"
    bad=0
    for c in "$crates"/*.crate; do
      name=$(basename "$c" .crate)
      d=$work/repack/$name
      rm -rf "$d" && mkdir -p "$work/repack" && tar -xzf "$c" -C "$work/repack"
      mkdir -p "$d/.cargo"
      printf '[source.crates-io]\nreplace-with = "tested"\n\n[source.tested]\ndirectory = "%s"\n' "$(native "$work/registry")" > "$d/.cargo/config.toml"
      # the config is the package's only foreign file: cargo leaves dot-directories out of a package
      (cd "$d" && cargo package --offline --no-verify --target-dir "$work/target" > "$work/$name.repack.log" 2>&1) ||
        { cat "$work/$name.repack.log"; echo "crate-files: $name does not package again"; exit 1; }
      bash "$0" compare "$c" "$work/target/package/$name.crate" || bad=1
    done
    exit $bad
    ;;
  *) usage ;;
esac
