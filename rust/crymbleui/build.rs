// The build of the crate: the typed builder generated from crymbleui's vocabulary dump (generator.rs) into
// OUT_DIR/crymbleui.rs, the build-time handshake with the library (host/docs/dump_format.md, "The handshake") and its
// link.
//
// THE DUMP: vocab.txt, the host's `tools/dump.cr` output, checked in (host/docs/dump_format.md says what makes it).
// THE LIBRARY, from the first of (library_source.rs says why, in full): `CRYMBLEUI_LIB_DIR`; in this repository
// `host/bin/<profile>` (`make -C host lib` writes it); in a packaged crate the directory of the target's engine crate.
// Each holds the library (`libcrymbleui.a`; for an MSVC target `crymbleui.lib`) and its `.vocab` (which must equal the
// dump). The first two also hold `libcrymbleui.link`, the line the library's compiler printed; an engine crate holds
// `link-description.txt` instead (host/docs/link_description.md), which the release writes.
// The in-repository library must be newer than the host's sources (`host/src`, `host/shard.yml`): one built before
// their last change would link and run the old host, its tests green; an installed library has no sources beside it.
// A compiler's line: every `-l` of it is linked as the line's directories hold it: a shared library dynamically, its
// files linked into OUT_DIR/dylib - a search path inside the target directory, which cargo puts on the loader path of
// `cargo run` and `cargo test` - a static archive alone statically, and any other (the system's) dynamically.
// For an MSVC target (the target decides, nothing else) the in-repository directory is `host/bin/<profile>-msvc`, and
// its `.link` is the line the compiler prints for that target (`link_msvc`). An MSVC link's C runtime must be the
// program's (msvc_link.rs), from a line or from a description.
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use library_source::Source;

#[path = "generator.rs"]
#[allow(
    dead_code,
    reason = "the parsed dump's fields are read by the crate's test decoder too"
)]
mod generator;
#[path = "library_source.rs"]
mod library_source;
#[path = "msvc_link.rs"]
mod msvc_link;

const DUMP: &str = "vocab.txt";

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let dump = manifest.join(DUMP);
    println!("cargo:rerun-if-changed={}", dump.display());
    println!("cargo:rerun-if-changed=generator.rs");
    println!("cargo:rerun-if-changed=msvc_link.rs");
    println!("cargo:rerun-if-changed=library_source.rs");
    let text = std::fs::read_to_string(&dump).unwrap_or_else(|e| fail(&format!("the dump {}: {e}", dump.display())));
    let code = generator::generate(&text).unwrap_or_else(|e| fail(&format!("the dump {}: {e}", dump.display())));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("crymbleui.rs"), code).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));
    match library_source(&manifest) {
        Source::Installed(dir) => {
            library_file(
                &dir,
                "CRYMBLEUI_LIB_DIR names the directory holding the library, libcrymbleui.link and libcrymbleui.vocab",
            );
            handshake(&dir, &text);
            link(&dir, &out);
        }
        Source::Repository => {
            let dir = repository_library(&manifest);
            handshake(&dir, &text);
            link(&dir, &out);
        }
        Source::Prebuilt(dir) => {
            // the engine crate is a package when cargo wrote Cargo.toml.orig into it
            let packaged = dir.parent().is_some_and(|c| c.join("Cargo.toml.orig").exists());
            let incomplete = library_source::incomplete_engine(packaged, env!("CARGO_PKG_REPOSITORY"));
            library_file(&dir, &incomplete);
            handshake(&dir, &text);
            link_prebuilt(&dir, &incomplete);
        }
    }
    // the engine crates cargo gave this build, for the crate to name (library_source::engine_cfgs)
    println!("cargo:rustc-check-cfg=cfg(crymbleui_engine, values(any()))");
    let names = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok());
    for engine in library_source::engine_cfgs(names) {
        println!("cargo:rustc-cfg=crymbleui_engine=\"{engine}\"");
    }
}

fn fail(message: &str) -> ! {
    panic!("crymbleui: {message}")
}

// Where the library comes from (library_source.rs): the facts read here, the order decided there
fn library_source(manifest: &Path) -> Source {
    println!("cargo:rerun-if-env-changed=CRYMBLEUI_LIB_DIR");
    let target = std::env::var("TARGET").expect("cargo sets TARGET");
    let variable = library_source::engine_variable(&target);
    println!("cargo:rerun-if-env-changed={variable}");
    library_source::source(
        std::env::var_os("CRYMBLEUI_LIB_DIR").map(PathBuf::from),
        manifest.join("Cargo.toml.orig").exists(),
        manifest.join("../../host/Makefile").is_file(),
        std::env::var_os(&variable).map(PathBuf::from),
        &target,
    )
    .unwrap_or_else(|e| fail(&e))
}

