// THE PORT SWEEP: every port of `ports::each_port` is played by its steps file (`steps/<port>.steps`) through
// `Headless`, and at every `snap` compared with what its ORIGINAL showed when the same steps file played it, unchanged,
// in crymbleui (`host/tools/golden.cr`, written by `make -C host golden`): the same widget tree (path ids in tree
// order, the window's title and size, the quits the app asked for, ` not resizable` when asked), 0 differing pixels
// AND the same text drawn since the snap before (strings and sizes) AND the same images drawn since the snap before (each one's identity - its key,
// for embedded bytes with their size and digest -, rect and tint: headless draws no image pixel). One verdict per port - identical, differs at a snap (the tree's first difference, how many pixels, where,
// which strings), could not run (why) - and once per run what the port PRINTED (its stdout) against what the original
// printed (golden.cr's `stdout`): so each port is played in a child process of this test (`harness = false`), the
// child's stdout being the port's own; and at each snap the builds the app made since the first snap, the port's
// against the original's (golden.cr's `<n>.builds`): equal, or the port differs (the counts at the first snap differ by
// the start: the boundary's first build gives the window's size, a port builds once more there - and tutorial_30 twice,
// its clock's first tick). The test fails unless every port is identical.
// `SWEEP=tutorial_05,todo cargo test -p ports --test sweep` plays only those. Before the ports, the staleness check of
// the goldens' copies (`stale_inputs`) is tested on a tree of its own.
//
// The steps language is `host/tools/golden.cr`'s (its header has it in full), and only golden.cr reads it: it writes
// the steps as it read them into the goldens (`acts`), and the sweep plays that file once the steps file is the one
// the goldens were made from.

use crymbleui::testing::{self, Headless};
use crymbleui::{App, Color, Reader, Rect, Wire};
use ports::{pixel_difference, window_width};
use std::fmt::Write as _;
use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

// ---- the acts: the steps as golden.cr read them ----

enum Act {
    Original(String),
    // a click at the target's centre, or at a point from its top left corner
    Click(String, Option<(f64, f64)>),
    Type(String, String),
    Wheel(String, f64),
    Press(String),
    Advance(Duration),
    // a target no act reaches, and the original's refusal of a click on it (its centre shows another widget)
    Covered(String, String),
    // a drag from a source onto a target
    Drag(String, String),
    // a drag onto a target that refuses it, and the original's refusal
    DragRefused(String, String, String),
    // a drag held from a source over a target, until its release
    Hold(String, String),
    Release,
    // the pointer moved onto a target
    Hover(String),
    // the window's close button (no target), or a window panel's
    Close(String),
    Snap,
}

// One step: its line in the steps file and its act
struct Step {
    line: usize,
    act: Act,
}

// The goldens' `acts` file: one step a line, `<line>\t<verb>\t<target>\t<argument>`; None when it is not one
fn acts(text: &str) -> Option<Vec<Step>> {
    let step = |l: &str| {
        let mut f = l.splitn(4, '\t');
        let (line, verb, target, arg) = (f.next()?.parse().ok()?, f.next()?, f.next()?, f.next()?);
        let (t, a) = (target.to_string(), arg.to_string());
        let act = match verb {
            "original" => Act::Original(a),
            "click" => Act::Click(
                t,
                match arg.split_once(' ') {
                    None if arg.is_empty() => None,
                    Some((x, y)) => Some((x.parse().ok()?, y.parse().ok()?)),
                    None => return None,
                },
            ),
            "type" => Act::Type(t, a),
            "wheel" => Act::Wheel(t, arg.parse().ok()?),
            "press" => Act::Press(a),
            "advance" => Act::Advance(Duration::try_from_secs_f64(arg.parse().ok()?).ok()?),
            "covered" => Act::Covered(t, a),
            "drag" => Act::Drag(t, a),
            "drag-refused" => {
                let (onto, refusal) = arg.split_once('\t').unwrap_or((arg, ""));
                Act::DragRefused(t, onto.to_string(), refusal.to_string())
            }
            "close" => Act::Close(t),
            "hold" => Act::Hold(t, a),
            "release" => Act::Release,
            "hover" => Act::Hover(t),
            "snap" => Act::Snap,
            _ => return None,
        };
        Some(Step { line, act })
    };
    let steps: Vec<Step> = text.lines().map(step).collect::<Option<_>>()?;
    matches!(steps.first()?.act, Act::Original(_)).then_some(steps)
}

// ---- the verdicts ----

