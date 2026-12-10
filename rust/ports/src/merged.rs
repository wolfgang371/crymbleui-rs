// Merged: tutorial 22's merged headers over text cells, in a VirtualMatrix.
// The Rust side of the Crystal twin `Twins::Merged` (host/spec/twins/matrix.cr).
//
// - Header row 0 spans four columns, row 1 two; header column 0 four rows, column 1 two; the corner's rows each one
// - A data block of 3 x 3, and a merge across the pinned rows: header row 1 with two data rows, (1, 6)-(3, 7)
// - Regroup (a state write) moves the block a cell down and right and ends the pinned merge; Empty leaves no line:
//   each announced (`invalidate_all`), as the twin announces it (crymbleui's contract for a Crystal adapter; a state
//   write needs none in Rust, but the announcement redraws every cell, as the twin's does)
// - Change makes the block glow and fade over 3 s of crymbleui's clock (`has_active_highlights`,
//   `cell_highlight_alpha`: asked every frame while it fades), and a 16 ms timer announces a cell of the block while it
//   glows, as the twin's does: nothing else brings a frame in a window (crymbleui's own signal, the matrix's
//   `mark_cursor_overlay_dirty`, is a widget method a handle does not offer)
// - A merge (6, 2)-(8, 3) whose top-left is an input (its edit kept in the sheet, as tutorial 22 keeps it): a click at
//   the matrix's centre lands inside the merge, off that cell
// - The cells without a span are handed on to a grid that writes none (crymbleui's default for those cells)
//
// Run with: cargo run -p ports --bin port -- merged

use crate::sticky::Sheet;
use crymbleui::widget::VirtualMatrix;
use crymbleui::{App, Color, Commands, Grid, State, TextInputMode, Timer, Ui};
use std::cell::RefCell;
use std::time::Duration;

/// The sheet: `n` x `n` data cells under two header rows and beside two header columns, its spans as `regrouped` says
pub struct Spans {
    n: usize,
    regrouped: bool,
    // when Change was pressed, in milliseconds of crymbleui's clock
    since: Option<u64>,
    empty: bool,
    labels: Sheet,
}

/// A grid that writes no span: the cells of the sheet without one are handed on to it
struct Alone;

impl Grid<Merged> for Alone {
    fn row_count(&self) -> usize {
        0
    }
    fn col_count(&self) -> usize {
        0
    }
    fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<Merged>) {}
}

impl Grid<Merged> for Spans {
    fn row_count(&self) -> usize {
        if self.empty { 0 } else { 2 + self.n }
    }
    fn col_count(&self) -> usize {
        if self.empty { 0 } else { 2 + self.n }
    }
    // the descending tail stays in view: the two header lines
    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        let order = |n: usize| if n == 0 { Vec::new() } else { (2..n).chain([1, 0]).collect() };
        (order(self.row_count()), order(self.col_count()))
    }
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        let rows = (0..self.row_count()).map(|r| if r < 2 { 1.5 } else { 1.0 }).collect();
        let cols = (0..self.col_count()).map(|c| if c < 2 { 3.0 } else { 5.0 }).collect();
        (rows, cols)
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        let b = if self.regrouped { 5 } else { 4 };
        let last = 2 + self.n - 1;
        // a header line's span: `span` cells from 2 on
        let run = |at: usize, span: usize| {
            let start = 2 + (at - 2) / span * span;
            (start, (start + span - 1).min(last))
        };
        if (b..=b + 2).contains(&row) && (b..=b + 2).contains(&col) {
            return ((b, b), (b + 2, b + 2));
        }
        if (6..=8).contains(&row) && (2..=3).contains(&col) {
            return ((6, 2), (8, 3));
        }
        if !self.regrouped && (1..=3).contains(&row) && (6..=7).contains(&col) {
            return ((1, 6), (3, 7));
        }
        match (row, col) {
            (0..=1, 0..=1) => ((row, 0), (row, 1)),
            (2.., 0..=1) => {
                let (s, e) = run(row, if col == 0 { 4 } else { 2 });
                ((s, col), (e, col))
            }
            (0..=1, 2..) => {
                let (s, e) = run(col, if row == 0 { 4 } else { 2 });
                ((row, s), (row, e))
            }
            _ => Alone.cell_get_bounding_box(row, col),
        }
    }
    fn has_active_highlights(&self) -> bool {
        self.left() > 0
    }
    fn cell_highlight_alpha(&self, row: usize, col: usize) -> u8 {
        let b = if self.regrouped { 5 } else { 4 };
        if (b..b + 3).contains(&row) && (b..b + 3).contains(&col) {
            u8::try_from(255 * self.left() / 3000).unwrap_or(255)
        } else {
            0
        }
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Merged>) {
        let white = Color::new(255, 255, 255);
        let v = self.labels.value(row, col);
        match (row, col) {
            (2.., 0..=1) => {
                ui.text(v).color(Color::new(60, 90, 180)).background_color(white).padding(4.0);
            }
            (0..=1, 2..) => {
                ui.text(v).color(Color::new(180, 100, 40)).background_color(white).padding(4.0);
            }
            (6, 2) => {
                ui.text_input()
                    .value(v)
                    .mode(TextInputMode::QuickEntry)
                    .action(move |s, v| {
                        s.sheet.labels.edits.borrow_mut().insert((row, col), v);
                    });
            }
            _ => {
                ui.text(v).background_color(white).padding(4.0);
            }
        }
    }
}