// The library's file name for this target
fn library_name() -> &'static str {
    if msvc() { "crymbleui.lib" } else { "libcrymbleui.a" }
}

// The library must be in `dir`; else the message names the directory and `next`, the step that brings it
fn library_file(dir: &Path, next: &str) {
    let file = library_name();
    if !dir.join(file).is_file() {
        fail(&format!("no crymbleui library {file} in {}: {next}", dir.display()));
    }
}

// The repository's library of this profile and target, refused when older than the host's sources
fn repository_library(manifest: &Path) -> PathBuf {
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".into());
    let make = build_advice(&profile);
    let dir_name = if msvc() {
        format!("{profile}-msvc")
    } else {
        profile.clone()
    };
    let dir = manifest.join("../../host/bin").join(dir_name);
    library_file(
        &dir,
        &format!(
            "{make} (or set CRYMBLEUI_LIB_DIR to a directory holding {}, libcrymbleui.link and \
             libcrymbleui.vocab)",
            library_name()
        ),
    );
    newer_than_its_sources(&dir.join(library_name()), &manifest.join("../../host"), &make);
    dir
}

// What builds the in-repository library of this target and profile, as advice. An MSVC target's library is not
// made by `make`: on Windows by the commands of the release workflow's `windows` job (host/tools/compile.sh, `lib`),
// on Linux by tools/win-cross-build.sh.
fn build_advice(profile: &str) -> String {
    if msvc() {
        format!(
            "build it in the repository - on Windows as the release workflow's `windows` job does (host/tools/compile.sh \
             and `lib`), on Linux with `tools/win-cross-build.sh <deps-dir> {profile}`"
        )
    } else if profile == "release" {
        "run `make -C host lib PROFILE=release` in the repository".into()
    } else {
        "run `make -C host lib` in the repository".into()
    }
}

// The target's C toolchain is MSVC's (`x86_64-pc-windows-msvc`): its own library name and link line
fn msvc() -> bool {
    std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
}

// The library is refused when a host source changed after it was built
fn newer_than_its_sources(lib: &Path, host: &Path, make: &str) {
    let sources = [host.join("src"), host.join("shard.yml")];
    for s in &sources {
        println!("cargo:rerun-if-changed={}", s.display());
    }
    let built = modified(lib);
    let newest = sources.iter().filter_map(|s| newest(s)).max();
    if let Some((_, path)) = newest.filter(|(changed, _)| *changed > built) {
        fail(&format!(
            "the crymbleui library {} is older than {}: {make} (cargo sees the library, not \
             the host's sources: an old library would run the old host)",
            lib.display(),
            path.display()
        ));
    }
}

fn modified(p: &Path) -> SystemTime {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .unwrap_or_else(|e| fail(&format!("{}: {e}", p.display())))
}

// The newest file at or under `p`, and when it changed (none when `p` does not exist)
fn newest(p: &Path) -> Option<(SystemTime, PathBuf)> {
    let meta = std::fs::metadata(p).ok()?;
    if !meta.is_dir() {
        return Some((modified(p), p.to_path_buf()));
    }
    let entries = std::fs::read_dir(p).unwrap_or_else(|e| fail(&format!("{}: {e}", p.display())));
    entries.flatten().filter_map(|e| newest(&e.path())).max()
}

// The library's vocabulary must be the dump's (step 1 of the handshake)
fn handshake(dir: &Path, dump: &str) {
    let vocab = dir.join("libcrymbleui.vocab");
    println!("cargo:rerun-if-changed={}", vocab.display());
    let lib = std::fs::read_to_string(&vocab).unwrap_or_else(|e| {
        fail(&format!(
            "{}: {e}: the library comes with its vocabulary (the build of the library writes both)",
            vocab.display()
        ))
    });
    if let Err(e) = generator::compare_library_vocab(&lib, dump, &vocab.display().to_string()) {
        panic!("{e}");
    }
}

