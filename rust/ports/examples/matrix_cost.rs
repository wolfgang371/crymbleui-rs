// The cost of a matrix whose data Rust holds, through the boundary (the Crystal twin's arm is
// host/spec/bench/matrix_cost.cr): instructions on the pinned GUI thread (crymbleui's counters) of the prices port -
// 10,000 x 100 text cells at 1290 x 900, pixels on - in the first frame (the start: the first build and the frames
// before the app settles), an idle frame (the clock moves, nothing changes), a row's scroll (one wheel notch), a
// page's scroll (27 notches), a rebuild of an unchanged state (every active cell made again, the structure asked); and
// the crossings each makes. Run both arms under `setarch -R`, pinned (`taskset`), interleaved, release.
//
// Then the same steps for a table whose every cell has an action (10,000 x 100 buttons): what keeping the actions of
// the cells shown costs, and its crossings.
//
// Then the prices table whose every cell is in a 2 x 2 merge (`cell_get_bounding_box`): what merged cells cost a
// step, against the plain port's - and the tiles of spans each step asks (the crossings count them).
//
// Last, what an ANSWERED structure costs a rebuild: the same table answering its scroll order and sizes (10,000 +
// 100 lines each, the values crymbleui's defaults have) against answering neither.
//
// Then what each per-frame def costs a step when the grid answers it (the prices table answering one of
// `start_frame`, `cell_read`, `has_active_highlights` (false), or a highlight that never ends: `has_active_highlights`
// true alone, and with `cell_highlight_alpha`), against answering none.
//
// Then what a write of the adapter costs a commit: a cell's edit committed (a key typed into a 100 x 10 matrix of
// inputs, then Enter), its grid answering `cell_assign` against leaving it to crymbleui's default; and the steps of a
// grid that answers it (idle, a row, a page, a rebuild: what the defs it does not use cost).
//
//   cargo run -p ports --example matrix_cost --release [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{App, Grid, Ui};
use ports::prices::{Prices, Table};
use std::time::Duration;

fn stats(mut xs: Vec<u64>) -> String {
    xs.sort_unstable();
    format!("min {}  median {}  max {}", xs[0], xs[xs.len() / 2], xs[xs.len() - 1])
}

// The prices table answering its structure in full: what crymbleui would use anyway, sent
struct Answered(Table);

impl Grid<Answering> for Answered {
    fn row_count(&self) -> usize {
        self.0.rows.len()
    }
    fn col_count(&self) -> usize {
        ports::prices::COLS
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Answering>) {
        self.0.cell_paint(row, col, ui)
    }
    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        ((0..self.row_count()).collect(), (0..self.col_count()).collect())
    }
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        (vec![1.0; self.row_count()], vec![5.0; self.col_count()])
    }
}

struct Answering(Answered);

impl App for Answering {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Prices", 1290, 900).children(|ui| {
            ui.virtual_matrix(|s| &s.0).id("prices");
        });
    }
}

// Rebuilds of an unchanged state: instructions each
fn rebuilds<A: App>(ui: &mut Headless<A>, n: usize) -> Vec<u64> {
    (0..n + 2)
        .map(|_| {
            let a = ui.counters().instructions.unwrap();
            drop(ui.state_mut());
            drop(ui.text_log());
            ui.counters().instructions.unwrap() - a
        })
        .skip(2)
        .collect()
}

// The plain table in the same tree as `Answering`
struct Plain(Table);

impl App for Plain {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Prices", 1290, 900).children(|ui| {
            ui.virtual_matrix(|s| &s.0).id("prices");
        });
    }
}

// A table of 10,000 x 100 buttons, each cell's action its own closure (its row and column)
struct Buttons;

impl Grid<Pressing> for Buttons {
    fn row_count(&self) -> usize {
        10_000
    }
    fn col_count(&self) -> usize {
        ports::prices::COLS
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Pressing>) {
        ui.button(format!("{row}.{col}"))
            .action(move |s| s.pressed = Some((row, col)));
    }
}

#[derive(Default)]
struct Pressing {
    pressed: Option<(usize, usize)>,
}

impl App for Pressing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Buttons", 1290, 900).children(|ui| {
            ui.virtual_matrix(|_| &Buttons).id("prices");
        });
    }
}