enum Verdict {
    // the builds at each snap, the port's and the original's: the builds the steps made equal (checked at each snap)
    Identical { snaps: usize, builds: Vec<(u64, u64)> },
    Differs { snap: usize, line: usize, what: String },
    CouldNotRun(String),
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::Identical { snaps, builds } => {
                // the original's builds at each snap, and how many more the port's start made (the boundary's first
                // build gives the window's size: one more)
                let at: Vec<String> = builds.iter().map(|b| b.1.to_string()).collect();
                let more = builds.first().map_or(0, |b| b.0 as i64 - b.1 as i64);
                write!(
                    f,
                    "identical ({snaps} snaps; builds at each snap {}, the port's start {more:+})",
                    at.join(" ")
                )
            }
            Verdict::Differs { snap, line, what } => write!(f, "DIFFERS at snap {snap} (line {line}): {what}"),
            Verdict::CouldNotRun(why) => write!(f, "COULD NOT RUN: {why}"),
        }
    }
}

// ---- the goldens ----

const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");

// The library's directory (as build.rs finds it); `make -C host golden` writes the goldens into its `golden/`
fn library() -> PathBuf {
    let profile = if cfg!(debug_assertions) { "debug" } else { "release" };
    std::env::var_os("CRYMBLEUI_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(MANIFEST).join("../../host/bin").join(profile))
}

fn make_golden() -> &'static str {
    if cfg!(debug_assertions) {
        "make -C host golden"
    } else {
        "make -C host golden PROFILE=release"
    }
}

crymbleui::data! {
    // One string drawn and its size, as the text log carries it
    struct Drawn { text: String, size: f64 }
}

// The text log as the boundary carries it, as `Headless::text_log` answers it
fn decode_log(b: &[u8]) -> Vec<(String, f64)> {
    let log: Vec<Drawn> = Wire::get(&mut Reader::new(b));
    log.into_iter().map(|d| (d.text, d.size)).collect()
}

crymbleui::data! {
    // One image drawn, as the image log carries it: its identity, the rect it was drawn into, its tint
    struct ImageDrawn { key: String, at: Rect, tint: Color }
}

// The image log as the boundary carries it, as `Headless::image_log` answers it, each draw as the sweep names it
fn decode_images(b: &[u8]) -> Vec<String> {
    let log: Vec<ImageDrawn> = Wire::get(&mut Reader::new(b));
    log.into_iter().map(|d| image(&(d.key, d.at, d.tint))).collect()
}

// One image draw as a verdict names it
fn image((key, at, tint): &(String, Rect, Color)) -> String {
    format!(
        "{key:?} at {},{} {}x{} tint {},{},{},{}",
        at.x, at.y, at.width, at.height, tint.r, tint.g, tint.b, tint.a
    )
}

// What two text logs differ in: the strings only the original drew, those only the port drew (in order), or the order
fn text_difference(original: &[(String, f64)], port: &[(String, f64)]) -> Option<String> {
    let named = |log: &[(String, f64)]| {
        log.iter()
            .map(|d| format!("{:?} at size {}", d.0, d.1))
            .collect::<Vec<_>>()
    };
    difference(&named(original), &named(port), "strings")
}

// What two logs differ in, each entry as a verdict names it: those only the original drew, those only the port drew
// (in order), or the order (`the same <n> <things> in another order`)
fn difference(original: &[String], port: &[String], things: &str) -> Option<String> {
    if original == port {
        return None;
    }
    let only = |a: &[String], b: &[String]| {
        let mut rest = b.to_vec();
        let mut out = Vec::new();
        for d in a {
            match rest.iter().position(|e| e == d) {
                Some(i) => drop(rest.remove(i)),
                None => out.push(d.clone()),
            }
        }
        out
    };
    let (missing, extra) = (only(original, port), only(port, original));
    if missing.is_empty() && extra.is_empty() {
        return Some(format!("the same {} {things} in another order", original.len()));
    }
    let mut s = String::new();
    if !missing.is_empty() {
        write!(s, "only the original drew [{}]", missing.join(", ")).unwrap();
    }
    if !extra.is_empty() {
        let sep = if s.is_empty() { "" } else { "; " };
        write!(s, "{sep}only the port drew [{}]", extra.join(", ")).unwrap();
    }
    Some(s)
}

