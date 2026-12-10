// Sticky: tutorial 22's sheet without its merged headers, in a VirtualMatrix.
// The Rust side of the Crystal twin `Twins::Sticky` (host/spec/twins/matrix.cr).
//
// - Two header rows and two header columns stay in view: the scroll order's tail descends to 0
// - The header lines are taller and wider (`sizes`)
// - Cells are any element: texts, a checkbox, a button whose action toggles the app's state, inputs that write back
//   (into the sheet's own edits, without a state write: as tutorial 22's adapter keeps them)
// - A size button gives the matrix new counts (a state write: the matrix follows)
//
// Run with: cargo run -p ports --bin port -- sticky

use crymbleui::{App, Color, Grid, TextInputMode, Ui};
use std::cell::RefCell;
use std::collections::HashMap;

/// The sheet: `n` x `n` data cells under two header rows and beside two header columns, and the cells edited. An edit
/// is kept without a state write, as tutorial 22's adapter keeps it in its own hash: an input cell writes back on
/// every keystroke, and a state write would rebuild - and a rebuild makes every cell of the matrix again, the one being
/// typed into too (it would lose its edit at each key)
pub struct Sheet {
    n: usize,
    pub(crate) edits: RefCell<HashMap<(usize, usize), String>>,
}

impl Sheet {
    pub fn new(n: usize) -> Self {
        Sheet {
            n,
            edits: RefCell::new(HashMap::new()),
        }
    }

    // A cell's value: its edit, else its label (tutorial 22's)
    pub fn value(&self, row: usize, col: usize) -> String {
        if let Some(v) = self.edits.borrow().get(&(row, col)) {
            return v.clone();
        }
        // the i-th of "a", "b", .., "z", "aa", "ab", ..: Crystal's `String#succ` from "a"
        let letter = |i: usize| {
            let (mut n, mut s) = (i + 1, Vec::new());
            while n > 0 {
                n -= 1;
                s.push(char::from(b'a' + (n % 26) as u8));
                n /= 26;
            }
            s.into_iter().rev().collect::<String>()
        };
        match (row, col) {
            (0..=1, 0..=1) => String::new(),
            (_, 0..=1) => format!("r{}{}", col + 1, letter((row - 2) / if col == 0 { 4 } else { 2 })),
            (0..=1, _) => format!("c{}{}", row + 1, letter((col - 2) / if row == 0 { 4 } else { 2 })),
            _ => format!("({},{})", row - 2, col - 2),
        }
    }
}

impl Grid<Sticky> for Sheet {
    fn row_count(&self) -> usize {
        2 + self.n
    }
    fn col_count(&self) -> usize {
        2 + self.n
    }
    // the descending tail stays in view: the two header lines
    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        let order = |n: usize| (2..n).chain([1, 0]).collect();
        (order(self.row_count()), order(self.col_count()))
    }
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        let rows = (0..self.row_count()).map(|r| if r < 2 { 1.5 } else { 1.0 }).collect();
        let cols = (0..self.col_count()).map(|c| if c < 2 { 3.0 } else { 5.0 }).collect();
        (rows, cols)
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Sticky>) {
        let white = Color::new(255, 255, 255);
        let v = self.value(row, col);
        match (row, col) {
            (0..=1, 0..=1) => {
                ui.text(v).background_color(white).padding(4.0);
            }
            (_, 0..=1) => {
                ui.text(v).color(Color::new(60, 90, 180)).background_color(white).padding(4.0);
            }
            (0..=1, _) => {
                ui.text(v).color(Color::new(180, 100, 40)).background_color(white).padding(4.0);
            }
            (10, 5) => {
                ui.checkbox("Check", false).action(|_| {});
            }
            (11, 5) => {
                ui.button("Click").action(|s| s.checked = !s.checked);
            }
            _ => {
                ui.text_input()
                    .value(v)
                    .mode(TextInputMode::QuickEntry)
                    .action(move |s, v| {
                        s.sheet.edits.borrow_mut().insert((row, col), v);
                    });
            }
        }
    }
}

pub struct Sticky {
    pub grid_size: usize,
    pub checked: bool,
    pub sheet: Sheet,
}

impl Default for Sticky {
    fn default() -> Self {
        Sticky {
            grid_size: 20,
            checked: false,
            sheet: Sheet::new(20),
        }
    }
}

impl App for Sticky {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Sticky", 720, 440).children(|ui| {
            ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                ui.text(format!(
                    "Grid: {0}×{0} data cells, 2 sticky row + 2 sticky col headers",
                    self.grid_size
                ));
                ui.hstack().spacing(10.0).children(|ui| {
                    for n in [20, 200] {
                        ui.button(format!("{n}²")).action(move |s| {
                            s.grid_size = n;
                            s.sheet = Sheet::new(n);
                        });
                    }
                    ui.checkbox("Toggled by grid button", self.checked).action(|_| {});
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.sheet)
                        .id("matrix")
                        .content_background_color(Color::new(200, 200, 205))
                        .cursor_highlight_delta(-40);
                });
            });
        });
    }
}
