// The reading of an MSVC link line (build.rs's `link_msvc`), pure: included into build.rs and into the crate's tests,
// as generator.rs is.
//
// The line is `cl.exe /nologo <object> /Fe<out> /link <option>... /LIBPATH:<dir>... <name>.lib...` (a library may
// come as a full path): its directories become search paths, its libraries are linked by name, in lower case - Windows
// ignores the case of a file name, and a copy of the Windows SDK on a case-sensitive file system holds the lower-case
// names (the line spells `DbgHelp.lib`) -; `/DEFAULTLIB:<name>` is such a library too. A library's build script cannot
// pass a linker option to a dependent's binary, so the options the compiler writes into every line are left, as none
// is needed there (`/DEBUG`, `/PDBALTPATH`, `/INCREMENTAL`, `/STACK`), and any other option or word is refused, named:
// dropped, it would change the program unseen (`/NODEFAULTLIB:libcmt.lib`, `/WHOLEARCHIVE:x.lib`, `/SUBSYSTEM`, an
// object file). `/STACK:0x800000` is the compiler's own for every Windows
// program (8 MiB for the main thread, where a Crystal program runs); in this library the main thread only starts the
// runtime and waits, and crymbleui and every callback run on its GUI thread's own stack, which Crystal allocates at
// 8 MiB itself - so a Rust program keeps its main thread's 1 MiB. The system's libraries come from the linker's own
// search path (`LIB`). The C runtime is the line's: `libucrt` (the library built with `--static`, the static C
// runtime) needs a program built with `-C target-feature=+crt-static`, `ucrt` one without; a mismatch is refused
// here, named, before the linker reports it as symbols defined twice. The build script sees only the flags of rustc
// (RUSTFLAGS): rustdoc compiles and links the doctests with its own (RUSTDOCFLAGS), so `+crt-static` belongs in both;
// a doctest without it is linked with both C runtimes and fails as symbols defined twice, which nothing here can see.

/// What the line asks of the program's link: the search paths in the line's order, the libraries by name (lower case,
/// each once, in the order of their first appearance).
#[derive(Debug, PartialEq)]
pub struct MsvcLink {
    pub search: Vec<String>,
    pub libs: Vec<String>,
}

/// The line read; `static_crt`: the program is built with `+crt-static`. An error is a sentence naming the cause.
pub fn read_msvc_line(line: &str, static_crt: bool) -> Result<MsvcLink, String> {
    let words = split_windows(line);
    let Some(at) = words.iter().position(|w| w.eq_ignore_ascii_case("/link")) else {
        return Err(format!("no `/link` in the line: {line}"));
    };
    let mut link = MsvcLink {
        search: Vec::new(),
        libs: Vec::new(),
    };
    for w in &words[at + 1..] {
        let (option, value) = match option(w) {
            Some((name, value)) => (Some(name.to_ascii_lowercase()), value),
            None => (None, w.as_str()),
        };
        match option.as_deref() {
            Some("libpath") => link.search.push(value.to_string()),
            Some("debug" | "pdbaltpath" | "incremental" | "stack") => {}
            Some("defaultlib") | None => {
                let lower = value.to_ascii_lowercase();
                let file = match lower.strip_suffix(".lib") {
                    Some(file) => file,
                    None if option.is_some() => &lower,
                    None => return Err(refused(w)),
                };
                let name = match file.rfind(['\\', '/']) {
                    Some(i) => {
                        link.search.push(value[..i].to_string());
                        &file[i + 1..]
                    }
                    None => file,
                };
                if !link.libs.iter().any(|l| l == name) {
                    link.libs.push(name.to_string());
                }
            }
            Some(_) => return Err(refused(w)),
        }
    }
    check_c_runtime(&link.libs, static_crt)?;
    Ok(link)
}

/// The C runtime the libraries name against the program's (`static_crt`: built with `+crt-static`): `libucrt` (the
/// static C runtime) needs `+crt-static`, `ucrt` (the dynamic one) needs it absent. `libs`: lower case, without `.lib`
/// (a prebuilt engine's description is checked by its system libraries' names, the same way).
pub fn check_c_runtime(libs: &[String], static_crt: bool) -> Result<(), String> {
    let has = |name: &str| libs.iter().any(|l| l == name);
    if has("libucrt") && !static_crt {
        return Err(
            "the library links the static C runtime (libucrt, built with --static): build the program with \
             `-C target-feature=+crt-static` - once per project, two lines in its .cargo/config.toml:\n\
             [target.x86_64-pc-windows-msvc]\nrustflags = [\"-C\", \"target-feature=+crt-static\"]\n\
             (or RUSTFLAGS), and the doctests too (RUSTDOCFLAGS, or `build.rustdocflags` in cargo's config: rustdoc \
             reads no RUSTFLAGS)"
                .into(),
        );
    }
    if has("ucrt") && static_crt {
        return Err(
            "the library links the dynamic C runtime (ucrt): build the program without `+crt-static`, or the \
             library with --static"
                .into(),
        );
    }
    Ok(())
}

// A linker option (`/NAME` or `/NAME:value`, `-` for `/` too): its name without the sign, and its value. A word whose
// part before the first `:` holds anything but letters after the sign is a file - `/deps/lib/gc.lib` too.
fn option(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once(':').unwrap_or((word, ""));
    let letters = name.strip_prefix(['/', '-'])?;
    (!letters.is_empty() && letters.bytes().all(|b| b.is_ascii_alphabetic())).then_some((letters, value))
}

fn refused(word: &str) -> String {
    format!(
        "`{word}` in the line: a library's build script cannot hand a linker option to the program's link (only its \
         search paths and libraries), and dropped it would change the program unseen; add it to the program's own \
         link (`-C link-arg`) and remove it from the line"
    )
}

/// The words of a Windows command line as the compiler prints it: whitespace separates outside double quotes, the
/// quotes themselves go (a backslash is an ordinary character in its paths)
pub fn split_windows(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut any) = (false, false);
    for c in line.trim().chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any {
                    words.push(std::mem::take(&mut current));
                    any = false;
                }
            }
            c => {
                current.push(c);
                any = true;
            }
        }
    }
    if any {
        words.push(current);
    }
    words
}
