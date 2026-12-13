# crymbleui-engine-x86_64-unknown-linux-gnu

The prebuilt engine of the [crymbleui](https://crates.io/crates/crymbleui) crate for `x86_64-unknown-linux-gnu`. Not for direct use:
depend on `crymbleui`, which names this crate for its target, at exactly its own version, and links what it holds.

`engine/` holds the engine archive, Crystal's collector (bdwgc) and pcre2, static SFML and CSFML (graphics, window, system; built on glibc 2.35); the engine's vocabulary (`libcrymbleui.vocab`, which must equal the crymbleui crate's); and
`link-description.txt`, the libraries in link order. A program built with it needs glibc 2.35 or newer; the program links X11, Xrandr, Xcursor, Xi, udev, freetype and libstdc++ by the names a desktop install has (no development package).

Built by crymbleui-rs's release workflow from that release's sources. The licences of everything it bundles:
`engine/NOTICES.md` and the texts in `engine/notices/`.