// The prices table, its cells merged 2 x 2
struct Merged(Table);

impl Grid<Merging> for Merged {
    fn row_count(&self) -> usize {
        self.0.rows.len()
    }
    fn col_count(&self) -> usize {
        ports::prices::COLS
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Merging>) {
        self.0.cell_paint(row, col, ui)
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        let (r, c) = (row & !1, col & !1);
        ((r, c), (r + 1, c + 1))
    }
}

struct Merging(Merged);

// The prices table answering some of the per-frame defs, as cheaply as a grid can (each a type of its own: a def it
// does not write is its type's default, switched off after its first question)
macro_rules! framed {
    ($name:ident { $($def:item)* }) => {
        struct $name(Table);
        impl Grid<Framing> for $name {
            fn row_count(&self) -> usize {
                self.0.rows.len()
            }
            fn col_count(&self) -> usize {
                ports::prices::COLS
            }
            fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Framing>) {
                self.0.cell_paint(row, col, ui)
            }
            $($def)*
        }
    };
}
framed!(NoneFramed {});
framed!(StartFramed {
    fn start_frame(&self) {}
});
framed!(ReadFramed {
    fn cell_read(&self, _: usize, _: usize) -> String {
        String::new()
    }
});
framed!(QuietFramed {
    fn has_active_highlights(&self) -> bool {
        false
    }
});
framed!(LitFramed {
    fn has_active_highlights(&self) -> bool {
        true
    }
});
framed!(AlphaFramed {
    fn has_active_highlights(&self) -> bool {
        true
    }
    fn cell_highlight_alpha(&self, row: usize, _: usize) -> u8 {
        u8::from(row == 3)
    }
});

struct Framing(Box<dyn Grid<Framing>>);

impl App for Framing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Prices", 1290, 900).children(|ui| {
            ui.virtual_matrix(|s| &*s.0).id("prices");
        });
    }
}

impl App for Merging {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Prices", 1290, 900).children(|ui| {
            ui.virtual_matrix(|s| &s.0).id("prices");
        });
    }
}

// The crossings a step made: cells, structures, the cells-left events and the tiles of spans
fn crossings(c: &Counters) -> u64 {
    c.cells + c.structures + c.cells_left + c.spans + c.grid_answers
}

// The first frame and each step (idle, a row's scroll, a page's, a rebuild) of `ui`: instructions and crossings
fn steps<A: App>(what: &str, ui: &mut Headless<A>, n: usize) {
    let c = ui.counters();
    let first = c.instructions.expect("no perf counters");
    drop(ui.text_log());
    type Step<A> = fn(&mut Headless<A>);
    let steps: [(&str, Step<A>); 4] = [
        ("idle frame", |ui| ui.advance(Duration::from_millis(16))),
        ("scroll one row", |ui| ui.wheel("prices", -1.0)),
        ("scroll one page", |ui| ui.wheel("prices", -27.0)),
        ("rebuild", |ui| drop(ui.state_mut())),
    ];
    println!("{what} ({n} samples a step), instructions per step:");
    println!("  {:<16} {first}  ({} crossings)", "first frame", crossings(&c));
    for (name, f) in steps {
        let (mut ins, mut cross) = (Vec::new(), Vec::new());
        for i in 0..n + 2 {
            let a = ui.counters();
            f(ui);
            let b = ui.counters();
            drop(ui.text_log());
            if i >= 2 {
                ins.push(b.instructions.unwrap() - a.instructions.unwrap());
                cross.push(crossings(&b) - crossings(&a));
            }
        }
        println!("  {name:<16} {}  (crossings {})", stats(ins), stats(cross));
    }
}

// A ledger of inputs whose commits the grid stores (`answers`), or leaves to crymbleui's default
struct Ledger {
    answers: bool,
    data: std::cell::RefCell<std::collections::HashMap<(usize, usize), String>>,
}

impl Grid<Committing> for Ledger {
    fn row_count(&self) -> usize {
        100
    }
    fn col_count(&self) -> usize {
        10
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Committing>) {
        let v = self.data.borrow().get(&(row, col)).cloned().unwrap_or_default();
        ui.text_input()
            .value(v)
            .mode(crymbleui::TextInputMode::QuickEntry)
            .action(|_, _| {});
    }
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        if !self.answers {
            return <Plain as Grid<Committing>>::cell_assign(&Plain(Table::new(0)), row, col, value);
        }
        self.data.borrow_mut().insert((row, col), value.to_string());
        (row, col)
    }
}

