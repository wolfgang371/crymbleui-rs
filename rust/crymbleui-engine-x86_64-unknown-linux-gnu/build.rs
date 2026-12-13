// Hands this crate's engine directory to crymbleui's build script (as DEP_CRYMBLEUI_ENGINE_<TARGET>_DIR, from this
// crate's `links`). In crymbleui's repository the directory is empty and nothing reads it: crymbleui links the library
// it builds there. A PACKAGE of this crate (cargo writes Cargo.toml.orig into every package) must hold the engine set
// the release writes into engine/ before it packages (tools/engine-set.sh): `cargo package` and `cargo publish` verify
// by building the package, so this check keeps an empty engine crate from being packaged or published - a published
// version can never be repaired. It is the smallest check that tells a set: the engine library, its vocabulary, the
// link description and every archive the description names. crymbleui's build script reads the description with its
// full rules (library_source.rs); a package holds only its own files, so this crate cannot share that reader without
// depending on crymbleui, which depends on it.
use std::path::Path;

/// The engine library of this crate's target (the description lists the libraries after it)
const LIBRARY: &str = "libcrymbleui.a";

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let manifest = Path::new(&manifest);
    let engine = manifest.join("engine");
    println!("cargo:rerun-if-changed=build.rs");
    if manifest.join("Cargo.toml.orig").is_file() {
        let lacks = lacks(&engine);
        if !lacks.is_empty() {
            let name = std::env::var("CARGO_PKG_NAME").unwrap_or_default();
            let repository = std::env::var("CARGO_PKG_REPOSITORY").unwrap_or_default();
            panic!(
                "{name}: this package's engine/ holds no complete engine set ({}). A package of an engine crate \
                 carries the set the release writes into engine/ before it packages (tools/engine-set.sh of \
                 {repository}); without it no program links, and a published version cannot be repaired. From a \
                 registry: please report it ({repository}, issues) and use another crymbleui version",
                lacks.join("; ")
            );
        }
    }
    println!("cargo:dir={}", engine.display());
}

// What `engine` lacks of a complete set, one entry each; empty when the set is complete
fn lacks(engine: &Path) -> Vec<String> {
    let mut lacks: Vec<String> = [LIBRARY, "libcrymbleui.vocab"]
        .into_iter()
        .filter(|file| !engine.join(file).is_file())
        .map(|file| format!("no {file}"))
        .collect();
    let Ok(text) = std::fs::read_to_string(engine.join("link-description.txt")) else {
        lacks.push("no link-description.txt".into());
        return lacks;
    };
    let mut libraries = 0;
    for (i, line) in text.lines().map(str::trim).enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        libraries += 1;
        match line.split_whitespace().collect::<Vec<_>>()[..] {
            ["static", file] if engine.join(file).is_file() => {}
            ["static", file] => lacks.push(format!("no {file}, link-description.txt line {}", i + 1)),
            ["system", _] => {}
            _ => lacks.push(format!(
                "link-description.txt line {}: `{line}` is not `static <file>` or `system <name>`",
                i + 1
            )),
        }
    }
    if libraries == 0 {
        lacks.push("link-description.txt names no library".into());
    }
    lacks
}