// What two texts of lines (widget trees, what was printed) differ in: the first line that differs
fn line_difference(original: &str, port: &str) -> Option<String> {
    let (a, b): (Vec<&str>, Vec<&str>) = (original.lines().collect(), port.lines().collect());
    let k = (0..a.len().max(b.len())).find(|&k| a.get(k) != b.get(k))?;
    let line = |t: &[&str]| t.get(k).map_or("nothing".into(), |l| format!("{l:?}"));
    Some(format!(
        "line {}: the original's {}, the port's {}",
        k + 1,
        line(&a),
        line(&b)
    ))
}

// Why the goldens in `dir` cannot vouch for the files they were made from beyond the steps and the original (their
// copies, `inputs/`, against the files of the same paths under `host`) and the fix (`make`: the command that makes
// goldens); None when every copy is its file. Every golden carries `inputs/tools/golden.cr` (the Makefile copies the
// tool always): one without it was made before the copies were kept, or is damaged - stale, and `make` alone makes it
// again only when a file it is made from changed
fn stale_inputs(dir: &Path, host: &Path, make: &str) -> Option<String> {
    let copies = dir.join("inputs");
    if !copies.join("tools/golden.cr").is_file() {
        return Some(format!(
            "stale goldens: {} has no copy of tools/golden.cr (inputs/tools/golden.cr): made before their inputs \
             were kept, or damaged: remove it and run `{make}`",
            dir.display()
        ));
    }
    changed_input(&copies, host, Path::new(""))
        .map(|changed| format!("stale goldens: {changed} changed after they were made: run `{make}`"))
}

// The first file under `copies` (at `rel`) that differs from the file of the same path under `host` (gone counts as
// differing); None when every copy is its file
fn changed_input(copies: &Path, host: &Path, rel: &Path) -> Option<String> {
    let mut entries: Vec<_> = std::fs::read_dir(copies.join(rel)).ok()?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    entries.iter().find_map(|e| {
        let rel = rel.join(e.file_name());
        if e.path().is_dir() {
            return changed_input(copies, host, &rel);
        }
        (std::fs::read(e.path()).ok() != std::fs::read(host.join(&rel)).ok()).then(|| slashed(&rel))
    })
}

// A relative path as the Makefile names it, `/` between its parts on every system (Windows displays `\`)
fn slashed(rel: &Path) -> String {
    let parts: Vec<_> = rel.iter().map(|p| p.to_string_lossy()).collect();
    parts.join("/")
}

// `stale_inputs` on a tree of its own (cargo's scratch directory for tests): the staleness of goldens by their copies
fn stale_inputs_finds_the_changed_or_missing_copy() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stale_inputs");
    let _ = std::fs::remove_dir_all(&root);
    let (dir, host) = (root.join("golden"), root.join("host"));
    for base in [&dir.join("inputs"), &host] {
        for (path, text) in [
            ("tools/golden.cr", "g"),
            ("spec/twins/a.cr", "a"),
            ("spec/support/b.cr", "b"),
        ] {
            std::fs::create_dir_all(base.join(path).parent().unwrap()).unwrap();
            std::fs::write(base.join(path), text).unwrap();
        }
    }
    let stale = |dir: &Path| stale_inputs(dir, &host, "make");
    let no_tool = |dir: &Path| {
        Some(format!(
            "stale goldens: {} has no copy of tools/golden.cr (inputs/tools/golden.cr): made before their inputs \
             were kept, or damaged: remove it and run `make`",
            dir.display()
        ))
    };
    let changed = |file: &str| {
        Some(format!(
            "stale goldens: {file} changed after they were made: run `make`"
        ))
    };
    assert_eq!(stale(&dir), None, "every copy is its file");
    let none = root.join("none");
    assert_eq!(stale(&none), no_tool(&none), "no copies: older or damaged goldens");
    std::fs::write(host.join("spec/support/b.cr"), "b, changed").unwrap();
    assert_eq!(stale(&dir), changed("spec/support/b.cr"), "a helper file changed");
    std::fs::write(host.join("spec/support/b.cr"), "b").unwrap();
    std::fs::remove_file(host.join("spec/twins/a.cr")).unwrap();
    assert_eq!(stale(&dir), changed("spec/twins/a.cr"), "a file gone");
    std::fs::write(host.join("spec/twins/a.cr"), "a").unwrap();
    std::fs::remove_file(dir.join("inputs/tools/golden.cr")).unwrap();
    assert_eq!(stale(&dir), no_tool(&dir), "the tool's copy gone, the others there");
    std::fs::remove_dir_all(&root).unwrap();
}

// ---- one port ----

