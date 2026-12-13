# crymbleui-engine-x86_64-pc-windows-msvc

The prebuilt engine of the [crymbleui](https://crates.io/crates/crymbleui) crate for `x86_64-pc-windows-msvc`. Not for direct use:
depend on `crymbleui`, which names this crate for its target, at exactly its own version, and links what it holds.

`engine/` holds the engine library, Crystal's collector (bdwgc) and pcre2, SFML, CSFML and freetype, all for the static C runtime (/MT); the engine's vocabulary (`libcrymbleui.vocab`, which must equal the crymbleui crate's); and
`link-description.txt`, the libraries in link order. A program built with it needs the static C runtime: the program is built with `+crt-static` (crymbleui's README, "Windows").

Built by crymbleui-rs's release workflow from that release's sources. The licences of everything it bundles:
`engine/NOTICES.md` and the texts in `engine/notices/`.
