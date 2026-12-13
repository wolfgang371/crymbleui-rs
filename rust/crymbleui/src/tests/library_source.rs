// Where the build script takes the library from (library_source.rs, build.rs's `main`), and the reading of a prebuilt
// engine's link description (host/docs/link_description.md): the cargo directives it gives, and what it refuses.
use crate::library_source::{
    Line, Source, directives, engine_cfgs, engine_variable, incomplete_engine, read_description, source, system_names,
};
use std::path::PathBuf;

const LINUX: &str = "x86_64-unknown-linux-gnu";

fn dir(s: &str) -> Option<PathBuf> {
    Some(PathBuf::from(s))
}

#[test]
fn crymbleui_lib_dir_wins_over_the_repository_and_the_engine_crate() {
    for (packaged, host) in [(false, true), (true, true), (true, false), (false, false)] {
        assert_eq!(
            source(dir("/built"), packaged, host, dir("/engine"), LINUX),
            Ok(Source::Installed(PathBuf::from("/built"))),
            "packaged {packaged}, host/Makefile {host}"
        );
    }
}

#[test]
fn in_its_repository_the_crate_builds_the_library_there_and_never_reads_the_engine_crate() {
    // the repository: no Cargo.toml.orig beside the manifest, ../../host/Makefile there (a git dependency too)
    assert_eq!(source(None, false, true, dir("/engine"), LINUX), Ok(Source::Repository));
    assert_eq!(source(None, false, true, None, LINUX), Ok(Source::Repository));
}

#[test]
fn a_packaged_crate_links_its_engine_crate_whatever_lies_around_it() {
    // packaged: cargo wrote Cargo.toml.orig (a host/Makefile two levels up is somebody else's)
    assert_eq!(
        source(None, true, true, dir("/engine"), LINUX),
        Ok(Source::Prebuilt(PathBuf::from("/engine")))
    );
    assert_eq!(
        source(None, true, false, dir("/engine"), LINUX),
        Ok(Source::Prebuilt(PathBuf::from("/engine")))
    );
    // a copy of the crate without its repository around it
    assert_eq!(
        source(None, false, false, dir("/engine"), LINUX),
        Ok(Source::Prebuilt(PathBuf::from("/engine")))
    );
}

#[test]
fn a_target_without_an_engine_crate_is_told_the_next_step() {
    let e = source(None, true, false, None, "aarch64-apple-darwin").unwrap_err();
    assert!(e.contains("aarch64-apple-darwin"), "{e}");
    assert!(e.contains("CRYMBLEUI_LIB_DIR"), "{e}");
    assert!(e.contains("Building the engine"), "{e}");
}

#[test]
fn the_engine_crates_directory_comes_in_the_variable_cargo_derives_from_its_links_value() {
    // links = "crymbleui-engine-x86_64-unknown-linux-gnu": cargo's DEP_<links>_<key>, upper case, `-` as `_`
    assert_eq!(
        engine_variable(LINUX),
        "DEP_CRYMBLEUI_ENGINE_X86_64_UNKNOWN_LINUX_GNU_DIR"
    );
    assert_eq!(
        engine_variable("x86_64-pc-windows-msvc"),
        "DEP_CRYMBLEUI_ENGINE_X86_64_PC_WINDOWS_MSVC_DIR"
    );
}

#[test]
fn a_description_gives_each_archive_unbundled_and_each_system_library_by_its_runtime_name() {
    let text = "# written by the release\nstatic libcsfml-graphics-s.a\n\nstatic libgc.a\nsystem libX11.so.6\n  system \
                libstdc++.so.6  \n";
    let lines = read_description(text).unwrap();
    assert_eq!(
        lines,
        vec![
            Line::Static("libcsfml-graphics-s.a".into()),
            Line::Static("libgc.a".into()),
            Line::System("libX11.so.6".into()),
            Line::System("libstdc++.so.6".into()),
        ]
    );
    assert_eq!(
        directives(&lines),
        vec![
            "cargo:rustc-link-lib=static:-bundle,+verbatim=libcsfml-graphics-s.a",
            "cargo:rustc-link-lib=static:-bundle,+verbatim=libgc.a",
            "cargo:rustc-link-lib=dylib:+verbatim=libX11.so.6",
            "cargo:rustc-link-lib=dylib:+verbatim=libstdc++.so.6",
        ]
    );
}

