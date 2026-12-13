#!/bin/sh
# The host's two Crystal compiles, written in one place: host/Makefile (`make lib`), the release's Windows job and
# tools/win-cross-build.sh all compile through this script, so the library is built by the same command on every
# system. Each caller adds the flags that are its own (--release, --static, --target, --emit=llvm-ir) and handles the
# result: the link line the compiler prints, the archive, running the dump.
#
#   sh tools/compile.sh library <out> [flag...]   src/crymbleui_host/static_entry.cr into the object <out>.o (<out>.obj
#                                                 for an MSVC target); the link line is in the compiler's output
#   sh tools/compile.sh dump <out> [flag...]      tools/dump.cr, the program that prints the vocabulary, into <out>
#
# Run it from host/. The library's flags:
#   -Dwithout_main                the program's `main` is the Rust program's; it enters through crymbleui_main_v1
#   --cross-compile               the object only, and the link line it needs printed: the Rust build links it
#   -Dskip_crystal_compiler_rt    without Crystal's own 128-bit integer helpers (`__udivti3`, `__divti3`, `__umodti3`,
#       `__modti3`, `__mulodi4`, `__muloti4`): the Rust program's runtime brings them, and they serve the Crystal code
#       too. The library is linked in whole, so its helpers would replace Rust's for every caller in the program, and
#       on Windows they do not agree: Crystal's take 128-bit arguments in register pairs and return in rax:rdx, while
#       LLVM calls these helpers there with the arguments by reference and the result in xmm0, as Rust's are written -
#       a 128-bit division in Rust code (`Duration` arithmetic) would divide by whatever the registers held.
#   -Dwithout_iconv               without iconv: neither the host nor crymbleui converts encodings, and so no engine
#       links an iconv library (on Windows libiconv, LGPL). Crystal's encoding calls (`String#encode`, an IO's
#       `set_encoding`) then raise or do not compile; the Makefile refuses a library that still calls iconv.
# The dump is a whole program of its own (no Rust in it): it keeps Crystal's helpers.
set -eu
[ $# -ge 2 ] || { echo "usage: sh tools/compile.sh library|dump <out> [flag...]" >&2; exit 2; }
what=$1
out=$2
shift 2
case "$what" in
  library)
    exec crystal build src/crymbleui_host/static_entry.cr -Dwithout_main --cross-compile -Dskip_crystal_compiler_rt \
      -Dwithout_iconv \
      "$@" -o "$out" ;;
  dump) exec crystal build tools/dump.cr "$@" -o "$out" ;;
  *) echo "compile.sh: library or dump, not $what" >&2; exit 2 ;;
esac
