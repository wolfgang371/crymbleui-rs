// How a link line the Crystal compiler printed (`--cross-compile`, or `--verbose`) is read for cargo. Two forms:
//   POSIX: `cc <obj> -o <out> -rdynamic -L<dir> -l<name> ...`
//   MSVC:  `<cl.exe> /nologo <obj> /Fe<out> /link /LIBPATH:<dir> "/DEBUG:FULL /PDBALTPATH:%_PDB%" <name>.lib ...`
//          (a library may come as a full path, `C:\dir\gc-dynamic.lib`, which is what a non-cross `--verbose` prints)
// Every word is accounted for: a search directory, a library, a linker argument passed on, or one left out (cargo
// makes its own debug info, output name and entry). Tests: `rustc --edition 2024 --test link_line.rs`.

#[derive(Debug, PartialEq)]
pub enum Word {
    Search(String),
    Lib(String),
    Arg(String),
    Left(String),
}

pub fn read(line: &str, msvc: bool) -> Result<Vec<Word>, String> {
    if msvc {
        read_msvc(line)
    } else {
        Ok(read_posix(line))
    }
}

fn read_posix(line: &str) -> Vec<Word> {
    let mut words = Vec::new();
    for w in line.split_whitespace().skip(1) {
        let word = if let Some(d) = w.strip_prefix("-L") {
            Word::Search(d.to_string())
        } else if let Some(l) = w.strip_prefix("-l") {
            Word::Lib(l.to_string())
        } else {
            Word::Left(w.to_string())
        };
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

fn read_msvc(line: &str) -> Result<Vec<Word>, String> {
    let tokens = split_windows(line);
    let Some(at) = tokens.iter().position(|t| t.eq_ignore_ascii_case("/link")) else {
        return Err(format!("no `/link` in the line: {line}"));
    };
    let mut words = Vec::new();
    for t in &tokens[at + 1..] {
        let upper = t.to_ascii_uppercase();
        let word = if t.starts_with('@') {
            return Err(format!(
                "the line names a response file ({t}): read it instead"
            ));
        } else if let Some(d) = upper
            .strip_prefix("/LIBPATH:")
            .map(|_| &t["/LIBPATH:".len()..])
        {
            Word::Search(d.to_string())
        } else if upper.ends_with(".LIB") {
            let file = &t[..t.len() - 4];
            match file.rfind(['\\', '/']) {
                Some(i) => {
                    push(&mut words, Word::Search(file[..i].to_string()));
                    Word::Lib(file[i + 1..].to_string())
                }
                None => Word::Lib(file.to_string()),
            }
        } else if upper.starts_with("/STACK:") {
            Word::Arg(t.clone())
        } else {
            Word::Left(t.clone())
        };
        push(&mut words, word);
    }
    Ok(words)
}

fn push(words: &mut Vec<Word>, word: Word) {
    if !words.contains(&word) {
        words.push(word);
    }
}

// Words as the Windows command line splits them, for what the compiler prints: whitespace separates outside double
// quotes, the quotes themselves go (a backslash is an ordinary character in these paths)
fn split_windows(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in line.trim().chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    tokens.push(std::mem::take(&mut current));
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
        tokens.push(current);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msvc_cross_compile_line() {
        let line = r#""C:\Program Files\VS\bin\Hostx64\x64\cl.exe" /nologo toy.obj /Fetoy /link "/LIBPATH:C:\Program Files\VS\lib\x64" /DEBUG:FULL /PDBALTPATH:%_PDB% /INCREMENTAL:NO /STACK:0x800000 /LIBPATH:C:\crystal\lib gc.lib "pcre2-8.lib" ucrt.lib gc.lib"#;
        assert_eq!(
            read(line, true).unwrap(),
            vec![
                Word::Search(r"C:\Program Files\VS\lib\x64".into()),
                Word::Left("/DEBUG:FULL".into()),
                Word::Left("/PDBALTPATH:%_PDB%".into()),
                Word::Left("/INCREMENTAL:NO".into()),
                Word::Arg("/STACK:0x800000".into()),
                Word::Search(r"C:\crystal\lib".into()),
                Word::Lib("gc".into()),
                Word::Lib("pcre2-8".into()),
                Word::Lib("ucrt".into()),
            ]
        );
    }

    #[test]
    fn msvc_full_path_library() {
        let line = r#"cl.exe /nologo t.obj /Fet /link "C:\crystal\gc-dynamic.lib" kernel32.lib"#;
        assert_eq!(
            read(line, true).unwrap(),
            vec![
                Word::Search(r"C:\crystal".into()),
                Word::Lib("gc-dynamic".into()),
                Word::Lib("kernel32".into())
            ]
        );
    }

    #[test]
    fn msvc_refuses_what_it_cannot_read() {
        assert!(read("cc toy.o -lgc", true).is_err());
        assert!(
            read(
                r#"cl.exe /nologo t.obj /link @C:\tmp\linker_args.txt"#,
                true
            )
            .is_err()
        );
    }

    #[test]
    fn posix_line() {
        let line = "cc toy.o -o toy  -rdynamic -L/opt/crystal/lib -lgc -lpthread -lgc";
        assert_eq!(
            read(line, false).unwrap(),
            vec![
                Word::Left("toy.o".into()),
                Word::Left("-o".into()),
                Word::Left("toy".into()),
                Word::Left("-rdynamic".into()),
                Word::Search("/opt/crystal/lib".into()),
                Word::Lib("gc".into()),
                Word::Lib("pthread".into()),
            ]
        );
    }
}
