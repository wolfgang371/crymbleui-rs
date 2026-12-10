// The build of the crate: the typed builder generated from crymbleui's vocabulary dump (generator.rs) into
// OUT_DIR/crymbleui.rs, the build-time handshake with the library (host/docs/dump_format.md, "The handshake") and its
// link.
//
// THE DUMP: vocab.txt, the host's `tools/dump.cr` output, checked in (host/docs/dump_format.md says what makes it).
// THE LIBRARY: `CRYMBLEUI_LIB_DIR`, default `host/bin/<profile>` of this repository (`make -C host lib` writes it):
// `libcrymbleui.a`, its `.vocab` (which must equal the dump) and its `.link` (the link line its compiler printed). The
// in-repository library must be newer than the host's sources (`host/src`, `host/shard.yml`): one built before their
// last change would link and run the old host, its tests green; an installed library has no sources beside it.
// Every `-l` of that line is linked as the line's directories hold it: a shared library dynamically, its files linked
// into OUT_DIR/dylib - a search path inside the target directory, which cargo puts on the loader path of `cargo run`
// and `cargo test` - a static archive alone statically, and any other (the system's) dynamically.
// For an MSVC target (the target decides, nothing else) the library is `crymbleui.lib`, default directory
// `host/bin/<profile>-msvc`, and its `.link` is the line the compiler prints for that target (`link_msvc`).
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[path = "generator.rs"]
#[allow(
    dead_code,
    reason = "the parsed dump's fields are read by the crate's test decoder too"
)]
mod generator;
#[path = "msvc_link.rs"]
mod msvc_link;

const DUMP: &str = "vocab.txt";

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let dump = manifest.join(DUMP);
    println!("cargo:rerun-if-changed={}", dump.display());
    println!("cargo:rerun-if-changed=generator.rs");
    println!("cargo:rerun-if-changed=msvc_link.rs");
    let text = std::fs::read_to_string(&dump).unwrap_or_else(|e| fail(&format!("the dump {}: {e}", dump.display())));
    let code = generator::generate(&text).unwrap_or_else(|e| fail(&format!("the dump {}: {e}", dump.display())));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("crymbleui.rs"), code).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));
    let dir = library_dir(&manifest);
    handshake(&dir, &text);
    link(&dir, &out);
}

fn fail(message: &str) -> ! {
    panic!("crymbleui: {message}")
}

fn library_dir(manifest: &Path) -> PathBuf {
    println!("cargo:rerun-if-env-changed=CRYMBLEUI_LIB_DIR");
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".into());
    let make = build_advice(&profile);
    let installed = std::env::var("CRYMBLEUI_LIB_DIR").map(PathBuf::from);
    let in_repository = installed.is_err();
    let (file, dir_name) = if msvc() {
        ("crymbleui.lib", format!("{profile}-msvc"))
    } else {
        ("libcrymbleui.a", profile.clone())
    };
    let dir = installed.unwrap_or_else(|_| manifest.join("../../host/bin").join(dir_name));
    if !dir.join(file).is_file() {
        fail(&format!(
            "no crymbleui library in {}: {make} (or set CRYMBLEUI_LIB_DIR to a directory \
             holding {file}, libcrymbleui.link and libcrymbleui.vocab)",
            dir.display()
        ));
    }
    if in_repository {
        newer_than_its_sources(&dir.join(file), &manifest.join("../../host"), &make);
    }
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
    let file = if msvc() { "crymbleui.lib" } else { "libcrymbleui.a" };
    println!("cargo:rerun-if-changed={}", dir.join(file).display());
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
    let static_crt = std::env::var("CARGO_CFG_TARGET_FEATURE").is_ok_and(|f| f.split(',').any(|f| f == "crt-static"));
    let link = msvc_link::read_msvc_line(line, static_crt)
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
