// Where the build script takes the library from, and the reading of a prebuilt engine's link description - pure: included
// into build.rs and into the crate's tests, as generator.rs and msvc_link.rs are.
//
// THE ORDER (`source`):
// 1. `CRYMBLEUI_LIB_DIR`: a library somebody built (its directory holds the library, `libcrymbleui.vocab` and
//    `libcrymbleui.link`, the line its compiler printed).
// 2. In its repository - no `Cargo.toml.orig` beside the manifest (cargo writes that file into every package) and
//    `../../host/Makefile` there - `host/bin/<profile>`, which `make -C host lib` writes (a git dependency is this case
//    on purpose: it builds the engine). No feature decides this, so every build in the repository is unchanged, and an
//    engine crate without its archives is never read there.
// 3. Otherwise (a packaged crate): the directory of this target's engine crate, `crymbleui-engine-<target>`, which
//    cargo hands over as `DEP_CRYMBLEUI_ENGINE_<TARGET>_DIR` (its `links` value, upper case, `-` as `_`). One engine,
//    built `--release`, for every profile; its library is linked by its link description (below), not by a compiler's
//    line.
//
// THE LINK DESCRIPTION (`link-description.txt` in an engine crate; the format in host/docs/link_description.md): one
// library per line, in link order, after the engine archive itself (which the build script links whole, as it does
// in cases 1 and 2):
//   static <file>    an archive beside the description, linked `static:-bundle,+verbatim=<file>`: unbundled, because
//                    with cargo's default (the archive bundled into the rlib) GNU ld leaves the collector's symbols
//                    undefined; the file's own name, so `libsfml-graphics-s.a` and `gc.lib` are named as they are
//   system <name>    a system library by the name the loader asks for (`libX11.so.6`), or on Windows its import library
//                    (`advapi32.lib`), linked `dylib:+verbatim=<name>`: no development package (`libX11.so`) is needed
// Empty lines and lines starting with `#` are skipped. A name is a file name, never a path: every archive lies in the
// engine crate, and every system library is found where the linker looks.
use std::path::PathBuf;

/// Where the library comes from (the order above).
#[derive(Debug, PartialEq)]
pub enum Source {
    /// `CRYMBLEUI_LIB_DIR`: a library somebody built, linked by its compiler's line
    Installed(PathBuf),
    /// The repository's own `host/bin/<profile>`, refused when older than the host's sources
    Repository,
    /// A packaged crate: the engine crate's directory, linked by its description
    Prebuilt(PathBuf),
}

/// The source, from what the build script found: `installed` (`CRYMBLEUI_LIB_DIR`), `packaged` (`Cargo.toml.orig`
/// beside the manifest), `host_makefile` (`../../host/Makefile` exists), `engine` (the engine crate's directory, when
/// the target has one), `target` (cargo's `TARGET`). An error is the sentence that names the next step.
pub fn source(
    installed: Option<PathBuf>,
    packaged: bool,
    host_makefile: bool,
    engine: Option<PathBuf>,
    target: &str,
) -> Result<Source, String> {
    if let Some(dir) = installed {
        return Ok(Source::Installed(dir));
    }
    if !packaged && host_makefile {
        return Ok(Source::Repository);
    }
    engine.map(Source::Prebuilt).ok_or_else(|| {
        format!(
            "no prebuilt engine for the target {target}: crymbleui ships one only for the targets its Cargo.toml \
             names. Build the engine from crymbleui-rs's repository (its README, \"Building the engine\") and set \
             CRYMBLEUI_LIB_DIR to the directory holding the library, libcrymbleui.link and libcrymbleui.vocab"
        )
    })
}

/// The environment variable that carries this target's engine crate directory (cargo derives it from the engine
/// crate's `links` value, `crymbleui-engine-<target>`).
pub fn engine_variable(target: &str) -> String {
    format!(
        "DEP_CRYMBLEUI_ENGINE_{}_DIR",
        target.to_ascii_uppercase().replace(['-', '.'], "_")
    )
}

/// The engine crates cargo gave this build, read from the names of the build script's environment: for each
/// `DEP_CRYMBLEUI_ENGINE_<X>_DIR`, `<x>` in lower case - the suffix of that engine's Rust name,
/// `crymbleui_engine_<x>`, sorted. The build script sets the cfg `crymbleui_engine = "<x>"` for each, and the crate
/// names an engine under exactly that cfg: so it names one exactly when Cargo.toml's target tables gave it to this
/// build (Cargo.toml owns the list of targets; no cfg restates it).
pub fn engine_cfgs(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut found: Vec<String> = names
        .into_iter()
        .filter_map(|n| {
            let x = n.strip_prefix("DEP_CRYMBLEUI_ENGINE_")?.strip_suffix("_DIR")?;
            (!x.is_empty()).then(|| x.to_ascii_lowercase())
        })
        .collect();
    found.sort();
    found
}

/// The next step when a prebuilt engine misses a file. `packaged`: the engine crate is a package (cargo wrote
/// `Cargo.toml.orig` into it - from crates.io or another registry): nothing a build does can repair it. Else it is a
/// local directory (a path dependency, such as the repository's engine crate, whose `engine/` the release fills).
/// `repository`: crymbleui-rs's repository, where to report it.
pub fn incomplete_engine(packaged: bool, repository: &str) -> String {
    if packaged {
        format!(
            "the published engine crate is incomplete, and no build can repair it: please report it ({repository}, \
             issues) and use another crymbleui version (`cargo add crymbleui@=<version>`)"
        )
    } else {
        "the engine crate is a local directory whose engine/ is not (completely) filled: fill it with \
         tools/engine-set.sh of crymbleui-rs's repository (the release does that before it packages), or set \
         CRYMBLEUI_LIB_DIR to a library you built"
            .to_string()
    }
}

/// One line of a link description.
#[derive(Debug, PartialEq)]
pub enum Line {
    /// An archive in the engine crate, by its file name
    Static(String),
    /// A system library, by the name the linker is given
    System(String),
}

/// The description read; an error names the line (counted from 1) and what is wrong with it.
pub fn read_description(text: &str) -> Result<Vec<Line>, String> {
    let mut lines = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |why: &str| format!("line {}: `{line}`: {why}", i + 1);
        let mut words = line.split_whitespace();
        let (Some(kind), Some(name), None) = (words.next(), words.next(), words.next()) else {
            return Err(at("a line is `static <file>` or `system <name>`"));
        };
        if name.contains(['/', '\\']) {
            return Err(at(
                "a file name, no directory: every archive lies beside the description, and a system \
                           library is found where the linker looks",
            ));
        }
        lines.push(match kind {
            "static" => Line::Static(name.to_string()),
            "system" => Line::System(name.to_string()),
            _ => return Err(at("a line is `static <file>` or `system <name>`")),
        });
    }
    if lines.is_empty() {
        return Err("the description names no library".into());
    }
    Ok(lines)
}

/// The cargo directives of the description's lines, in its order.
pub fn directives(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|l| match l {
            Line::Static(file) => format!("cargo:rustc-link-lib=static:-bundle,+verbatim={file}"),
            Line::System(name) => format!("cargo:rustc-link-lib=dylib:+verbatim={name}"),
        })
        .collect()
}

/// The system libraries' names as the C runtime check of an MSVC link reads them (msvc_link.rs): lower case, without
/// `.lib`.
pub fn system_names(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|l| match l {
            Line::System(name) => {
                let lower = name.to_ascii_lowercase();
                Some(lower.strip_suffix(".lib").map(str::to_string).unwrap_or(lower))
            }
            Line::Static(_) => None,
        })
        .collect()
}
