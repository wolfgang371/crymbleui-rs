# The link description of a prebuilt engine

A packaged `crymbleui` crate links the engine its target's engine crate carries (`crymbleui-engine-<target>`, for
example `crymbleui-engine-x86_64-unknown-linux-gnu`). That crate's `engine/` directory holds the engine library
(`libcrymbleui.a`; for an MSVC target `crymbleui.lib`), its vocabulary (`libcrymbleui.vocab`, which must equal the
crate's `vocab.txt`: the handshake of `dump_format.md`), every library the engine links statically, the licence
notices, and `link-description.txt`: what the program's link needs after the engine. The release writes it
(`tools/engine-set.sh`); it is the one place the link of a packaged crate is written. The build script reads it
(`rust/crymbleui/library_source.rs`); a library built from the repository is linked by the line its compiler printed
(`libcrymbleui.link`) instead.

## Lines

One library per line, in link order; the engine library itself comes first and is linked whole, by the build
script, so it is not named. Empty lines and lines starting `#` are skipped.

```
static <file>     an archive in the same directory, by its file name (libsfml-graphics-s.a, gc.lib)
system <name>     a library of the system, by the name the linker is given: on Linux the name the loader asks for
                  (libX11.so.6), on Windows the import library (advapi32.lib)
```

A name is a file name, never a path: every archive lies in the engine crate, and a system library is found where the
linker looks. Anything else - another word, a missing or a second name, a directory - is refused with the line's
number.

## What cargo is told

```
static <file>     cargo:rustc-link-lib=static:-bundle,+verbatim=<file>
system <name>     cargo:rustc-link-lib=dylib:+verbatim=<name>
```

after `cargo:rustc-link-search=native=<engine/>` and `cargo:rustc-link-lib=static:+whole-archive=crymbleui`.

- `-bundle`: the archive stays a file the final link reads, not a part of crymbleui's rlib. Bundled (cargo's default
  for a library crate), GNU ld does not search the collector's archive again after the engine and leaves its symbols
  undefined.
- `+verbatim`: the name is the file's own (`libsfml-graphics-s.a`, `libX11.so.6`), so a static archive is found by its
  real name and a system library by its run-time name - linking needs no development package (`libX11.so`).
- The order matters to GNU ld, which links archives in one pass: CSFML before the SFML it calls, SFML graphics,
  window, system, then what the engine calls (pcre2, the collector), then the system libraries.

## On Windows

The description's system libraries include the C runtime the engine was built for. The engine of the Windows crate is
built for the static C runtime (`libucrt.lib`): a program built without `+crt-static` stops in the build script with
the two lines its `.cargo/config.toml` needs, before the linker would report symbols defined twice.
