// Prices: a table of 10,000 x 100 numbers in a VirtualMatrix, a text cell each.
// The Rust side of the Crystal twin `Twins::Prices` (host/spec/twins/matrix.cr).
//
// - The table is the app's data; the matrix pulls a cell when it comes into view (`Grid`)
// - "Bump" changes every cell's number (a state write: the rebuild shows it), "Grow" the row count
//
// Run with: cargo run -p ports --bin port -- prices

use crymbleui::{App, Grid, Ui};

/// The numbers: rows of 100, and an offset added to every one
pub struct Table {
    pub rows: Vec<[f64; COLS]>,
    pub offset: f64,
}

pub const COLS: usize = 100;

impl Table {
    pub fn new(rows: usize) -> Self {
        Table {
            rows: (0..rows).map(row).collect(),
            offset: 0.0,
        }
    }

    /// `n` rows more
    pub fn grow(&mut self, n: usize) {
        let at = self.rows.len();
        self.rows.extend((at..at + n).map(row));
    }
}

// Row `r`'s numbers (as the twin computes them)
fn row(r: usize) -> [f64; COLS] {
    std::array::from_fn(|c| ((r * 7919 + c * 104_729) % 100_000) as f64 / 100.0)
}

impl<S: 'static> Grid<S> for Table {
    fn row_count(&self) -> usize {
        self.rows.len()
    }
    fn col_count(&self) -> usize {
        COLS
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<S>) {
        ui.text(format!("{:.2}", self.rows[row][col] + self.offset)).padding(4.0);
    }
}

pub struct Prices {
    pub table: Table,
}

impl Default for Prices {
    fn default() -> Self {
        Prices {
            table: Table::new(10_000),
        }
    }
}

impl App for Prices {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Prices", 1290, 900).children(|ui| {
            ui.vstack().spacing(4.0).padding(4.0).children(|ui| {
                ui.hstack().spacing(6.0).children(|ui| {
                    ui.button("Bump").id("bump").action(|s| s.table.offset += 1.0);
                    ui.button("Grow").id("grow").action(|s| s.table.grow(1000));
                    ui.text(format!("{} rows", self.table.rows.len())).id("rows");
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.table).id("prices");
                });
            });
        });
    }
}