fn link(dir: &Path, out: &Path) {
    let line_file = dir.join("libcrymbleui.link");
    println!("cargo:rerun-if-changed={}", dir.join(library_name()).display());
    println!("cargo:rerun-if-changed={}", line_file.display());
    let line = std::fs::read_to_string(&line_file).unwrap_or_else(|e| fail(&format!("{}: {e}", line_file.display())));
    if msvc() {
        return link_msvc(dir, &line);
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    let dirs: Vec<PathBuf> = words
        .iter()
        .filter_map(|w| w.strip_prefix("-L"))
        .map(PathBuf::from)
        .collect();
    let mut libs: Vec<&str> = Vec::new();
    for l in words.iter().filter_map(|w| w.strip_prefix("-l")) {
        if !libs.contains(&l) {
            libs.push(l)
        }
    }
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=crymbleui");
    let loader = out.join("dylib");
    let _ = std::fs::remove_dir_all(&loader); // stale names of an earlier library
    std::fs::create_dir_all(&loader).unwrap_or_else(|e| fail(&format!("{}: {e}", loader.display())));
    println!("cargo:rustc-link-search=native={}", loader.display());
    for l in libs {
        let shared = dirs.iter().find(|d| d.join(format!("lib{l}.so")).exists());
        let archive = dirs.iter().find(|d| d.join(format!("lib{l}.a")).exists());
        match (shared, archive) {
            (Some(d), _) => {
                println!("cargo:rerun-if-changed={}", d.display());
                share(d, l, &loader);
                println!("cargo:rustc-link-lib=dylib={l}");
            }
            (None, Some(d)) => {
                println!("cargo:rustc-link-search=native={}", d.display());
                println!("cargo:rustc-link-lib=static={l}");
            }
            (None, None) => println!("cargo:rustc-link-lib=dylib={l}"),
        }
    }
}

// Every file of shared library `l` in `from` (the name the linker reads, the sonames the loader asks for) linked into
// `to`
fn share(from: &Path, l: &str, to: &Path) {
    let stem = format!("lib{l}.so");
    let entries = std::fs::read_dir(from).unwrap_or_else(|e| fail(&format!("{}: {e}", from.display())));
    for e in entries.flatten() {
        let name = e.file_name();
        let n = name.to_string_lossy();
        if n == stem || n.starts_with(&format!("{stem}.")) {
            let target = to.join(&name);
            #[cfg(unix)]
            let made = std::os::unix::fs::symlink(e.path(), &target);
            #[cfg(not(unix))]
            let made = std::fs::copy(e.path(), &target).map(drop);
            made.unwrap_or_else(|err| fail(&format!("{}: {err}", target.display())));
        }
    }
}

// The MSVC line read (msvc_link.rs says how) and handed to cargo
fn link_msvc(dir: &Path, line: &str) {
    let link = msvc_link::read_msvc_line(line, static_crt())
        .unwrap_or_else(|e| fail(&format!("{}: {e}", dir.join("libcrymbleui.link").display())));
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=crymbleui");
    for d in link.search {
        println!("cargo:rustc-link-search=native={d}");
    }
    for l in link.libs {
        println!("cargo:rustc-link-lib=dylib={l}");
    }
}

// The program is built with `+crt-static` (RUSTFLAGS or the target's rustflags; the build script sees cargo's view)
fn static_crt() -> bool {
    std::env::var("CARGO_CFG_TARGET_FEATURE").is_ok_and(|f| f.split(',').any(|f| f == "crt-static"))
}

// A prebuilt engine: the library whole, then every library of its description (library_source.rs) in its order. The
// directory is the engine crate's: its archives are found there, the system's where the linker looks.
fn link_prebuilt(dir: &Path, incomplete: &str) {
    let file = dir.join("link-description.txt");
    println!("cargo:rerun-if-changed={}", dir.join(library_name()).display());
    println!("cargo:rerun-if-changed={}", file.display());
    let text =
        std::fs::read_to_string(&file).unwrap_or_else(|e| fail(&format!("{}: {e}: {incomplete}", file.display())));
    let lines = library_source::read_description(&text).unwrap_or_else(|e| fail(&format!("{}: {e}", file.display())));
    if msvc() {
        msvc_link::check_c_runtime(&library_source::system_names(&lines), static_crt()).unwrap_or_else(|e| fail(&e));
    }
    for line in &lines {
        if let library_source::Line::Static(archive) = line
            && !dir.join(archive).is_file()
        {
            fail(&format!("{}: no {archive} beside it: {incomplete}", file.display()));
        }
    }
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=crymbleui");
    for directive in library_source::directives(&lines) {
        println!("{directive}");
    }
}
