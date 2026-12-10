// THE REAL-WINDOW CHECK: apps played twice by the same script - once in a real window on the display
// (`Headless::in_window`: crymbleui's SFML renderer, the frames it shows read back as they are handed to the window
// system), once headless - and at every snap the frame the window showed last compared with the headless frame (the
// port sweep's comparer), the two trees compared (the window side's first line must say it is in a real window, the
// headless side's must not: the library derives it from the session), and what the app's state says compared too.
// The apps: shade (crymbleui's theme switched, the window's background the app's), the todo app (its gauge a custom widget; a name typed through the window's own keyboard dispatch; a timer
// its start asked for, run by an advance of the clock), the 10,000 x 100 prices matrix (text cells), the same matrix
// of button cells, whose actions are clicked after scrolls and resizes. One verdict per snap: identical / DIFFERS (in
// the tree, the pixels: how many, where, or what the state says) / COULD NOT READ (the window showed no frame, its
// last frame raised, or its pixels cannot be read back: a probe colour it was cleared to did not read back) / COULD
// NOT RUN (an act refused). Exit 0 only when every snap is identical. Its last lines print what that proves
// and what it does not (`LIMIT`).
//
//   cargo run -p ports --bin window_check      (a display; one window at a time, closed by itself)
use crymbleui::testing::{self, Headless};
use crymbleui::{App, Color, Commands, Grid, Theme, ThemeName, Ui};
use ports::prices::{COLS, Prices, Table};
use ports::todo::{Todo, ids};
use ports::{pixel_difference, window_width};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

// What every snap identical proves and what it does not: printed last
const LIMIT: &str = "\
proves: for these apps and this script, the frames crymbleui's SFML renderer showed in a real window - the layers on
  the GPU, their clip, composite, scroll caches and moves, the window's resize, text typed through the window's own
  keyboard dispatch, a timer run by an advance of the clock - are the frames the headless renderer draws
does not prove that these apps look right in a real window: text is drawn as the headless font's stripes and laid out
  by its metrics; lines, circles, triangles and the background are drawn the headless way (an app's own background
  as it answers it, crymbleui's own white where the window under `run` shows the theme's app_background); clicks, wheels and drags
  call the app's handlers at a widget's centre (only typed text and the resize go through the window); timers run
  only on an advance, as headless (the window's own timer path is not used); a frame is read as it is handed to the
  window system (the swap and the compositor are not seen); the desktop's mouse and keyboard never reach the app";

// ---- the matrix of button cells ----

// The prices numbers, each cell a button that says it was clicked; every action holds the witness, so its strong
// count less the app's own is the cell actions Rust keeps
struct Cells {
    table: Table,
    clicked: Option<(usize, usize)>,
    witness: Rc<()>,
}

impl Default for Cells {
    fn default() -> Self {
        Cells {
            table: Table::new(10_000),
            clicked: None,
            witness: Rc::new(()),
        }
    }
}

impl Cells {
    fn kept(&self) -> usize {
        Rc::strong_count(&self.witness) - 1
    }
}

impl Grid<Cells> for Cells {
    fn row_count(&self) -> usize {
        self.table.rows.len()
    }
    fn col_count(&self) -> usize {
        COLS
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Cells>) {
        let witness = self.witness.clone();
        ui.button(format!("{:.2}", self.table.rows[row][col]))
            .id(cell(row, col))
            .action(move |s| {
                let _held = &witness;
                s.clicked = Some((row, col));
            });
    }
}

impl App for Cells {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Cells", 1290, 900).children(|ui| {
            ui.virtual_matrix(|s| s).id("cells");
        });
    }
}

fn cell(row: usize, col: usize) -> String {
    format!("r{row}c{col}")
}

// A click on the matrix's centre (it presses the cell shown there, as a user's click): which cell's action ran, and
// the cell actions kept; that cell must be one crymbleui holds
fn click_centre(ui: &mut Headless<Cells>) -> String {
    ui.click("cells");
    let s = ui.state();
    let Some((row, col)) = s.clicked else {
        return format!("the click ran no cell's action; {} cell actions kept", s.kept());
    };
    let kept = s.kept();
    drop(s);
    assert!(
        ui.present(&cell(row, col)),
        "the click ran the action of r{row}c{col}, a cell not shown"
    );
    format!("clicked r{row}c{col}; {kept} cell actions kept")
}

// ---- the theme switcher ----

// crymbleui's theme switched and the window's background the app answers: widgets that follow the theme, a colour the
// build reads from it. Not tutorial 23 itself: its five separators differ in a real window by crymbleui's own drawing -
// a separator's 1-pixel line sits on a half pixel (`line_y` 2.5 in its 5-pixel height), which the headless rasteriser
// puts on one row and the GPU on the row below (6,460 pixels: 5 lines of 646 pixels, two rows each). Its disabled
// button's translucent label, which differed too, is drawn alike now (the host's window ink, its spec)
#[derive(Default)]
struct Shade {
    dark: bool,
    bg: Option<Color>,
    name: String,
}

