// PROBE ONLY (.github/workflows/prebuilt-probe.yml): it stands in for the branch of the crate's build script that the
// prebuilt-engine plan designs for its phase 2: "the generated link description", which the release writes. The
// crate itself cannot read a description yet, so the probe copies the crate and lets tools/prebuilt-probe/make_toy.sh
// put this module into the COPY's build script; the repository's own build script is never changed.
//
// The description is a text file beside the archives it names (in phase 2: inside the engine crate), one line per
// library, in link order:
//   static <file>          an archive beside the description, linked `static:-bundle,+verbatim=<file>`: unbundled,
//                          because with cargo's default (bundled into the rlib) GNU ld leaves the collector's symbols
//                          undefined (phase 0, b)
//   system <runtime name>  a system library by the name the loader asks for (`libX11.so.6`), linked
//                          `dylib:+verbatim=<name>`: no development package (`libX11.so`) is needed to link
//   search <dir>           a search path; only for a local check against a SHARED CSFML stand-in, never in the probe
// Lines that are empty or start with `#` are skipped. The engine archive itself comes first, whole, as the crate's own
// link does it. `PHASE0_LINK_DESC` names the file; unset, the crate's own link runs (the MSVC arm uses that one).
use std::path::Path;

/// Links from the description `PHASE0_LINK_DESC` names and returns true; false when it is not set.
pub fn link(dir: &Path) -> bool {
    println!("cargo:rerun-if-env-changed=PHASE0_LINK_DESC");
    let Ok(desc) = std::env::var("PHASE0_LINK_DESC") else {
        return false;
    };
    let desc = Path::new(&desc);
    let base = desc.parent().unwrap_or(Path::new("."));
    println!("cargo:rerun-if-changed={}", desc.display());
    let text = std::fs::read_to_string(desc)
        .unwrap_or_else(|e| panic!("crymbleui (probe): the link description {}: {e}", desc.display()));
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=crymbleui");
    println!("cargo:rustc-link-search=native={}", base.display());
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        match line.split_once(' ') {
            Some(("static", file)) => {
                if !base.join(file).is_file() {
                    panic!("crymbleui (probe): {}: `{line}`: no such archive beside it", desc.display());
                }
                println!("cargo:rerun-if-changed={}", base.join(file).display());
                println!("cargo:rustc-link-lib=static:-bundle,+verbatim={file}");
            }
            Some(("system", name)) => println!("cargo:rustc-link-lib=dylib:+verbatim={name}"),
            Some(("search", d)) => println!("cargo:rustc-link-search=native={d}"),
            _ => panic!(
                "crymbleui (probe): {}: `{line}`: a line is `static <file>`, `system <runtime name>` or `search <dir>`",
                desc.display()
            ),
        }
    }
    true
}