// The message of a caught panic (a refused act: "crymbleui: <the library's message>")
fn message(p: &(dyn std::any::Any + Send)) -> String {
    let m = p
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "a panic without a message".into());
    m.strip_prefix("crymbleui: ").map(str::to_string).unwrap_or(m)
}

fn act<A: App>(ui: &mut Headless<A>, act: &Act) {
    match act {
        Act::Original(_) => {}
        Act::Click(t, None) => ui.click(t),
        Act::Click(t, Some((x, y))) => ui.click_at(t, *x, *y),
        Act::Type(t, text) => ui.type_text(t, text),
        Act::Wheel(t, notches) => ui.wheel(t, *notches),
        Act::Press(chord) => ui.press(chord),
        Act::Advance(d) => ui.advance(*d),
        // the port's click on it must be refused with the original's words: the same widget covers it at the same place.
        // No words: the original's play ended before this step (its refusal says where)
        Act::Covered(t, refusal) => {
            let original = match refusal.as_str() {
                "" => "the original never played this step".to_string(),
                r => format!("the original's click was refused: {r}"),
            };
            match catch_unwind(AssertUnwindSafe(|| ui.click(t))) {
                Err(p) if !refusal.is_empty() && message(&*p) == *refusal => {}
                Err(p) => panic!("covered {t}: {original}; the port's: {}", message(&*p)),
                Ok(()) => panic!("covered {t}: {original}; the port's click landed"),
            }
        }
        Act::Drag(t, onto) => ui.drag(t, onto),
        Act::Hold(t, over) => ui.hold(t, over),
        Act::Release => ui.release(),
        Act::Hover(t) => ui.hover(t),
        // the port's drop must be refused with the original's words: the same drop target refusing the same type
        Act::DragRefused(t, onto, refusal) => {
            let original = match refusal.as_str() {
                "" => "the original never played this step".to_string(),
                r => format!("the original's drop was refused: {r}"),
            };
            match catch_unwind(AssertUnwindSafe(|| ui.drag(t, onto))) {
                Err(p) if !refusal.is_empty() && message(&*p) == *refusal => {}
                Err(p) => panic!("drag {t} {onto} refused: {original}; the port's: {}", message(&*p)),
                Ok(()) => panic!("drag {t} {onto} refused: {original}; the port's drop landed"),
            }
        }
        Act::Close(t) if t.is_empty() => ui.close(),
        Act::Close(t) => ui.close_panel(t),
        Act::Snap => unreachable!(),
    }
}

