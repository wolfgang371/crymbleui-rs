// The ports' assets are the originals' files: each file under `src/assets/` is, byte for byte, the file at the same
// path in the crymbleui checkout the goldens are built from (`host/lib/crymble-ui`, set up as the README says) - a
// port carries its original's input (`include_bytes!` for crymbleui's `embed_image`), and a copy that drifted would show
// another picture than its original under the same key.

use std::path::{Path, PathBuf};

const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(p);
        }
    }
}

#[test]
fn each_asset_is_the_originals_file() {
    let assets = Path::new(MANIFEST).join("src/assets");
    let checkout = Path::new(MANIFEST).join("../../host/lib/crymble-ui");
    assert!(
        checkout.is_dir(),
        "COULD NOT RUN: no crymbleui checkout at {} (set up host/ as the README says)",
        checkout.display()
    );
    let mut all = Vec::new();
    files(&assets, &mut all);
    assert!(!all.is_empty(), "no asset under {}", assets.display());
    for a in all {
        let rel = a.strip_prefix(&assets).unwrap();
        let original = checkout.join(rel);
        let theirs = std::fs::read(&original)
            .unwrap_or_else(|e| panic!("{}: the original's file {}: {e}", rel.display(), original.display()));
        assert!(
            std::fs::read(&a).unwrap() == theirs,
            "{}: differs from the original's {}: copy it again",
            rel.display(),
            original.display()
        );
    }
}