#[test]
fn a_windows_description_names_its_libraries_as_files_too() {
    let lines = read_description("static sfml-graphics.lib\nsystem advapi32.lib\nsystem libucrt.lib\n").unwrap();
    assert_eq!(
        directives(&lines),
        vec![
            "cargo:rustc-link-lib=static:-bundle,+verbatim=sfml-graphics.lib",
            "cargo:rustc-link-lib=dylib:+verbatim=advapi32.lib",
            "cargo:rustc-link-lib=dylib:+verbatim=libucrt.lib",
        ]
    );
    // the system libraries' names as the C runtime check reads them: lower case, without `.lib`
    assert_eq!(
        system_names(&read_description("system LibUCRT.lib\nsystem x.so.6\n").unwrap()),
        ["libucrt", "x.so.6"]
    );
}

#[test]
fn a_line_that_is_not_one_of_the_two_kinds_is_refused_with_its_number() {
    let e = read_description("static libgc.a\ndynamic libX11.so.6\n").unwrap_err();
    assert!(e.contains("line 2") && e.contains("dynamic libX11.so.6"), "{e}");
    let e = read_description("static\n").unwrap_err();
    assert!(e.contains("line 1"), "{e}");
    let e = read_description("system two words\n").unwrap_err();
    assert!(e.contains("line 1") && e.contains("two words"), "{e}");
}

#[test]
fn an_archive_lies_beside_the_description() {
    for bad in [
        "static ../libgc.a",
        "static lib/libgc.a",
        "static C:\\deps\\gc.lib",
        "system /usr/lib/libX11.so.6",
    ] {
        let e = read_description(bad).unwrap_err();
        assert!(e.contains("a file name, no directory"), "{bad}: {e}");
    }
}

#[test]
fn a_description_naming_nothing_is_refused() {
    let e = read_description("# only a comment\n\n").unwrap_err();
    assert!(e.contains("names no library"), "{e}");
}

#[test]
fn an_incomplete_published_engine_is_reported_not_rebuilt() {
    // a package (cargo wrote Cargo.toml.orig into it): nothing a build can repair - report it, use another version
    let published = incomplete_engine(true, "https://example.org/crymbleui-rs");
    assert!(published.contains("https://example.org/crymbleui-rs"), "{published}");
    assert!(published.contains("another crymbleui version"), "{published}");
    assert!(!published.contains("cargo clean"), "{published}");
    // a local directory (a path dependency): its engine/ is filled by tools/engine-set.sh
    let local = incomplete_engine(false, "https://example.org/crymbleui-rs");
    assert!(local.contains("tools/engine-set.sh"), "{local}");
    assert!(local.contains("CRYMBLEUI_LIB_DIR"), "{local}");
    assert!(!local.contains("cargo clean"), "{local}");
}

#[test]
fn the_engines_cargo_gave_the_build_are_named_by_their_crates_suffix() {
    let vars = [
        "PATH",
        "DEP_CRYMBLEUI_ENGINE_X86_64_UNKNOWN_LINUX_GNU_DIR",
        "DEP_OTHER_DIR",
        "DEP_CRYMBLEUI_ENGINE_X86_64_PC_WINDOWS_MSVC_DIR",
        "DEP_CRYMBLEUI_ENGINE_X86_64_PC_WINDOWS_MSVC_LIB",
    ]
    .map(String::from);
    assert_eq!(
        engine_cfgs(vars),
        ["x86_64_pc_windows_msvc", "x86_64_unknown_linux_gnu"]
    );
    // the variable the build script reads for a target names the same engine as the crate's Rust name
    for target in [
        "x86_64-unknown-linux-gnu",
        "x86_64-pc-windows-msvc",
        "x86_64-unknown-linux-gnux32",
    ] {
        assert_eq!(engine_cfgs([engine_variable(target)]), [target.replace('-', "_")]);
    }
    assert!(engine_cfgs(["DEP_CRYMBLEUI_ENGINE__DIR".to_string()]).is_empty());
}