impl Grid<Committing> for Plain {
    fn row_count(&self) -> usize {
        0
    }
    fn col_count(&self) -> usize {
        0
    }
    fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<Committing>) {}
}

struct Committing(Ledger);

impl App for Committing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Ledger", 1290, 900).children(|ui| {
            ui.virtual_matrix(|s: &Committing| &s.0).id("prices");
        });
    }
}

// The instructions of `n` commits (a key, then Enter), each its own sample, and the adapter answers each asked
fn commits(ui: &mut Headless<Committing>, n: usize) -> (Vec<u64>, u64) {
    let a = ui.counters().grid_answers;
    let samples = (0..n)
        .map(|_| {
            let before = ui.counters().instructions.unwrap();
            ui.type_text("prices", "Z");
            ui.press("Enter");
            ui.counters().instructions.unwrap() - before
        })
        .collect();
    (samples, ui.counters().grid_answers - a)
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(20);
    testing::run(move || {
        let mut ui = Headless::new(Prices::default()).unwrap();
        steps("the Rust port (prices)", &mut ui, n);
        // the app's own share of a cell, not the boundary's: Rust's `format!("{:.2}")` of a number (the twin formats
        // with Crystal's `"%.2f" %`, measured by its arm)
        let k = 100_000;
        let a = ui.counters().instructions.unwrap();
        let mut len = 0;
        for i in 0..k {
            len += std::hint::black_box(format!("{:.2}", f64::from(i) / 100.0 + 0.25)).len();
        }
        let b = ui.counters().instructions.unwrap();
        println!(
            "  {:<16} {} per number ({len} bytes)",
            "format {:.2}",
            (b - a) / k as u64
        );
        drop(ui);
        let mut ui = Headless::new(Pressing::default()).unwrap();
        steps("cells with an action each (10,000 x 100 buttons)", &mut ui, n);
        drop(ui);
        let mut ui = Headless::new(Merging(Merged(Table::new(10_000)))).unwrap();
        steps("every cell in a 2 x 2 merge (10,000 x 100)", &mut ui, n);
        drop(ui);
        println!("a rebuild, the structure not answered against answered (10,000 x 100):");
        for _ in 0..2 {
            let mut plain = Headless::new(Plain(Table::new(10_000))).unwrap();
            println!("  {:<16} {}", "not answered", stats(rebuilds(&mut plain, n)));
            drop(plain);
            let mut answered = Headless::new(Answering(Answered(Table::new(10_000)))).unwrap();
            println!("  {:<16} {}", "answered", stats(rebuilds(&mut answered, n)));
        }
        let t = || Table::new(10_000);
        let framed: [(&str, Box<dyn Grid<Framing>>); 6] = [
            ("none", Box::new(NoneFramed(t()))),
            ("start_frame", Box::new(StartFramed(t()))),
            ("cell_read", Box::new(ReadFramed(t()))),
            ("has_active_highlights (false)", Box::new(QuietFramed(t()))),
            ("has_active_highlights (true)", Box::new(LitFramed(t()))),
            ("it and cell_highlight_alpha", Box::new(AlphaFramed(t()))),
        ];
        for (which, g) in framed {
            let mut ui = Headless::new(Framing(g)).unwrap();
            steps(&format!("the prices table answering {which}"), &mut ui, n);
        }
        println!("a commit (a key, then Enter) of a 100 x 10 matrix of inputs, cell_assign answered against not:");
        for _ in 0..2 {
            for answers in [false, true] {
                let mut ui = Headless::new(Committing(Ledger {
                    answers,
                    data: Default::default(),
                }))
                .unwrap();
                let (samples, asked) = commits(&mut ui, n);
                let what = if answers { "answered" } else { "default" };
                println!("  {what:<16} {} ({asked} adapter answers asked)", stats(samples));
            }
        }
        let mut ui = Headless::new(Committing(Ledger {
            answers: true,
            data: Default::default(),
        }))
        .unwrap();
        steps("a grid answering cell_assign (100 x 10 inputs)", &mut ui, n);
    });
}
