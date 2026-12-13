// The reading of an MSVC link line (msvc_link.rs, build.rs's MSVC branch): what reaches cargo as search paths and
// libraries, and what is refused, named.
use crate::msvc_link::{MsvcLink, check_c_runtime, read_msvc_line, split_windows};

// A real line: the compiler's output for the release library built with --static for x86_64-pc-windows-msvc, with the
// SFML directories appended as the build appends them; only the directories are neutral ones
const REAL: &str = "cl.exe /nologo /build/target/release/library.obj /Fe/build/target/release/library /link \
    /DEBUG:FULL /PDBALTPATH:%_PDB% /INCREMENTAL:NO /STACK:0x800000 /LIBPATH:/deps/crystal-win/lib advapi32.lib \
    opengl32.lib user32.lib winmm.lib gdi32.lib freetype.lib sfml-graphics.lib sfml-window.lib sfml-system.lib \
    csfml-graphics.lib csfml-window.lib csfml-system.lib pcre2-8.lib gc.lib ntdll.lib iconv.lib advapi32.lib \
    libvcruntime.lib shell32.lib ole32.lib ws2_32.lib kernel32.lib legacy_stdio_definitions.lib DbgHelp.lib \
    libucrt.lib /LIBPATH:/src/crymbleui/locallib/sfml3/lib/win32 /LIBPATH:/src/crymbleui/locallib/csfml3/lib/win32\n";

fn strings(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_real_line_gives_its_directories_and_each_library_once_in_lower_case() {
    let link = read_msvc_line(REAL, true).unwrap();
    assert_eq!(
        link,
        MsvcLink {
            search: strings(&[
                "/deps/crystal-win/lib",
                "/src/crymbleui/locallib/sfml3/lib/win32",
                "/src/crymbleui/locallib/csfml3/lib/win32"
            ]),
            libs: strings(&[
                "advapi32",
                "opengl32",
                "user32",
                "winmm",
                "gdi32",
                "freetype",
                "sfml-graphics",
                "sfml-window",
                "sfml-system",
                "csfml-graphics",
                "csfml-window",
                "csfml-system",
                "pcre2-8",
                "gc",
                "ntdll",
                "iconv",
                "libvcruntime",
                "shell32",
                "ole32",
                "ws2_32",
                "kernel32",
                "legacy_stdio_definitions",
                "dbghelp",
                "libucrt"
            ]),
        }
    );
}

#[test]
fn quotes_keep_a_path_with_spaces_whole_and_go() {
    assert_eq!(
        split_windows(r#" a  /LIBPATH:"C:\a b\lib\win32" "C:\x y\z.lib" "" b "#),
        strings(&["a", r"/LIBPATH:C:\a b\lib\win32", r"C:\x y\z.lib", "", "b"])
    );
    let line = r#"cl.exe /nologo "C:\o d\library.obj" /link /LIBPATH:"C:\a b\lib\win32" "C:\x y\Foo Bar.lib" x.lib"#;
    let link = read_msvc_line(line, false).unwrap();
    assert_eq!(link.search, strings(&[r"C:\a b\lib\win32", r"C:\x y"]));
    assert_eq!(link.libs, strings(&["foo bar", "x"]));
}

#[test]
fn case_is_ignored_in_options_and_library_names() {
    let link = read_msvc_line(
        r"cl.exe a.obj /LINK /libpath:C:\L DbgHelp.LIB dbghelp.lib /LibPath:D:\M",
        false,
    )
    .unwrap();
    assert_eq!(link.search, strings(&[r"C:\L", r"D:\M"]));
    assert_eq!(link.libs, strings(&["dbghelp"]));
}

#[test]
fn a_full_path_library_gives_its_directory_and_its_name() {
    let link = read_msvc_line(
        r"cl.exe a.obj /link C:\SDK\Lib\GC.lib /deps/lib/pcre2-8.lib gc.lib",
        false,
    )
    .unwrap();
    assert_eq!(link.search, strings(&[r"C:\SDK\Lib", "/deps/lib"]));
    assert_eq!(link.libs, strings(&["gc", "pcre2-8"]));
}

#[test]
fn only_the_words_after_link_are_read_and_a_line_without_it_is_refused() {
    let link = read_msvc_line("cl.exe /nologo before.lib /link after.lib", false).unwrap();
    assert_eq!(link.libs, strings(&["after"]));
    let e = read_msvc_line("cl.exe /nologo a.obj x.lib", false).unwrap_err();
    assert!(e.contains("no `/link`"), "{e}");
}

#[test]
fn a_c_runtime_other_than_the_programs_is_refused_by_name() {
    let e = read_msvc_line("cl /link libucrt.lib", false).unwrap_err();
    assert!(
        e.contains("static C runtime (libucrt") && e.contains("+crt-static"),
        "{e}"
    );
    // the doctests are linked by rustdoc, which reads its own flags: the advice names them
    assert!(e.contains("RUSTDOCFLAGS"), "{e}");
    // the setting a project makes once, written out as it goes into its .cargo/config.toml
    assert!(
        e.contains("[target.x86_64-pc-windows-msvc]\nrustflags = [\"-C\", \"target-feature=+crt-static\"]"),
        "{e}"
    );
    // a prebuilt engine's description is checked the same way, by the names of its system libraries
    assert_eq!(check_c_runtime(&strings(&["advapi32", "libucrt"]), false), Err(e));
    assert!(check_c_runtime(&strings(&["advapi32", "libucrt"]), true).is_ok());
    let e = read_msvc_line("cl /link UCRT.lib", true).unwrap_err();
    assert!(e.contains("dynamic C runtime (ucrt)"), "{e}");
    assert!(read_msvc_line("cl /link libucrt.lib", true).is_ok());
    assert!(read_msvc_line("cl /link ucrt.lib", false).is_ok());
}

#[test]
fn the_compilers_own_options_are_left() {
    let link = read_msvc_line(
        "cl /link /DEBUG:FULL /debug /PDBALTPATH:%_PDB% /INCREMENTAL:NO /STACK:0x800000",
        false,
    );
    assert_eq!(
        link,
        Ok(MsvcLink {
            search: vec![],
            libs: vec![]
        })
    );
}

#[test]
fn a_default_library_option_is_a_library() {
    let link = read_msvc_line(
        r"cl /link /DEFAULTLIB:Foo.lib /defaultlib:bar /DEFAULTLIB:C:\L\baz.lib",
        false,
    )
    .unwrap();
    assert_eq!(link.search, strings(&[r"C:\L"]));
    assert_eq!(link.libs, strings(&["foo", "bar", "baz"]));
}

#[test]
fn any_other_option_or_word_is_refused_naming_the_word() {
    for word in [
        "/NODEFAULTLIB:libcmt.lib",
        "/NODEFAULTLIB",
        "/WHOLEARCHIVE:x.lib",
        "/SUBSYSTEM:WINDOWS",
        "/ENTRY:wWinMainCRTStartup",
        "-nodefaultlib:libcmt.lib",
        "extra.obj",
    ] {
        let e = read_msvc_line(&format!("cl /link a.lib {word} b.lib"), false).unwrap_err();
        assert!(e.contains(&format!("`{word}`")), "{word}: {e}");
    }
}
