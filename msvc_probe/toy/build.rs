// Links the toy's Crystal object: TOY_LIB_DIR holds its library (`libtoy.a`, or `toy.lib` for MSVC) and `toy.link`,
// the link line the Crystal compiler printed for it. The line's libraries are linked as cargo's `dylib` kind (the
// linker takes a static or an import library alike), its search directories as native search paths, `/STACK:` passed
// to the binary. Every word is reported (`cargo:warning`), so a CI log shows how the line was read.
#[path = "link_line.rs"]
mod link_line;

use link_line::Word;

fn main() {
    println!("cargo:rerun-if-env-changed=TOY_LIB_DIR");
    println!("cargo:rerun-if-changed=link_line.rs");
    let dir = std::env::var("TOY_LIB_DIR").unwrap_or_else(|_| {
        panic!("set TOY_LIB_DIR to the directory of the toy's library and toy.link")
    });
    let file = std::path::Path::new(&dir).join("toy.link");
    println!("cargo:rerun-if-changed={}", file.display());
    let line = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let words = link_line::read(&line, msvc).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    println!(
        "cargo:warning=toy link: the line read as {}",
        if msvc { "MSVC" } else { "POSIX" }
    );
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=static:+whole-archive=toy");
    for w in words {
        match w {
            Word::Search(d) => {
                println!("cargo:warning=toy link: search {d}");
                println!("cargo:rustc-link-search=native={d}");
            }
            Word::Lib(l) => {
                println!("cargo:warning=toy link: library {l}");
                println!("cargo:rustc-link-lib=dylib={l}");
            }
            Word::Arg(a) => {
                println!("cargo:warning=toy link: argument {a}");
                println!("cargo:rustc-link-arg-bins={a}");
            }
            Word::Left(w) => println!("cargo:warning=toy link: left out {w}"),
        }
    }
}