impl App for Shade {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Shade", 400, 300).children(|ui| {
            ui.vstack()
                .padding(15.0)
                .spacing(10.0)
                .background_color(Theme::current().panel_background)
                .children(|ui| {
                    ui.text(format!("Theme: {}", Theme::current().name));
                    ui.button("Switch").id("switch").action(|s| {
                        s.dark = !s.dark;
                        Theme::set(if s.dark { ThemeName::Dark } else { ThemeName::Light });
                    });
                    ui.button("Quiet").id("quiet").action(|_| Theme::set(ThemeName::Dark));
                    ui.checkbox("Check", true).action(|_| {});
                    ui.text_input()
                        .value(&self.name)
                        .placeholder("Type here...")
                        .action(|s, v| s.name = v);
                });
        });
    }

    fn app_background_color(&self) -> Option<Color> {
        self.bg
    }
}

fn themes_script() -> Vec<Step<Shade>> {
    fn said(_: &Headless<Shade>) -> String {
        format!("theme {}", Theme::current().name)
    }
    vec![
        ("the start: light", |ui| said(ui)),
        ("Switch: dark, rebuilt", |ui| {
            ui.click("switch");
            said(ui)
        }),
        ("Switch: light again", |ui| {
            ui.click("switch");
            said(ui)
        }),
        ("Quiet: dark without a rebuild (the build's colours stay light)", |ui| {
            ui.click("quiet");
            said(ui)
        }),
        ("a background the app answers, written by the test: dark green", |ui| {
            ui.state_mut().bg = Some(Color::new(0, 40, 0));
            said(ui)
        }),
    ]
}

// ---- the scripts ----

// One step: what it is, the act (answering what the state says)
type Step<A> = (&'static str, fn(&mut Headless<A>) -> String);

// The todo app whose start asks for a timer (in a window it must still find it there: the session's timers are the
// window's)
fn todo() -> Todo {
    Todo {
        drive: Some(|s| s.after(Duration::from_secs(1), |s| s.count += 10)),
        ..Todo::default()
    }
}

fn todo_script() -> Vec<Step<Todo>> {
    fn said(ui: &Headless<Todo>) -> String {
        let s = ui.state();
        let keys: String = s.items.iter().map(|i| i.key.as_str()).collect();
        format!(
            "count={} name={:?} show_done={} items={keys}",
            s.count, s.name, s.show_done
        )
    }
    vec![
        ("the start", |ui| said(ui)),
        ("written: a count and a name", |ui| {
            let mut s = ui.state_mut();
            s.count = 2;
            s.name = "Ann".into();
            drop(s);
            said(ui)
        }),
        ("clicked: Inc, Show done", |ui| {
            ui.click(ids::INC);
            ui.click(ids::SHOW_DONE);
            said(ui)
        }),
        ("typed: a name, through the window's keyboard", |ui| {
            ui.type_text(ids::NAME, " Bo");
            said(ui)
        }),
        ("rebuilt: row b gone", |ui| {
            ui.state_mut().items.retain(|i| i.key != "b");
            said(ui)
        }),
        ("the list scrolled", |ui| {
            ui.wheel(ids::LIST, -2.0);
            said(ui)
        }),
        ("a second passed: the start's timer ran", |ui| {
            ui.advance(Duration::from_secs(1));
            said(ui)
        }),
    ]
}

fn prices_script() -> Vec<Step<Prices>> {
    fn said(ui: &Headless<Prices>) -> String {
        ui.text("rows")
    }
    vec![
        ("the start", |ui| said(ui)),
        ("Bump: every number written", |ui| {
            ui.click("bump");
            said(ui)
        }),
        ("Grow: 1,000 rows more", |ui| {
            ui.click("grow");
            said(ui)
        }),
        ("scrolled a notch", |ui| {
            ui.wheel("prices", -1.0);
            said(ui)
        }),
        ("scrolled a page", |ui| {
            ui.wheel("prices", -10.0);
            said(ui)
        }),
        ("scrolled to the end", |ui| {
            ui.wheel("prices", -1.0e6);
            said(ui)
        }),
        ("scrolled sideways", |ui| {
            ui.shift_wheel("prices", -3.0);
            said(ui)
        }),
        ("scrolled sideways to the end", |ui| {
            ui.shift_wheel("prices", -1.0e6);
            said(ui)
        }),
        ("made smaller", |ui| {
            ui.resize(640, 420);
            said(ui)
        }),
        ("made larger again", |ui| {
            ui.resize(1290, 900);
            said(ui)
        }),
    ]
}

fn cells_script() -> Vec<Step<Cells>> {
    vec![
        ("the start, a cell clicked", |ui| click_centre(ui)),
        ("scrolled to the end, a cell clicked", |ui| {
            ui.wheel("cells", -1.0e6);
            click_centre(ui)
        }),
        ("scrolled sideways, a cell clicked", |ui| {
            ui.shift_wheel("cells", -5.0);
            click_centre(ui)
        }),
        ("made smaller, a cell clicked", |ui| {
            ui.resize(500, 300);
            click_centre(ui)
        }),
        ("scrolled back up, a cell clicked", |ui| {
            ui.wheel("cells", 1.0e6);
            click_centre(ui)
        }),
        ("made larger again, a cell clicked", |ui| {
            ui.resize(1290, 900);
            click_centre(ui)
        }),
    ]
}

// ---- playing and comparing ----

// One snap as one side saw it: what the app said, its tree, and the pixels (or why they could not be read)
struct Seen {
    said: String,
    tree: String,
    pixels: Result<Vec<u8>, String>,
}

// The message of a caught panic
fn message(p: &(dyn std::any::Any + Send)) -> String {
    let m = p
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "a panic without a message".into());
    m.strip_prefix("crymbleui: ").map(str::to_string).unwrap_or(m)
}