/// The time of crymbleui's clock in milliseconds (a headless test holds it)
fn now_ms() -> u64 {
    crymbleui::local_time("%s%L").parse().unwrap_or(0)
}

impl Spans {
    // what is left of the glow, in milliseconds
    fn left(&self) -> u64 {
        self.since.map_or(0, |t| 3000u64.saturating_sub(now_ms().saturating_sub(t)))
    }
}

pub struct Merged {
    pub sheet: Spans,
    // the timer that announces the glow, while it glows (kept through a `RefCell`: no state write, no build)
    glow: RefCell<Option<Timer>>,
}

impl Default for Merged {
    fn default() -> Self {
        Merged {
            sheet: Spans {
                n: 20,
                regrouped: false,
                since: None,
                empty: false,
                labels: Sheet::new(20),
            },
            glow: RefCell::new(None),
        }
    }
}

impl App for Merged {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Merged", 720, 440).children(|ui| {
            ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                ui.hstack().spacing(10.0).children(|ui| {
                    ui.text(if self.sheet.regrouped { "Regrouped" } else { "Grouped" })
                        .id("grouping");
                    ui.button("Regroup").action(|s| {
                        s.sheet.regrouped = !s.sheet.regrouped;
                        announce(s);
                    });
                    ui.button("Empty").action(|s| {
                        s.sheet.empty = !s.sheet.empty;
                        announce(s);
                    });
                    ui.button("Change").action(|s| {
                        s.sheet.since = Some(now_ms());
                        glow(s);
                    });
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

/// The structure changed: announced, as the twin announces it (a state write needs none: the announcement makes
/// crymbleui redraw every cell, as the twin's does)
fn announce(s: &State<'_, Merged>) {
    if let Some(m) = s.find::<VirtualMatrix>("matrix") {
        m.invalidate_all();
    }
}

/// While the block glows, a cell of it announced each 16 ms: crymbleui draws a frame of the fade
fn glow(s: &State<'_, Merged>) {
    if s.glow.borrow().is_some() {
        return;
    }
    let t = s.every(Duration::from_millis(16), |s| {
        if s.sheet.left() > 0 {
            let b = if s.sheet.regrouped { 5 } else { 4 };
            if let Some(m) = s.find::<VirtualMatrix>("matrix") {
                m.invalidate_cell(b, b);
            }
        } else if let Some(t) = s.glow.borrow_mut().take() {
            t.cancel();
        }
    });
    *s.glow.borrow_mut() = Some(t);
}