// Play port `name` (app `A`) by its steps file and compare every snap with its original's goldens
fn sweep<A: App + Default>(name: &str) -> Verdict {
    let fix = || format!("run `{}`", make_golden());
    let steps_file = Path::new(MANIFEST).join("steps").join(format!("{name}.steps"));
    let Ok(text) = std::fs::read_to_string(&steps_file) else {
        return Verdict::CouldNotRun(format!("no steps file {}", steps_file.display()));
    };
    let dir = library().join("golden").join(name);
    if !dir.join("done").is_file() {
        return Verdict::CouldNotRun(format!("no goldens in {}: {}", dir.display(), fix()));
    }
    // a golden older than the steps file or the original is stale
    if std::fs::read_to_string(dir.join("steps")).ok().as_deref() != Some(&text) {
        return Verdict::CouldNotRun(format!(
            "stale goldens: the steps file changed after they were made: {}",
            fix()
        ));
    }
    // goldens made beside another build of the library (rebuilt after them, or another profile's) are stale
    let stamp = |p: PathBuf| std::fs::read_to_string(p).ok();
    if stamp(dir.join("library")) != stamp(library().join("libcrymbleui.stamp")) {
        return Verdict::CouldNotRun(format!(
            "stale goldens: they were made beside another build of the library: {}",
            fix()
        ));
    }
    // the original's refusal: of the steps file (no acts then), or of a step (the port must refuse it alike)
    let refused = std::fs::read_to_string(dir.join("refused")).ok();
    let steps = match (std::fs::read_to_string(dir.join("acts")).ok(), &refused) {
        (Some(a), _) => match acts(&a) {
            Some(steps) => steps,
            None => return Verdict::CouldNotRun(format!("the goldens' acts are not readable: {}", fix())),
        },
        (None, Some(r)) => return Verdict::CouldNotRun(format!("the steps file: {r}")),
        (None, None) => return Verdict::CouldNotRun(format!("the goldens have no acts: {}", fix())),
    };
    let Act::Original(original) = &steps[0].act else {
        unreachable!("acts() checks it")
    };
    let path = Path::new(MANIFEST)
        .join("../../host")
        .join(original.split(' ').next().unwrap());
    if std::fs::read(dir.join("original")).ok() != std::fs::read(&path).ok() {
        return Verdict::CouldNotRun(format!(
            "stale goldens: the original {original} changed after they were made: {}",
            fix()
        ));
    }
    // the goldens carry a copy of each further file they were made from (the Makefile's `inputs/`): the tool
    // (tools/golden.cr), the files the original embeds, a twin's specs
    let host = Path::new(MANIFEST).join("../../host");
    if let Some(why) = stale_inputs(&dir, &host, make_golden()) {
        return Verdict::CouldNotRun(why);
    }

    let mut ui = match catch_unwind(AssertUnwindSafe(|| Headless::new(A::default()))) {
        Ok(Ok(ui)) => ui,
        Ok(Err(e)) => return Verdict::CouldNotRun(format!("the port does not start: {e}")),
        Err(p) => return Verdict::CouldNotRun(format!("the port's first build panicked: {}", message(&*p))),
    };
    let mut snap = 0;
    let mut builds = Vec::new();
    for step in &steps {
        if !matches!(step.act, Act::Snap) {
            if let Err(p) = catch_unwind(AssertUnwindSafe(|| act(&mut ui, &step.act))) {
                let ours = format!("line {}: {}", step.line, message(&*p));
                return Verdict::CouldNotRun(match refused {
                    Some(r) if r == ours => format!("the original and the port refused the steps file alike: {r}"),
                    Some(r) => format!("the original refused {r}; the port refused {ours}"),
                    None => format!("the port refused {ours} (the original did not)"),
                });
            }
            continue;
        }
        snap += 1;
        let read_golden = |ext: &str| std::fs::read(dir.join(format!("{snap}.{ext}")));
        let (Ok(tree_golden), Ok(text_golden), Ok(images_golden), Ok(pixels_golden)) = (
            read_golden("tree"),
            read_golden("text"),
            read_golden("images"),
            read_golden("rgba"),
        ) else {
            return Verdict::CouldNotRun(match refused {
                Some(r) => format!("the original refused {r}; the port did not"),
                None => format!("the goldens have no snap {snap}: {}", fix()),
            });
        };
        let Some(original_builds) = read_golden("builds")
            .ok()
            .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<u64>().ok())
        else {
            return Verdict::CouldNotRun(format!("the goldens have no build count at snap {snap}: {}", fix()));
        };
        builds.push((ui.counters().builds, original_builds));
        let tree_golden = String::from_utf8_lossy(&tree_golden);
        let tree = line_difference(&tree_golden, &ui.tree()).map(|d| format!("tree differs: {d}"));
        let text = text_difference(&decode_log(&text_golden), &ui.text_log());
        let port_images: Vec<String> = ui.image_log().iter().map(image).collect();
        let images = difference(&decode_images(&images_golden), &port_images, "images");
        let pixels = pixel_difference(&pixels_golden, &ui.pixels(), window_width(&tree_golden));
        // the builds the steps made since the first snap: the port's as many as the original's
        let (p0, o0) = builds[0];
        let (p, o) = builds[snap - 1];
        let built = (p - p0 != o - o0).then(|| {
            format!(
                "builds differ: since snap 1 the port built {} times, the original {} times",
                p - p0,
                o - o0
            )
        });
        if tree.is_some() || text.is_some() || images.is_some() || pixels.is_some() || built.is_some() {
            let images = images.map(|i| format!("images: {i}"));
            let what = [tree, pixels, text.map(|t| format!("text: {t}")), images, built]
                .into_iter()
                .flatten();
            let what = what.collect::<Vec<_>>().join("; ");
            return Verdict::Differs {
                snap,
                line: step.line,
                what,
            };
        }
    }
    match refused {
        Some(r) => Verdict::CouldNotRun(format!("the original refused {r}; the port did not")),
        None => Verdict::Identical { snaps: snap, builds },
    }
}

// ---- the sweep: one child process per port ----

// The child's port (its name), set by the parent: the child plays it alone, so that its stdout is the port's prints
const CHILD: &str = "CRYMBLEUI_SWEEP_PORT";
// The child's last stderr line: its verdict
const VERDICT: &str = "the port's verdict: ";

