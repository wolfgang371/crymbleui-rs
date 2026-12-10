// The prices table in a window, driving itself: 10,000 x 100 numbers in a VirtualMatrix; from its start, timers
// (`after`) change every cell's number twice (each a rebuild: every cell in view made again), add 1,000 rows (the
// matrix follows the new count) and quit, and `run` returns. With `--panic` a timer arms the grid, whose next cell
// panics: the window closes and the panic comes back to `main`. It does not scroll: no command scrolls a widget (the
// scrolled frames are proved headless, the `wheel` act of tests/matrix.rs and the sweep). With `--worker` the table
// starts empty and a worker thread fetches its 10,000 rows (`ports::fetch`): its post reaches the GUI thread through
// the mailbox's tick, the only timer then (no input), the rows show, and it quits.
//
//   cargo run -p ports --bin prices_drive [-- --panic | --worker]
use crymbleui::{App, Commands, Error, Grid, Mailbox, State, Ui};
use ports::prices::{COLS, Table};
use std::time::Duration;

const STEP: Duration = Duration::from_millis(400);

// The app is its own grid: the lens is `|s| s`
struct Drive {
    table: Table,
    armed: bool,
    panic: bool,
    worker: bool,
}

impl Grid<Drive> for Drive {
    fn row_count(&self) -> usize {
        self.table.rows.len()
    }
    fn col_count(&self) -> usize {
        COLS
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Drive>) {
        assert!(!self.armed, "prices_drive: a cell's paint panics on purpose");
        self.table.cell_paint(row, col, ui)
    }
}

impl App for Drive {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Prices", 1290, 900).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(format!("{} rows, offset {}", self.table.rows.len(), self.table.offset))
                    .id("rows");
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| s).id("prices");
                });
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        if s.worker {
            s.spawn(|mb: Mailbox<Drive>| {
                let rows = ports::fetch::fetch(10_000);
                mb.post(move |s| {
                    s.table.rows = rows;
                    println!("prices_drive: the worker's rows arrived: {}", s.table.rows.len());
                    s.after(STEP, |s| s.quit());
                });
            });
            return;
        }
        if s.panic {
            s.after(STEP, |s| s.armed = true);
            s.after(STEP * 8, |s| {
                println!("prices_drive: the window did not quit on the cell's panic");
                s.quit();
            });
            return;
        }
        s.after(STEP, |s| {
            s.table.offset += 1.0;
            s.after(STEP, |s| {
                s.table.offset += 1.0;
                s.after(STEP, |s| {
                    s.table.grow(1000);
                    s.after(STEP, |s| {
                        println!("prices_drive: rows={} offset={}", s.table.rows.len(), s.table.offset);
                        assert_eq!((s.table.rows.len(), s.table.offset), (11_000, 2.0));
                        s.quit();
                    });
                });
            });
        });
    }
}

fn main() -> Result<(), Error> {
    let panic = std::env::args().any(|a| a == "--panic");
    let worker = std::env::args().any(|a| a == "--worker");
    crymbleui::run(move || Drive {
        table: Table::new(if worker { 0 } else { 10_000 }),
        armed: false,
        panic,
        worker,
    })?;
    println!("prices_drive: the window closed by itself");
    Ok(())
}