// The script played on one side: a snap per step, until a step fails (its message last)
fn play<A: App>(in_window: bool, make: fn() -> A, script: &[Step<A>]) -> (Vec<Seen>, Option<String>) {
    let start = if in_window { Headless::in_window } else { Headless::new };
    let mut ui = match catch_unwind(AssertUnwindSafe(|| start(make()))) {
        Ok(Ok(ui)) => ui,
        Ok(Err(e)) => return (Vec::new(), Some(e.to_string())),
        Err(p) => return (Vec::new(), Some(message(&*p))),
    };
    let mut seen = Vec::new();
    for (what, step) in script {
        let (said, tree) = match catch_unwind(AssertUnwindSafe(|| (step(&mut ui), ui.tree()))) {
            Ok(snap) => snap,
            Err(p) => return (seen, Some(format!("{what}: {}", message(&*p)))),
        };
        let pixels = catch_unwind(AssertUnwindSafe(|| ui.pixels())).map_err(|p| message(&*p));
        seen.push(Seen { said, tree, pixels });
    }
    (seen, None)
}

const IN_A_WINDOW: &str = " in a real window";

// How the window side's tree differs from the headless side's: its first line is the headless one's followed by
// ` in a real window`, every other line the same
fn tree_difference(window: &str, headless: &str) -> Option<String> {
    let (w_first, w_rest) = window.split_once('\n').unwrap_or((window, ""));
    let (h_first, h_rest) = headless.split_once('\n').unwrap_or((headless, ""));
    if w_first.strip_suffix(IN_A_WINDOW) != Some(h_first) {
        return Some(format!(
            "the window side's first line {w_first:?}, the headless side's {h_first:?} (only the window side's ends \
             {IN_A_WINDOW:?})"
        ));
    }
    let (w, h): (Vec<&str>, Vec<&str>) = (w_rest.lines().collect(), h_rest.lines().collect());
    let k = (0..w.len().max(h.len())).find(|&k| w.get(k) != h.get(k))?;
    Some(format!(
        "line {}: window {:?}, headless {:?}",
        k + 2,
        w.get(k),
        h.get(k)
    ))
}

// The verdict on one snap
fn verdict(w: &Seen, h: &Seen) -> String {
    let (wp, hp) = match (&w.pixels, &h.pixels) {
        (Err(why), _) => return format!("COULD NOT READ: {why}"),
        (_, Err(why)) => return format!("COULD NOT READ the headless frame: {why}"),
        (Ok(wp), Ok(hp)) => (wp, hp),
    };
    if let Some(d) = tree_difference(&w.tree, &h.tree) {
        return format!("DIFFERS in the tree: {d}");
    }
    if let Some(d) = pixel_difference(hp, wp, window_width(&h.tree)) {
        return format!("DIFFERS: {d} ({})", w.said);
    }
    if w.said != h.said {
        return format!(
            "DIFFERS in what the app says: window {:?}, headless {:?}",
            w.said, h.said
        );
    }
    format!("identical ({})", w.said)
}

// One app's verdicts, a line each; whether every snap is identical
fn check<A: App>(name: &str, make: fn() -> A, script: &[Step<A>]) -> bool {
    let (window, window_failed) = play(true, make, script);
    let (headless, headless_failed) = play(false, make, script);
    println!("{name}:");
    let mut identical = true;
    for (k, (what, _)) in script.iter().enumerate() {
        let verdict = match (window.get(k), headless.get(k)) {
            (Some(w), Some(h)) => verdict(w, h),
            _ => {
                let why = window_failed.as_deref().or(headless_failed.as_deref());
                format!("COULD NOT RUN: {}", why.unwrap_or("no snap"))
            }
        };
        identical &= verdict.starts_with("identical");
        println!("  {what}: {verdict}");
    }
    identical
}

fn main() {
    let (tx, rx) = mpsc::channel();
    testing::run(move || {
        let todo = check("todo", todo, &todo_script());
        let prices = check("prices", Prices::default, &prices_script());
        let cells = check("cells (button cells)", Cells::default, &cells_script());
        let themes = check("shade (themes, the background)", Shade::default, &themes_script());
        tx.send(todo && prices && cells && themes).unwrap();
    });
    let identical = rx.recv().unwrap();
    println!(
        "window_check: {}",
        if identical {
            "every snap identical"
        } else {
            "NOT every snap identical"
        }
    );
    println!("{LIMIT}");
    std::process::exit(if identical { 0 } else { 1 })
}