// The child: play the one port, print its verdict to stderr, exit 0 when identical
fn child(name: String) -> ! {
    struct One(String, Option<Verdict>);
    impl ports::Visit for One {
        fn port<A: App + Default>(&mut self, name: &'static str) {
            if name == self.0 {
                self.1 = Some(sweep::<A>(name));
            }
        }
    }
    let (tx, rx) = mpsc::channel();
    testing::run(move || {
        let mut one = One(name, None);
        ports::each_port(&mut one);
        tx.send(one.1).unwrap();
    });
    let verdict = rx.recv().unwrap().expect("the parent asks for ports of `ports!` only");
    std::io::stdout().flush().unwrap();
    eprintln!("{VERDICT}{verdict}");
    std::process::exit(if matches!(verdict, Verdict::Identical { .. }) {
        0
    } else {
        1
    })
}

// One port played in a child: identical when its verdict is and it printed what the original printed
fn played(name: &str) -> (bool, String) {
    let exe = std::env::current_exe().unwrap();
    let out = match std::process::Command::new(exe).env(CHILD, name).output() {
        Ok(out) => out,
        Err(e) => return (false, format!("COULD NOT RUN: no child process: {e}")),
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    let Some(verdict) = stderr.lines().rev().find_map(|l| l.strip_prefix(VERDICT)) else {
        let last = stderr.lines().last().unwrap_or("");
        return (
            false,
            format!(
                "COULD NOT RUN: the port's process ended ({}) without a verdict: {last}",
                out.status
            ),
        );
    };
    if !out.status.success() {
        return (false, verdict.to_string());
    }
    // crymbleui's warning that a bound widget's Source changed identity: its advice (a stable Source) is the host's to
    // follow, never the port's, and no original warns
    if let Some(w) = stderr.lines().find(|l| l.starts_with("WARNING: bind:")) {
        return (false, format!("DIFFERS: crymbleui warned of a binding: {w}"));
    }
    let golden = library().join("golden").join(name).join("stdout");
    let Ok(printed) = std::fs::read(&golden) else {
        return (
            false,
            format!("COULD NOT RUN: no {}: run `{}`", golden.display(), make_golden()),
        );
    };
    let (original, port) = (String::from_utf8_lossy(&printed), String::from_utf8_lossy(&out.stdout));
    match line_difference(&original, &port) {
        Some(d) => (false, format!("DIFFERS in what it printed: {d}")),
        None => (true, verdict.to_string()),
    }
}

fn main() {
    if let Ok(name) = std::env::var(CHILD) {
        child(name)
    }
    stale_inputs_finds_the_changed_or_missing_copy();
    let only: Option<Vec<String>> = std::env::var("SWEEP")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.split(',').map(str::trim).map(String::from).collect());
    struct Names(Vec<&'static str>);
    impl ports::Visit for Names {
        fn port<A: App + Default>(&mut self, name: &'static str) {
            self.0.push(name);
        }
    }
    let mut names = Names(Vec::new());
    ports::each_port(&mut names);
    let ports = names.0.len();
    let asked = |n: &str| only.as_ref().is_none_or(|o| o.iter().any(|a| a == n));
    let mut verdicts: Vec<(String, bool, String)> = names
        .0
        .iter()
        .filter(|n| asked(n))
        .map(|n| {
            let (identical, text) = played(n);
            (n.to_string(), identical, text)
        })
        .collect();
    let ran = verdicts.len();

    // every steps file is a port's, and every port asked for was played
    for entry in std::fs::read_dir(Path::new(MANIFEST).join("steps")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.extension().is_some_and(|e| e == "steps") && asked(&name) && !names.0.contains(&name.as_str()) {
            let why = format!(
                "COULD NOT RUN: {} has no port: add `{name}::<App>` to ports! in src/lib.rs",
                path.display()
            );
            verdicts.push((name, false, why));
        }
    }
    for name in only.iter().flatten() {
        if !verdicts.iter().any(|(v, ..)| v == name) {
            let why = "COULD NOT RUN: no port and no steps file of that name".to_string();
            verdicts.push((name.clone(), false, why));
        }
    }

    let narrowed = match std::env::var("SWEEP") {
        Ok(s) if only.is_some() => format!(", SWEEP={s}"),
        _ => String::new(),
    };
    let table: String = verdicts.iter().map(|(n, _, v)| format!("  {n}: {v}\n")).collect();
    println!("the port sweep: {ran} of {ports} ports{narrowed}\n{table}");
    if verdicts.is_empty() || !verdicts.iter().all(|(_, identical, _)| *identical) {
        eprintln!("the port sweep: not every port shows and prints what its original does (the table above)");
        std::process::exit(1)
    }
}
