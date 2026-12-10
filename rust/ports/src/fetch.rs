// Prices fetched by a worker: the prices table (`prices::Table`, 10,000 x 100 numbers in a VirtualMatrix) loaded
// off the GUI thread. "Load" starts a worker thread with a mailbox; the worker makes the rows (the slow part, here a
// computation standing for a download) and posts them back, and the post puts them into the state on the GUI thread:
// a write, so the app rebuilds and the matrix shows them. Not a port: crymbleui has no example of it (no original
// starts a thread); the shape is the one crymbleui's own advice gives a Crystal app - work on another thread, its
// result handed to the GUI thread.
//
// Run with: cargo run -p ports --bin prices_drive -- --worker   (in a window, self-driving)

use crate::prices::{COLS, Table};
use crymbleui::{App, Mailbox, Ui};
use std::cell::Cell;
use std::thread::JoinHandle;

/// The rows a fetch answers: `n` rows of the prices table
pub fn fetch(n: usize) -> Vec<[f64; COLS]> {
    Table::new(n).rows
}

pub struct Fetch {
    pub table: Table,
    pub loading: bool,
    /// The last worker started (a test joins it before it lets the clock pass)
    pub worker: Cell<Option<JoinHandle<()>>>,
}

impl Default for Fetch {
    fn default() -> Self {
        Fetch {
            table: Table::new(0),
            loading: false,
            worker: Cell::new(None),
        }
    }
}

impl App for Fetch {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Prices", 1290, 900).children(|ui| {
            ui.vstack().spacing(4.0).padding(4.0).children(|ui| {
                ui.hstack().spacing(6.0).children(|ui| {
                    ui.button("Load").id("load").action(|s| {
                        if s.loading {
                            return;
                        }
                        s.loading = true;
                        let w = s.spawn(move |mb: Mailbox<Fetch>| {
                            let rows = fetch(10_000);
                            mb.post(move |s| {
                                s.table.rows = rows;
                                s.loading = false;
                            });
                        });
                        s.worker.set(Some(w));
                    });
                    let status = if self.loading {
                        "loading".to_string()
                    } else {
                        format!("{} rows", self.table.rows.len())
                    };
                    ui.text(status).id("rows");
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.table).id("prices");
                });
            });
        });
    }
}
