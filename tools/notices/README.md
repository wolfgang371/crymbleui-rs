# Licence texts of what the engine crates bundle

The prebuilt engine crates (`rust/crymbleui-engine-<target>/`) carry the engine with the libraries it links
statically. `tools/engine-set.sh` writes each crate's `engine/NOTICES.md` and copies the licence text of everything
bundled into `engine/notices/`. The texts of SFML and CSFML come from crymbleui's `locallib` (beside the archives the
Linux engine takes), the MIT licence of crymbleui and of this repository from `LICENSE`. The font crymbleui compiles
into the engine (Google's Cousine Regular, modified by crymbleui: one glyph, U+21BA, added from DejaVu Sans Mono) is
described by crymbleui's `resources/FONTS.md` - the modification, the Apache-2.0 notice and the Bitstream Vera
permission notice of the added glyph, which crymbleui also writes into the font's own name table -, copied from the
installed crymbleui as `notices/FONTS.md`. The others are kept here,
because the builds the engine takes them from do not ship their text beside the library:

| file | what | where the text comes from |
|---|---|---|
| `crystal-LICENSE.txt`, `crystal-NOTICE.md` | Crystal's standard library and runtime, compiled into the engine (Apache-2.0) | `LICENSE` and `NOTICE.md` of Crystal's repository |
| `bdwgc.txt` | the Boehm-Demers-Weiser garbage collector, Crystal's `libgc` / `gc.lib` | Debian's copyright file of `libgc1` (the upstream licence in full) |
| `pcre2.txt` | PCRE2, Crystal's regular expressions (`libpcre2-8.a` / `pcre2-8.lib`) | Debian's copyright file of `libpcre2-8-0` |
| `freetype.txt` | FreeType (Windows only: on Linux the system's is linked), under the FreeType License | Debian's copyright file of `libfreetype6` |
| `Apache-2.0.txt` | the Apache License 2.0, the font's licence (Cousine) | `/usr/share/common-licenses/Apache-2.0` of Debian's/Ubuntu's `base-files` package (the same text as Crystal's `LICENSE`, without Crystal's runtime exception) |
