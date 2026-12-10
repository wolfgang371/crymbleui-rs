// Matrices through the real boundary: what crosses and when (the counters: a cell crossing per cell crymbleui makes,
// a structure crossing per build, nothing on a frame that makes no cell), the structure followed (a count change
// shown), a cell's action the one it showed although its place answers otherwise since, the actions kept for the
// cells shown - freed as cells leave, at a rebuild, with the matrix and with the app, bounded while scrolling through
// the whole table - and the failures of a grid, each a named panic out of the act that caused it, the app poisoned.
// The prices and sticky ports against their Crystal twins (pixels, text, tree) are the port sweep's (tests/sweep.rs).

use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{App, Commands, Grid, TextInputMode, Ui};
use ports::prices::{Prices, Table};
use ports::sticky::Sticky;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

// The counters a step changes: cells made, structures asked, builds
fn step<A: App>(ui: &mut Headless<A>, f: impl FnOnce(&mut Headless<A>)) -> [u64; 3] {
    let a = ui.counters();
    f(ui);
    let b = ui.counters();
    let d = |f: fn(&Counters) -> u64| f(&b) - f(&a);
    [d(|c| c.cells), d(|c| c.structures), d(|c| c.builds)]
}

// A table that counts the cells Rust is asked for, and fails or lies on purpose
struct Probe {
    rows: usize,
    painted: Cell<u64>,
    shrink: Cell<usize>,
    boom: &'static str,
}

impl Grid<Probing> for Probe {
    fn row_count(&self) -> usize {
        assert!(self.boom != "row_count", "row_count fails on purpose");
        self.rows - self.shrink.get()
    }
    fn col_count(&self) -> usize {
        100
    }
    // crymbleui's own sizes, but for the faults (a grid answers a method whole: its own sizes are written as such)
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        assert!(self.boom != "sizes", "sizes fails on purpose");
        let rows = self.row_count();
        let row = |r: usize| match self.boom {
            "nan" if r == 7 => f64::NAN,
            "negative" => -1.0,
            _ => crymbleui::matrix_adapter::DEFAULT_ROW_HEIGHT,
        };
        (
            (0..rows).map(row).collect(),
            vec![crymbleui::matrix_adapter::DEFAULT_COLUMN_WIDTH; 100],
        )
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Probing>) {
        self.painted.set(self.painted.get() + 1);
        match self.boom {
            "cell_paint" if row == 3 => panic!("cell_paint fails on purpose"),
            "index" => {
                let data = [0.0; 4];
                ui.text(format!("{}", data[row + 10]));
            }
            "two" if row == 1 => {
                ui.text("a");
                ui.text("b");
            }
            "none" if row == 1 => {}
            "nested" => {
                ui.virtual_matrix(|s: &Probing| &s.grid);
            }
            _ => {
                ui.text(format!("{row}.{col}")).padding(4.0);
            }
        }
    }
}

struct Probing {
    grid: Probe,
    boom: &'static str,
}

impl Probing {
    fn new(rows: usize, boom: &'static str) -> Self {
        Probing {
            grid: Probe {
                rows,
                painted: Cell::new(0),
                shrink: Cell::new(0),
                boom: "",
            },
            boom,
        }
    }
}

impl App for Probing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Probe", 1290, 900).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Arm").id("arm").action(|s| s.grid.boom = s.boom);
                ui.button("Touch").id("touch").action(|s| s.grid.rows += 0);
                ui.button("Peek").id("peek").action(|s| assert!(s.grid.rows > 0));
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.grid).id("m");
                });
            });
        });
    }
}

#[test]
fn the_first_frame_crosses_once_per_cell_made_bounded_by_the_view_not_the_table() {
    testing::run(|| {
        let mut made = Vec::new();
        for rows in [10_000, 100] {
            let ui = Headless::new(Probing::new(rows, "")).unwrap();
            let c = ui.counters();
            assert_eq!(
                c.cells,
                ui.state().grid.painted.get(),
                "a crossing is a cell Rust writes"
            );
            assert_eq!(
                c.structures, c.builds,
                "each build that placed it asked its structure once"
            );
            made.push(c.cells);
        }
        println!(
            "[counters] start, cells made: 10,000 x 100 {}, 100 x 100 {}",
            made[0], made[1]
        );
        assert_eq!(
            made[0], made[1],
            "the same window makes the same cells, whatever the table's size"
        );
        assert!(
            made[0] > 300 && made[0] < 1000,
            "the creation region's cells: {}",
            made[0]
        );
    });
}

#[test]
fn a_frame_that_makes_no_cell_crosses_nothing() {
    testing::run(|| {
        let mut ui = Headless::new(Probing::new(10_000, "")).unwrap();
        let idle = step(&mut ui, |ui| {
            for _ in 0..20 {
                ui.advance(Duration::from_millis(100));
            }
        });
        assert_eq!(idle, [0, 0, 0], "20 frames of nothing: no crossing, no build");
        // a click that reads the state: no rebuild, no crossing
        assert_eq!(
            step(&mut ui, |ui| ui.click("peek")),
            [0, 0, 0],
            "an action that reads the state"
        );
    });
}

#[test]
fn a_scroll_crosses_for_the_cells_that_came_into_view_only() {
    testing::run(|| {
        let mut ui = Headless::new(Probing::new(10_000, "")).unwrap();
        let first = ui.counters().cells;
        let row = step(&mut ui, |ui| ui.wheel("m", -1.0));
        let page = step(&mut ui, |ui| ui.wheel("m", -27.0));
        let mut frames = [0; 3];
        for _ in 0..20 {
            let s = step(&mut ui, |ui| ui.wheel("m", -1.0));
            frames = [frames[0] + s[0], frames[1] + s[1], frames[2] + s[2]];
        }
        println!("[counters] scroll (cells, structures, builds): a row {row:?}, a page {page:?}, 20 rows {frames:?}");
        assert_eq!(row[1..], [0, 0], "a scroll asks no structure and builds nothing");
        assert!(
            row[0] > 0 && row[0] <= 24,
            "a row's scroll makes a line of cells or two: {}",
            row[0]
        );
        assert!(
            page[0] > row[0] && page[0] < first,
            "a page makes fewer than the region holds: {page:?}"
        );
        assert_eq!(frames[1..], [0, 0]);
        assert!(
            frames[0] <= 20 * 24,
            "per frame at most two lines of cells, never every visible cell"
        );
        assert_eq!(
            ui.counters().cells,
            ui.state().grid.painted.get(),
            "every crossing is one cell, nothing else"
        );
    });
}

#[test]
fn a_rebuild_remakes_the_active_cells_and_asks_the_structure_once() {
    testing::run(|| {
        let mut ui = Headless::new(Probing::new(10_000, "")).unwrap();
        let first = ui.counters().cells;
        let rebuild = step(&mut ui, |ui| ui.click("touch"));
        println!("[counters] an unrelated rebuild (cells, structures, builds): {rebuild:?}; first frame {first}");
        assert_eq!(
            rebuild,
            [first, 1, 1],
            "crymbleui makes every active cell of the new matrix"
        );
    });
}

#[test]
fn a_row_count_change_shows_and_a_data_change_shows_without_an_announcement() {
    testing::run(|| {
        let mut ui = Headless::new(Prices { table: Table::new(30) }).unwrap();
        let shown = |ui: &mut Headless<Prices>| -> Vec<String> { ui.text_log().into_iter().map(|t| t.0).collect() };
        let start = shown(&mut ui);
        let v = |r: usize, c: usize, plus: f64| {
            format!("{:.2}", ((r * 7919 + c * 104_729) % 100_000) as f64 / 100.0 + plus)
        };
        assert!(start.contains(&v(2, 3, 0.0)), "cell (2, 3): {start:?}");
        ui.click("bump");
        let bumped = shown(&mut ui);
        assert!(bumped.contains(&v(2, 3, 1.0)), "every cell one more: {bumped:?}");
        ui.click("grow");
        assert_eq!(ui.text("rows"), "1030 rows");
        ui.wheel("prices", -2000.0); // to the end
        let end = shown(&mut ui);
        let last = v(1029, 0, 1.0);
        assert!(end.contains(&last), "the new last row shows {last}: {end:?}");
    });
}

// The act's panic, and that the app refuses every act after it
fn poisoned<A: App>(ui: &mut Headless<A>, act: impl FnOnce(&mut Headless<A>)) -> String {
    let p = catch_unwind(AssertUnwindSafe(|| act(ui))).expect_err("the act fails");
    let m = p
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    let again = catch_unwind(AssertUnwindSafe(|| ui.advance(Duration::from_millis(10)))).expect_err("poisoned");
    let again = again.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(again.contains("failed before"), "a poisoned app refuses: {again}");
    m
}

#[test]
fn a_panic_in_a_grid_method_fails_the_act_that_caused_it_and_poisons_the_app() {
    testing::run(|| {
        for (boom, says) in [
            ("cell_paint", "cell_paint fails on purpose"),
            ("row_count", "row_count fails on purpose"),
            ("sizes", "sizes fails on purpose"),
            ("index", "index out of bounds: the len is 4 but the index is 10"),
        ] {
            let mut ui = Headless::new(Probing::new(10_000, boom)).unwrap();
            let m = poisoned(&mut ui, |ui| ui.click("arm"));
            assert!(m.contains(says), "{boom}: {m}");
        }
    });
}

#[test]
fn a_cell_of_two_elements_or_none_or_a_matrix_and_sizes_that_do_not_hold_are_refused() {
    testing::run(|| {
        for (boom, says) in [
            (
                "two",
                "cell (1, 0) wrote more than one element: a cell is one (an hstack holds several)",
            ),
            ("none", "cell (1, 0) wrote no element: a cell is one"),
            ("nested", "a matrix inside a matrix's cell is not offered"),
            (
                "nan",
                "the row sizes (at byte 10) are not 10000 finite sizes of at least 0",
            ),
            (
                "negative",
                "the row sizes (at byte 10) are not 10000 finite sizes of at least 0",
            ),
        ] {
            let mut ui = Headless::new(Probing::new(10_000, boom)).unwrap();
            let m = poisoned(&mut ui, |ui| ui.click("arm"));
            assert!(m.contains(says), "{boom}: {m}");
        }
    });
}

#[test]
fn counts_that_shrink_without_a_state_write_are_a_named_panic() {
    testing::run(|| {
        let mut ui = Headless::new(Probing::new(10_000, "")).unwrap();
        ui.state().grid.shrink.set(9_990); // a Cell: no state write, no rebuild
        let m = poisoned(&mut ui, |ui| ui.wheel("m", -1.0));
        assert!(
            m.contains("of a 10 x 100 grid asked: its counts changed without a state write or an announcement"),
            "{m}"
        );
    });
}

#[test]
fn a_cells_actions_reach_the_state_an_input_writes_back_a_button_toggles() {
    testing::run(|| {
        let mut ui = Headless::new(Sticky::default()).unwrap();
        // the matrix's centre is the cell (5, 3): an input, which writes back what is typed, key by key
        let builds = ui.counters().builds;
        ui.type_text("matrix", "Zed");
        ui.press("Enter");
        assert_eq!(ui.state().sheet.value(5, 3), "Zed");
        assert_eq!(
            ui.counters().builds,
            builds,
            "the write-back is no state write: nothing rebuilt"
        );
        // the button cell (11, 5): six lines down, two columns right; Space clicks it
        ui.click("matrix");
        for key in ["Down", "Down", "Down", "Down", "Down", "Down", "Right", "Right"] {
            ui.press(key);
        }
        let before = ui.counters();
        ui.press("Space");
        assert!(ui.state().checked, "the button cell's action toggled the app's state");
        let after = ui.counters();
        assert_eq!(after.actions - before.actions, 1);
        assert_eq!(
            after.structures - before.structures,
            1,
            "its rebuild asked the structure once"
        );
    });
}

// An input cell whose element follows its edit, kept without a state write: the input alone while the edit is empty,
// a "clear" button then the input once it has one
#[derive(Default)]
struct Edits {
    edits: RefCell<HashMap<(usize, usize), String>>,
}

impl Grid<Editing> for Edits {
    fn row_count(&self) -> usize {
        20
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, r: usize, c: usize, ui: &mut Ui<Editing>) {
        let e = self.edits.borrow().get(&(r, c)).cloned().unwrap_or_default();
        let input = move |ui: &mut Ui<Editing>, e: String| {
            ui.text_input()
                .value(e)
                .mode(TextInputMode::QuickEntry)
                .action(move |s, v| {
                    s.grid.edits.borrow_mut().insert((r, c), v);
                });
        };
        if e.is_empty() {
            input(ui, e);
        } else {
            ui.hstack().children(|ui| {
                ui.button("clear").action(move |s| s.cleared.push((r, c)));
                input(ui, e);
            });
        }
    }
}

#[derive(Default)]
struct Editing {
    grid: Edits,
    cleared: Vec<(usize, usize)>,
}

impl App for Editing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("E", 720, 440).children(|ui| {
            ui.expanded().children(|ui| {
                ui.virtual_matrix(|s| &s.grid).id("m");
            });
        });
    }
}

#[test]
fn a_cell_reshaped_by_an_interior_edit_runs_the_input_it_showed_key_by_key() {
    testing::run(|| {
        let mut ui = Headless::new(Editing::default()).unwrap();
        let builds = ui.counters().builds;
        ui.type_text("m", "Zed");
        let edits = ui.state().grid.edits.borrow().clone();
        assert_eq!(
            edits.into_values().collect::<Vec<_>>(),
            ["Zed"],
            "every key typed into the shown input"
        );
        assert!(
            ui.state().cleared.is_empty(),
            "the button its place writes since never ran"
        );
        assert_eq!(ui.counters().builds, builds, "no state write, no rebuild");
    });
}

// Rows the app reorders through a `RefCell` (no state write, no rebuild): each row's cells delete its id
struct Rows {
    ids: RefCell<Vec<u32>>,
}

impl Grid<Deleting> for Rows {
    fn row_count(&self) -> usize {
        self.ids.borrow().len()
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, r: usize, _c: usize, ui: &mut Ui<Deleting>) {
        let id = self.ids.borrow()[r];
        ui.button(format!("del {id}")).action(move |s| s.deleted.push(id));
    }
}

struct Deleting {
    grid: Rows,
    deleted: Vec<u32>,
}

impl App for Deleting {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("D", 720, 440).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Insert")
                    .id("insert")
                    .action(|s| s.grid.ids.borrow_mut().insert(0, 99));
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.grid).id("m");
                });
            });
        });
    }
}

fn deleting() -> Deleting {
    Deleting {
        grid: Rows {
            ids: RefCell::new((0..20).collect()),
        },
        deleted: Vec::new(),
    }
}

#[test]
fn a_click_on_a_cell_runs_the_row_it_showed_after_rows_moved_under_it() {
    testing::run(|| {
        // the control: a click on the matrix's centre deletes the row shown there
        let mut ui = Headless::new(deleting()).unwrap();
        ui.click("m");
        let shown = ui.state().deleted.clone();
        assert_eq!(shown.len(), 1, "the centre cell's button: {shown:?}");
        drop(ui);
        // a row inserted at the top without a state write: the cell at the centre still shows its row
        let mut ui = Headless::new(deleting()).unwrap();
        let builds = ui.counters().builds;
        ui.click("insert");
        assert_eq!(ui.counters().builds, builds, "the insert is no state write");
        ui.click("m");
        assert_eq!(
            ui.state().deleted,
            shown,
            "the row the clicked cell shows, not the one at its place now"
        );
    });
}

// Rows of 100 buttons, each cell's action holding a witness: the witnesses alive (but the grid's own) are the actions
// Rust keeps for the cells shown
struct Witnessed(std::rc::Rc<()>, usize);

impl Grid<Witnessing> for Witnessed {
    fn row_count(&self) -> usize {
        self.1
    }
    fn col_count(&self) -> usize {
        100
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Witnessing>) {
        let w = self.0.clone();
        ui.button(format!("{row}.{col}")).action(move |s| {
            let _ = &w;
            s.pressed.push((row, col));
        });
    }
}

struct Witnessing {
    grid: Witnessed,
    shown: bool,
    pressed: Vec<(usize, usize)>,
}

impl App for Witnessing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("W", 1290, 900).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Touch").id("touch").action(|s| s.shown |= false);
                ui.button("Hide").id("hide").action(|s| s.shown = false);
                if self.shown {
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(|s| &s.grid).id("m");
                    });
                }
            });
        });
    }
}

fn witnessing(rows: usize) -> (Witnessing, std::rc::Rc<()>) {
    let w = std::rc::Rc::new(());
    let app = Witnessing {
        grid: Witnessed(w.clone(), rows),
        shown: true,
        pressed: Vec::new(),
    };
    (app, w)
}

#[test]
fn the_actions_kept_go_as_cells_leave_at_a_rebuild_with_the_matrix_and_with_the_app() {
    testing::run(|| {
        let (app, w) = witnessing(10_000);
        let kept = || std::rc::Rc::strong_count(&w) - 2;
        let mut ui = Headless::new(app).unwrap();
        let live = ui.counters().cells as usize;
        assert_eq!(kept(), live, "every cell made at the start is shown: its action kept");
        for _ in 0..10 {
            ui.wheel("m", -27.0);
        }
        let c = ui.counters();
        println!(
            "[kept] start {live}; ten pages down: {} cells made, {} kept, {} cells-left events",
            c.cells,
            kept(),
            c.cells_left
        );
        assert!(
            c.cells_left > 0 && c.cells_left <= 6,
            "about one event in two pages, never one a frame: {}",
            c.cells_left
        );
        assert!(
            kept() < c.cells as usize / 2,
            "the cells scrolled out are freed: {} of {}",
            kept(),
            c.cells
        );
        // the cell clicked runs its own action after all that
        ui.click("m");
        assert_eq!(ui.state().pressed.len(), 1);
        let before = ui.counters().cells;
        ui.click("touch");
        let made = (ui.counters().cells - before) as usize;
        assert!(
            kept() <= made,
            "a rebuild drops the last build's: {} kept, {made} made by it",
            kept()
        );
        ui.click("hide");
        assert_eq!(kept(), 0, "the matrix left the tree: nothing kept");
        drop(ui);
        let (app, w) = witnessing(10_000);
        let mut ui = Headless::new(app).unwrap();
        ui.wheel("m", -27.0);
        assert!(std::rc::Rc::strong_count(&w) > 2);
        drop(ui);
        assert_eq!(
            std::rc::Rc::strong_count(&w),
            1,
            "the app's end drops every action kept"
        );
    });
}

// The doubling's steady state comes within a few looks: 2,000 rows (some 60 pages) show the bound a larger table has
#[test]
fn scrolling_through_the_whole_matrix_keeps_at_most_twice_the_shown_cells_and_one_steps() {
    testing::run(|| {
        let (app, w) = witnessing(2_000);
        let kept = || std::rc::Rc::strong_count(&w) - 2;
        let mut ui = Headless::new(app).unwrap();
        let live = ui.counters().cells as usize;
        let (mut most, mut made_most, mut steps) = (kept(), 0, 0);
        // a page down at a time until a page makes no cell: the last row is in view
        loop {
            let before = ui.counters().cells;
            ui.wheel("m", -27.0);
            let made = (ui.counters().cells - before) as usize;
            made_most = made_most.max(made);
            most = most.max(kept());
            steps += 1;
            if made == 0 || steps == 1000 {
                break;
            }
        }
        let c = ui.counters();
        println!(
            "[kept] scrolled through 2,000 x 100 in {steps} pages: {} cells made, {} cells-left events; live at rest \
             {live}, made a step <= {made_most}, kept <= {most} (bound {})",
            c.cells,
            c.cells_left,
            2 * live + made_most
        );
        assert!(
            steps < 1000 && c.cells > 20_000,
            "it scrolled through: {} cells made",
            c.cells
        );
        assert!(
            most <= 2 * live + made_most,
            "kept {most}: more than twice the shown cells and one step's"
        );
        assert!(
            c.cells_left * 2 <= steps + 2,
            "the cells that left are told about once in two pages, never every frame: {} events in {steps} pages",
            c.cells_left
        );
    });
}

// The sideways wheel and the resize, headless: the matrix scrolls sideways (another frame than a plain wheel's, columns
// made that were not), a smaller window is a smaller frame with fewer cells made for it, and the window made its size
// again shows the frame it showed
#[test]
fn a_shift_wheel_scrolls_the_matrix_sideways_and_a_resize_changes_what_it_shows() {
    testing::run(|| {
        let mut ui = Headless::new(Prices::default()).unwrap();
        let start = ui.pixels();
        let made = ui.counters().cells;
        ui.wheel("prices", -3.0);
        let down = ui.pixels();
        ui.wheel("prices", 3.0);
        assert_eq!(ui.pixels(), start, "the plain wheel back: the start");
        ui.shift_wheel("prices", -3.0);
        let sideways = ui.pixels();
        assert!(
            sideways != start && sideways != down,
            "the shift wheel scrolls, and not down"
        );
        assert!(
            ui.counters().cells > made,
            "columns came into view: cells made for them"
        );
        ui.shift_wheel("prices", 3.0);
        assert_eq!(ui.pixels(), start, "the shift wheel back: the start");

        let before = ui.counters().cells;
        ui.resize(640, 420);
        assert_eq!(ui.pixels().len(), 640 * 420 * 4, "the frame is the window's new size");
        ui.wheel("prices", -10.0);
        let small = ui.counters().cells - before;
        ui.wheel("prices", 10.0);
        ui.resize(1290, 900);
        assert_eq!(ui.pixels(), start, "the window its size again: the start");
        let before = ui.counters().cells;
        ui.wheel("prices", -10.0);
        let large = ui.counters().cells - before;
        assert!(
            small < large,
            "a page in the smaller window makes fewer cells: {small} against {large}"
        );
    });
}

// MERGED CELLS: a grid whose spans the app's state picks (`mode`), which records the cells it paints
struct Merges {
    mode: &'static str,
    painted: RefCell<std::collections::HashSet<(usize, usize)>>,
}

impl Merges {
    fn new(mode: &'static str) -> Self {
        Merges {
            mode,
            painted: RefCell::new(Default::default()),
        }
    }
}

impl Grid<Merging> for Merges {
    fn row_count(&self) -> usize {
        1000
    }
    fn col_count(&self) -> usize {
        10
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Merging>) {
        self.painted.borrow_mut().insert((row, col));
        ui.text(format!("{row}.{col}")).padding(4.0);
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        let alone = ((row, col), (row, col));
        match self.mode {
            // a block, and a header row whose first two cells merge
            "block" if (2..=4).contains(&row) && (1..=3).contains(&col) => ((2, 1), (4, 3)),
            "block" | "moved" if row == 0 && col < 2 => ((0, 0), (0, 1)),
            // the block moved one row down and one column right
            "moved" if (3..=5).contains(&row) && (2..=4).contains(&col) => ((3, 2), (5, 4)),
            "overlap" if (row, col) == (3, 4) => ((3, 4), (4, 5)),
            "past" if (row, col) == (3, 9) => ((3, 9), (3, 10)),
            "boom" if row == 5 => panic!("cell_get_bounding_box fails on purpose"),
            "block" | "moved" | "overlap" | "past" | "boom" => alone,
            _ => <Probe as Grid<Probing>>::cell_get_bounding_box(&Probe::blank(), row, col),
        }
    }
}

impl Probe {
    fn blank() -> Self {
        Probe {
            rows: 1,
            painted: Cell::new(0),
            shrink: Cell::new(0),
            boom: "",
        }
    }
}

struct Merging {
    grid: Merges,
    other: Merges,
    arm: &'static str,
}

impl App for Merging {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Merges", 1290, 900).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Arm").id("arm").action(|s| s.grid.mode = s.arm);
                ui.button("Touch").id("touch").action(|s| s.other.mode = "");
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.grid).id("m");
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.other).id("n");
                });
            });
        });
    }
}

fn merging(mode: &'static str, other: &'static str, arm: &'static str) -> Headless<Merging> {
    Headless::new(Merging {
        grid: Merges::new(mode),
        other: Merges::new(other),
        arm,
    })
    .unwrap()
}

// Whether cell `cell` of grid `g` was painted (since its painted set was last cleared)
fn painted(g: &Merges, cell: (usize, usize)) -> bool {
    g.painted.borrow().contains(&cell)
}

#[test]
fn a_merged_cell_is_painted_once_by_its_top_left_one_tile_crossing_for_its_many_questions() {
    testing::run(|| {
        let mut ui = merging("block", "", "moved");
        let c = ui.counters();
        {
            let s = ui.state();
            let g = &s.grid;
            assert!(
                painted(g, (2, 1)) && !painted(g, (3, 2)) && !painted(g, (4, 3)),
                "the block (2, 1)-(4, 3) is painted by its top-left cell only"
            );
            assert!(
                painted(g, (0, 0)) && !painted(g, (0, 1)),
                "the header row's merge likewise"
            );
            assert!(
                painted(g, (5, 1)) && painted(g, (2, 4)),
                "the cells beside the block are their own"
            );
        }
        // the first frame's tiles: the view's rows (a tile's 16) of the one tile column, per build; the other
        // matrix answers none - one tile, then crymbleui's default
        println!(
            "[counters] merged cells, start: tiles asked {}, builds {}",
            c.spans, c.builds
        );
        assert!(c.spans >= 2 && c.spans <= 6 * c.builds, "tiles asked: {}", c.spans);
        let idle = step(&mut ui, |ui| ui.advance(Duration::from_millis(16)));
        let s0 = ui.counters().spans;
        ui.advance(Duration::from_millis(16));
        assert_eq!(
            (idle, ui.counters().spans - s0),
            ([0, 0, 0], 0),
            "an idle frame asks nothing"
        );
        let s0 = ui.counters().spans;
        ui.wheel("m", -1.0);
        let scrolled = ui.counters().spans - s0;
        assert!(
            scrolled <= 2,
            "a row's scroll asks at most the tiles that came into view: {scrolled}"
        );
    });
}

#[test]
fn spans_changed_by_an_action_show_at_once_the_old_ones_gone() {
    testing::run(|| {
        let mut ui = merging("block", "", "moved");
        ui.state().grid.painted.borrow_mut().clear();
        ui.click("arm");
        let g = &ui.state().grid;
        assert!(
            painted(g, (3, 2)) && !painted(g, (4, 3)) && !painted(g, (5, 4)),
            "the moved block (3, 2)-(5, 4) is painted by its top-left cell"
        );
        assert!(
            painted(g, (2, 1)) && painted(g, (2, 2)),
            "the old block's cells are their own again"
        );
    });
}

// A grid whose type writes no span (crymbleui's default for every cell), twice over, and an action that touches the
// state
struct Unspanned;

impl Grid<Unspanning> for Unspanned {
    fn row_count(&self) -> usize {
        1000
    }
    fn col_count(&self) -> usize {
        10
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Unspanning>) {
        ui.text(format!("{row},{col}"));
    }
}

struct Unspanning {
    grid: Unspanned,
    other: Unspanned,
    touched: bool,
}

impl App for Unspanning {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Unspanned", 1290, 900).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Touch").id("touch").action(|s| s.touched = !s.touched);
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.grid).id("m");
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.other).id("n");
                });
            });
        });
    }
}

#[test]
fn a_grid_whose_type_writes_no_span_is_asked_one_tile_per_build() {
    testing::run(|| {
        let mut ui = Headless::new(Unspanning {
            grid: Unspanned,
            other: Unspanned,
            touched: false,
        })
        .unwrap();
        let c = ui.counters();
        assert!(
            c.spans >= 2 && c.spans <= 2 * c.builds,
            "one tile each matrix each build a frame follows: {} tiles, {} builds",
            c.spans,
            c.builds
        );
        let s0 = ui.counters().spans;
        ui.wheel("m", -27.0);
        ui.advance(Duration::from_millis(16));
        assert_eq!(ui.counters().spans - s0, 0, "nothing asked until the next build");
        let b0 = ui.counters();
        ui.click("touch");
        let b1 = ui.counters();
        assert_eq!(
            b1.spans - b0.spans,
            2 * (b1.builds - b0.builds),
            "asked again after a build"
        );
    });
}

#[test]
fn a_grid_handing_every_span_on_is_asked_the_tiles_it_shows_and_paints_every_cell() {
    testing::run(|| {
        let mut ui = merging("", "", "");
        {
            let s = ui.state();
            assert!(
                painted(&s.grid, (0, 1)) && painted(&s.grid, (3, 2)),
                "every cell its own"
            );
        }
        let s0 = ui.counters().spans;
        ui.state().grid.painted.borrow_mut().clear();
        ui.wheel("m", -27.0);
        ui.advance(Duration::from_millis(16));
        let paged = ui.counters().spans - s0;
        assert!(
            (1..=4).contains(&paged),
            "a page's scroll asks the tiles that came into view, as for a grid that answers: {paged}"
        );
        let g = &ui.state().grid;
        let shown: Vec<_> = g
            .painted
            .borrow()
            .iter()
            .copied()
            .filter(|&(r, c)| r >= 20 && c < 2)
            .collect();
        assert!(
            shown.len() >= 4 && shown.iter().all(|&(r, _)| painted(g, (r, 0)) && painted(g, (r, 1))),
            "the cells scrolled to each their own: {shown:?}"
        );
    });
}

#[test]
fn two_matrices_answer_their_own_spans_and_two_apps_one_after_the_other_theirs() {
    testing::run(|| {
        let ui = merging("", "block", "");
        {
            let s = ui.state();
            let (g, o) = (&s.grid, &s.other);
            assert!(painted(g, (3, 2)), "m answers none: every cell its own");
            assert!(painted(o, (2, 1)) && !painted(o, (3, 2)), "n merges its block");
        }
        drop(ui);
        let ui = merging("block", "", "");
        let s = ui.state();
        let (g, o) = (&s.grid, &s.other);
        assert!(painted(g, (2, 1)) && !painted(g, (3, 2)), "the second app's m merges");
        assert!(
            painted(o, (3, 2)),
            "and its n does not: nothing of the first app's carries"
        );
    });
}

#[test]
fn a_panic_in_a_span_and_an_out_of_range_span_fail_the_act_and_poison_the_app() {
    testing::run(|| {
        for (arm, says) in [
            ("boom", "cell_get_bounding_box fails on purpose"),
            (
                "past",
                "cell (3, 9) answered the span (3, 9)-(3, 10), past the matrix's 1000 x 10 cells",
            ),
        ] {
            let mut ui = merging("", "", arm);
            let m = poisoned(&mut ui, |ui| ui.click("arm"));
            assert!(m.contains(says), "{arm}: {m}");
        }
    });
}

#[test]
fn overlapping_spans_are_drawn_as_crymbleui_draws_them_both() {
    testing::run(|| {
        let mut ui = merging("", "", "overlap");
        ui.state().grid.painted.borrow_mut().clear();
        ui.click("arm");
        ui.wheel("m", -1.0);
        ui.wheel("m", 1.0);
        let g = &ui.state().grid;
        assert!(
            painted(g, (3, 4)) && painted(g, (3, 5)) && painted(g, (4, 5)),
            "(3, 4)-(4, 5) over (3, 5) and (4, 5), which answer themselves: all made, as in Crystal"
        );
    });
}

// THE ADAPTER through the real boundary: a write crymbleui asks when an edit commits, after the cell's own actions,
// the structure asked again after it; announcements through the matrix's handle; a panic in a def poisons the app

// A ledger of `rows` x 4 inputs; a commit stores the value and moves the cursor a row down, a value ending in "G"
// grows the table by 5 rows
struct Ledger {
    rows: Cell<usize>,
    data: RefCell<HashMap<(usize, usize), String>>,
    log: RefCell<Vec<String>>,
    boom: bool,
}

impl Grid<Booking> for Ledger {
    fn row_count(&self) -> usize {
        self.rows.get()
    }
    fn col_count(&self) -> usize {
        4
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Booking>) {
        let v = self
            .data
            .borrow()
            .get(&(row, col))
            .cloned()
            .unwrap_or(format!("{row}.{col}"));
        ui.text_input()
            .value(v)
            .mode(TextInputMode::QuickEntry)
            .action(move |s, v| {
                s.grid.log.borrow_mut().push(format!("action {row}.{col}={v}"));
            });
    }
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        assert!(!self.boom, "cell_assign fails on purpose");
        self.log.borrow_mut().push(format!("assign {row}.{col}={value}"));
        self.data.borrow_mut().insert((row, col), value.to_string());
        if value.ends_with('G') {
            self.rows.set(self.rows.get() + 5);
        }
        (row + 1, col)
    }
}

struct Booking {
    grid: Ledger,
    // what each announcement answered: in an action, and through the handle of the build being written
    announced: RefCell<Vec<bool>>,
    // a state write: a rebuild
    rebuilt: u32,
}

impl Booking {
    fn new(boom: bool) -> Self {
        Booking {
            grid: Ledger {
                rows: Cell::new(20),
                data: RefCell::default(),
                log: RefCell::default(),
                boom,
            },
            announced: RefCell::default(),
            rebuilt: 0,
        }
    }
}

impl App for Booking {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Ledger", 600, 400).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Grow").id("grow").action(|s| {
                    s.grid.rows.set(s.grid.rows.get() + 3);
                    let said = s
                        .find::<crymbleui::widget::VirtualMatrix>("m")
                        .map(|m| m.invalidate_all());
                    s.announced.borrow_mut().push(said == Some(true));
                    s.grid.log.borrow_mut().push("grow".into());
                });
                ui.button("Silent")
                    .id("silent")
                    .action(|s| s.grid.rows.set(s.grid.rows.get() + 3));
                ui.button("Rebuild").id("rebuild").action(|s| s.rebuilt += 1);
                ui.expanded().children(|ui| {
                    let m = ui.virtual_matrix(|s: &Booking| &s.grid).id("m").handle();
                    self.announced.borrow_mut().push(m.invalidate_all());
                });
            });
        });
    }
}

fn shown(ui: &mut Headless<Booking>) -> Vec<String> {
    ui.text_log().into_iter().map(|t| t.0).collect()
}

#[test]
fn a_commit_asks_the_write_after_the_cells_own_actions_and_its_answer_grows_the_table() {
    testing::run(|| {
        // two apps in turn: each its own grid, its own answers
        for _ in 0..2 {
            let mut ui = Headless::new(Booking::new(false)).unwrap();
            let before = ui.counters();
            ui.type_text("m", "ZG");
            ui.press("Enter");
            let log = ui.state().grid.log.borrow().clone();
            let at = log
                .iter()
                .position(|l| l.starts_with("assign"))
                .expect("the write asked");
            assert!(
                log[..at].iter().any(|l| l.starts_with("action")),
                "the cell's actions first: {log:?}"
            );
            assert!(log[at].ends_with("=ZG"), "{log:?}");
            assert_eq!(ui.state().grid.rows.get(), 25);
            let c = ui.counters();
            assert!(c.grid_answers > before.grid_answers, "the write crossed");
            assert_eq!(
                c.structures - before.structures,
                1,
                "the structure asked again after the write"
            );
            assert_eq!(
                c.builds, before.builds,
                "a write is no state write: no rebuild, as in Crystal"
            );
            ui.wheel("m", -100.0);
            assert!(
                shown(&mut ui).contains(&"24.0".to_string()),
                "the grown table's last row shows"
            );
            // the announcement through the build's handle said false each build
            assert!(ui.state().announced.borrow().iter().all(|a| !a));
        }
    });
}

#[test]
fn an_announcement_in_an_action_says_true_and_the_new_structure_shows_unannounced_it_shows_after_a_build() {
    testing::run(|| {
        let mut ui = Headless::new(Booking::new(false)).unwrap();
        let s0 = ui.counters().structures;
        ui.click("silent");
        ui.wheel("m", -100.0);
        assert!(
            !shown(&mut ui).contains(&"22.0".to_string()),
            "not announced: crymbleui keeps what it read"
        );
        assert_eq!(ui.counters().structures, s0, "an action that writes no state: no build");
        ui.click("grow");
        assert_eq!(ui.state().announced.borrow().last(), Some(&true));
        ui.advance(Duration::from_millis(20));
        assert_eq!(
            ui.counters().structures,
            s0 + 1,
            "asked again once, when crymbleui read it next"
        );
        ui.wheel("m", -100.0);
        assert!(shown(&mut ui).contains(&"25.0".to_string()), "26 rows now");
        ui.click("silent");
        ui.click("rebuild");
        ui.wheel("m", -100.0);
        assert!(
            shown(&mut ui).contains(&"28.0".to_string()),
            "a build placed the matrix: it read the grid whole"
        );
    });
}

#[test]
fn an_open_edit_commits_before_a_buttons_action_and_its_rebuild() {
    testing::run(|| {
        let mut ui = Headless::new(Booking::new(false)).unwrap();
        ui.type_text("m", "Q");
        ui.click("grow");
        let log = ui.state().grid.log.borrow().clone();
        let assign = log.iter().position(|l| l.starts_with("assign")).expect("committed");
        let grow = log.iter().position(|l| l == "grow").unwrap();
        assert!(assign < grow, "{log:?}");
    });
}

#[test]
fn a_panic_in_an_adapter_def_fails_the_act_that_caused_it_and_poisons_the_app() {
    testing::run(|| {
        let mut ui = Headless::new(Booking::new(true)).unwrap();
        ui.type_text("m", "Z");
        let m = poisoned(&mut ui, |ui| ui.press("Enter"));
        assert!(m.contains("cell_assign fails on purpose"), "{m}");
    });
}

// LEFT TO THE DEFAULT: a grid's def that is not written at all (its type's default) is crymbleui's for the whole matrix
// until the next build, but a written def that hands a cell on to ANOTHER grid's default is crymbleui's for that cell
// (that tile, that question) only - the cells it answers itself keep their answers, wherever they lie and whatever
// the view did before. An empty matrix, and counts that go to 0 and back, ask the grid nothing outside its counts.

// A grid that writes nothing but what it must: the defaults the others hand cells on to
struct Plain;

impl<S: 'static> Grid<S> for Plain {
    fn row_count(&self) -> usize {
        1
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<S>) {}
}

// A grid that merges a few cells (`mode`) and hands every other span on to `Plain`'s default; its `cell_has_content`
// and `cell_assign` hand their first question on likewise and log the others
struct Handing {
    rows: usize,
    mode: &'static str,
    handed: Cell<[bool; 2]>,
    painted: RefCell<std::collections::HashSet<(usize, usize)>>,
    log: RefCell<Vec<String>>,
}

impl Grid<Handed> for Handing {
    fn row_count(&self) -> usize {
        self.rows
    }
    fn col_count(&self) -> usize {
        6
    }
    // row 0 pinned (it scrolls out last) for "pinned"
    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        if self.mode == "pinned" && self.rows > 0 {
            ((1..self.rows).chain([0]).collect(), (0..6).collect())
        } else {
            Grid::<Handed>::scrollorder(&Plain)
        }
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Handed>) {
        self.painted.borrow_mut().insert((row, col));
        let id = format!("c{row}_{col}");
        if self.mode == "edit" {
            ui.text_input()
                .value(format!("{row}.{col}"))
                .mode(TextInputMode::QuickEntry)
                .id(id)
                .action(|_, _| {});
        } else {
            ui.text(format!("{row}.{col}")).id(id).padding(4.0);
        }
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        match self.mode {
            "early" if row == 2 && col < 2 => ((2, 0), (2, 1)),
            "late" if row == 40 && col < 2 => ((40, 0), (40, 1)),
            "pinned" if row == 0 && col < 2 => ((0, 0), (0, 1)),
            _ => Grid::<Handed>::cell_get_bounding_box(&Plain, row, col),
        }
    }
    fn cell_has_content(&self, row: usize, col: usize) -> bool {
        if self.hand_on(0) {
            return Grid::<Handed>::cell_has_content(&Plain, row, col);
        }
        self.log.borrow_mut().push(format!("content {row}.{col}"));
        true
    }
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        if self.hand_on(1) {
            return Grid::<Handed>::cell_assign(&Plain, row, col, value);
        }
        self.log.borrow_mut().push(format!("assign {row}.{col}={value}"));
        (row, col)
    }
}

impl Handing {
    // Whether def `k`'s question is its first (handed on)
    fn hand_on(&self, k: usize) -> bool {
        let mut h = self.handed.get();
        let first = !h[k];
        h[k] = true;
        self.handed.set(h);
        first
    }
}

// A grid that writes no span def at all, beside it
struct Bare {
    rows: usize,
}

impl Grid<Handed> for Bare {
    fn row_count(&self) -> usize {
        self.rows
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Handed>) {
        ui.text(format!("{row}.{col}")).padding(4.0);
    }
}

struct Handed {
    grid: Handing,
    bare: Bare,
}

impl App for Handed {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Handed", 600, 600).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Nop").id("nop").action(|s| assert!(s.grid.rows < usize::MAX));
                ui.button("Empty").id("empty").action(|s| {
                    s.grid.rows = 0;
                    s.bare.rows = 0;
                });
                ui.button("Fill").id("fill").action(|s| {
                    s.grid.rows = 1000;
                    s.bare.rows = 1000;
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s: &Handed| &s.grid).id("m");
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s: &Handed| &s.bare).id("b");
                });
            });
        });
    }
}

fn handed(rows: usize, mode: &'static str) -> Headless<Handed> {
    Headless::new(Handed {
        grid: Handing {
            rows,
            mode,
            handed: Cell::default(),
            painted: RefCell::default(),
            log: RefCell::default(),
        },
        bare: Bare { rows },
    })
    .unwrap()
}

fn made(ui: &Headless<Handed>, cell: (usize, usize)) -> bool {
    ui.state().grid.painted.borrow().contains(&cell)
}

#[test]
fn a_merge_beside_cells_handed_to_another_grids_default_stays_after_an_event_and_a_scroll_away_and_back() {
    testing::run(|| {
        let mut ui = handed(1000, "early");
        assert!(made(&ui, (2, 0)) && !made(&ui, (2, 1)), "merged at the start");
        ui.state().grid.painted.borrow_mut().clear();
        ui.click("nop");
        ui.wheel("m", -3.0);
        ui.wheel("m", 3.0);
        ui.advance(Duration::from_millis(16));
        assert!(
            made(&ui, (2, 0)) && !made(&ui, (2, 1)),
            "still merged after an event and a scroll down and back: (2, 0) made {}, (2, 1) made {}",
            made(&ui, (2, 0)),
            made(&ui, (2, 1))
        );
    });
}

#[test]
fn a_merge_past_the_first_tile_of_a_grid_handing_its_other_cells_on_shows_when_scrolled_to() {
    testing::run(|| {
        let mut ui = handed(1000, "late");
        ui.wheel("m", -14.0);
        ui.wheel("m", -14.0);
        ui.advance(Duration::from_millis(16));
        assert!(made(&ui, (40, 0)), "row 40 in view");
        assert!(
            !made(&ui, (40, 1)),
            "(40, 0)-(40, 1) merged: (40, 1) is not a cell of its own"
        );
    });
}

#[test]
fn a_pinned_merge_over_a_body_handed_to_another_grids_default_stays_while_the_body_scrolls() {
    testing::run(|| {
        let mut ui = handed(1000, "pinned");
        assert!(made(&ui, (0, 0)) && !made(&ui, (0, 1)), "merged at the start");
        ui.wheel("m", -14.0);
        ui.wheel("m", -14.0);
        ui.click("nop");
        ui.wheel("m", -14.0);
        ui.advance(Duration::from_millis(16));
        ui.click("fill");
        ui.wheel("m", -14.0);
        assert!(
            !made(&ui, (0, 1)),
            "the pinned merge's (0, 1) is never a cell of its own"
        );
    });
}

#[test]
fn an_answer_handed_on_once_is_still_asked_next_time() {
    testing::run(|| {
        let mut ui = handed(1000, "");
        ui.click("m");
        assert!(ui.state().grid.log.borrow().is_empty(), "the first question handed on");
        ui.click("m");
        let log = ui.state().grid.log.borrow().clone();
        assert!(
            log.iter().any(|l| l.starts_with("content")),
            "the next one answered: {log:?}"
        );
    });
}

#[test]
fn a_write_handed_on_once_is_still_asked_next_time() {
    testing::run(|| {
        let mut ui = handed(1000, "edit");
        ui.type_text("m", "a");
        ui.press("Enter");
        assert!(ui.state().grid.log.borrow().is_empty(), "the first commit handed on");
        ui.type_text("m", "b");
        ui.press("Enter");
        let log = ui.state().grid.log.borrow().clone();
        assert!(
            log.iter().any(|l| l.starts_with("assign") && l.ends_with("b")),
            "the next commit reaches the grid: {log:?}"
        );
    });
}

#[test]
fn an_empty_matrix_is_clicked_and_navigated_and_its_counts_go_to_0_and_back() {
    testing::run(|| {
        for mode in ["early", ""] {
            let mut ui = handed(0, mode);
            let c0 = ui.counters();
            ui.advance(Duration::from_millis(16));
            ui.click("m");
            ui.click("b");
            ui.press("Down");
            ui.press("Right");
            let c1 = ui.counters();
            assert_eq!(c1.spans, c0.spans, "{mode}: no cell of an empty matrix is asked a span");
            ui.click("fill");
            if mode == "early" {
                assert!(made(&ui, (2, 0)) && !made(&ui, (2, 1)), "merged once filled");
            }
            ui.click("m");
            ui.press("Down");
            ui.click("empty");
            ui.advance(Duration::from_millis(16));
            ui.click("m");
            ui.click("b");
            ui.press("Up");
            ui.click("fill");
            ui.click("m");
            ui.press("Down");
            assert_eq!(ui.state().grid.rows, 1000, "{mode}: the app ran every act");
        }
    });
}

// ---- EVERY FRAME: the four defs crymbleui asks each frame it renders a matrix ----

// A grid answering the four as a Crystal adapter does (overlay_time_spec's highlight, fading over 3 s of crymbleui's
// clock), each question logged; or (`none`) writing none of them
struct Frames {
    rows: usize,
    since: Cell<Option<u64>>,
    log: RefCell<Vec<(&'static str, usize, usize)>>,
    painted: RefCell<Vec<(usize, usize)>>,
    // the def that panics; the last alpha answered for (5, 3)
    boom: Cell<&'static str>,
    alpha: Cell<u8>,
}

const FADE_MS: u64 = 3000;

fn now_ms() -> u64 {
    crymbleui::local_time("%s%L")
        .parse()
        .expect("crymbleui's clock in milliseconds")
}

impl Frames {
    fn new(rows: usize, boom: &'static str) -> Self {
        Frames {
            rows,
            since: Cell::new(None),
            log: RefCell::new(Vec::new()),
            painted: RefCell::new(Vec::new()),
            boom: Cell::new(boom),
            alpha: Cell::new(0),
        }
    }
    fn left(&self) -> u64 {
        self.since.get().map_or(0, |t| FADE_MS.saturating_sub(now_ms() - t))
    }
    fn asked(&self, d: &'static str, row: usize, col: usize) {
        assert_ne!(self.boom.get(), d, "{d} fails on purpose");
        self.log.borrow_mut().push((d, row, col));
    }
    // how often each def was asked since `from`: start_frame, cell_read, has_active_highlights, cell_highlight_alpha
    fn counted(&self, from: usize) -> [usize; 4] {
        let l = self.log.borrow();
        [
            "start_frame",
            "cell_read",
            "has_active_highlights",
            "cell_highlight_alpha",
        ]
        .map(|d| l[from..].iter().filter(|e| e.0 == d).count())
    }
}

impl Grid<Framing> for Frames {
    fn row_count(&self) -> usize {
        self.rows
    }
    fn col_count(&self) -> usize {
        10
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Framing>) {
        self.painted.borrow_mut().push((row, col));
        ui.text(format!("{row}.{col}"));
    }
    fn start_frame(&self) {
        self.asked("start_frame", 0, 0)
    }
    fn cell_read(&self, row: usize, col: usize) -> String {
        self.asked("cell_read", row, col);
        format!("{row}.{col}")
    }
    fn has_active_highlights(&self) -> bool {
        self.asked("has_active_highlights", 0, 0);
        self.left() > 0
    }
    fn cell_highlight_alpha(&self, row: usize, col: usize) -> u8 {
        self.asked("cell_highlight_alpha", row, col);
        if (row, col) == (5, 3) {
            self.alpha.set(u8::try_from(255 * self.left() / FADE_MS).unwrap());
            self.alpha.get()
        } else {
            0
        }
    }
}

// A grid that writes none of the four
struct Still;

impl Grid<Framing> for Still {
    fn row_count(&self) -> usize {
        1000
    }
    fn col_count(&self) -> usize {
        10
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Framing>) {
        ui.text(format!("{row}.{col}"));
    }
}

struct Framing {
    grid: Frames,
    other: Frames,
    still: Still,
    // which matrices the build places: "m" (grid), "n" (other), "s" (still)
    shown: &'static str,
}

impl App for Framing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("M", 600, 400).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text("plain").id("label");
                ui.button("Change").id("change").action(|s| {
                    s.grid.since.set(Some(now_ms()));
                    s.find::<crymbleui::widget::VirtualMatrix>("m")
                        .map(|m| m.invalidate_cell(5, 3));
                });
                if self.shown.contains('m') {
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(|s| &s.grid).id("m");
                    });
                }
                if self.shown.contains('n') {
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(|s| &s.other).id("n");
                    });
                }
                if self.shown.contains('s') {
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(|s| &s.still).id("s");
                    });
                }
            });
        });
    }
}

fn framing(rows: usize, boom: &'static str, shown: &'static str) -> Headless<Framing> {
    Headless::new(Framing {
        grid: Frames::new(rows, boom),
        other: Frames::new(rows, ""),
        still: Still,
        shown,
    })
    .unwrap()
}

#[test]
fn each_per_frame_def_is_asked_as_crymbleui_asks_a_crystal_adapters_idle_scrolled_and_fading_on_the_clock() {
    testing::run(|| {
        let mut ui = framing(1000, "", "m");
        let g = |ui: &Headless<Framing>| ui.state().grid.log.borrow().len();
        let mut at = g(&ui);
        let mut phase = |ui: &mut Headless<Framing>, act: &dyn Fn(&mut Headless<Framing>)| {
            act(ui);
            let c = ui.state().grid.counted(at);
            at = g(ui);
            c
        };
        let idle = phase(&mut ui, &|ui| {
            (0..5).for_each(|_| ui.advance(Duration::from_millis(16)))
        });
        assert_eq!(idle, [0, 0, 5, 0], "an idle frame asks has_active_highlights once");
        let wheel = phase(&mut ui, &|ui| ui.wheel("m", -1.0));
        let visible = wheel[1];
        assert!(
            wheel[0] == 1 && wheel[2] == 2 && wheel[3] == 0 && visible > 20,
            "a frame with matrix work: start_frame once, cell_read per visible cell, has_active_highlights twice: \
             {wheel:?}"
        );
        let change = phase(&mut ui, &|ui| ui.click("change"));
        assert_eq!(
            change[3],
            2 * visible,
            "the alphas of each visible cell, twice: {change:?}"
        );
        let fade = phase(&mut ui, &|ui| {
            (0..10).for_each(|_| ui.advance(Duration::from_millis(50)))
        });
        assert_eq!(
            fade,
            [0, 0, 20, 20 * visible],
            "every frame of the fade: no start_frame, the alphas twice"
        );
        let over = phase(&mut ui, &|ui| ui.advance(Duration::from_secs(3)));
        let after = phase(&mut ui, &|ui| {
            (0..3).for_each(|_| ui.advance(Duration::from_millis(16)))
        });
        assert_eq!((over[3], after), (0, [0, 0, 3, 0]), "none after the fade");
        // the alpha answered is the clock's: a fade a second in is two thirds left
        ui.click("change");
        ui.advance(Duration::from_secs(1));
        assert_eq!(ui.state().grid.alpha.get(), 170);
    });
}

#[test]
fn cell_read_is_asked_each_visible_cell_with_the_text_it_shows_after_an_announcement() {
    testing::run(|| {
        let mut ui = framing(1000, "", "m");
        ui.state().grid.painted.borrow_mut().clear();
        let at = ui.state().grid.log.borrow().len();
        ui.click("change");
        let shown = ui.text_log().iter().any(|t| t.0 == "5.3");
        let g = &ui.state().grid;
        let read: Vec<(usize, usize)> = g.log.borrow()[at..]
            .iter()
            .filter(|e| e.0 == "cell_read")
            .map(|e| (e.1, e.2))
            .collect();
        assert!(read.contains(&(5, 3)), "the announced cell is read: {read:?}");
        assert_eq!(
            g.painted.borrow().as_slice(),
            [(5, 3)],
            "the announced cell alone is made again"
        );
        assert!(shown, "its text shown");
    });
}

#[test]
fn a_grid_writing_none_of_the_four_crosses_once_for_each_then_not_until_a_build() {
    testing::run(|| {
        let mut ui = framing(1000, "", "s");
        ui.advance(Duration::from_millis(16));
        let a = ui.counters().grid_answers;
        for _ in 0..10 {
            ui.advance(Duration::from_millis(16));
        }
        ui.wheel("s", -1.0);
        ui.wheel("s", -27.0);
        assert_eq!(
            ui.counters().grid_answers - a,
            0,
            "nothing asked after the first answers"
        );
        let b = ui.counters();
        drop(ui.state_mut()); // a build: each asked once more
        ui.advance(Duration::from_millis(16));
        let c = ui.counters();
        assert!(c.builds > b.builds);
        assert!(
            (1..=3).contains(&(c.grid_answers - b.grid_answers)),
            "{}",
            c.grid_answers - b.grid_answers
        );
    });
}

#[test]
fn an_empty_matrix_asks_no_cell_and_two_matrices_each_their_own_grid() {
    testing::run(|| {
        let mut ui = framing(0, "", "m");
        ui.wheel("m", -1.0);
        ui.advance(Duration::from_millis(16));
        let c = ui.state().grid.counted(0);
        assert_eq!((c[1], c[3]), (0, 0), "no cell of an empty matrix: {c:?}");
        drop(ui);
        let mut ui = framing(1000, "", "mn");
        let (a, b) = (ui.state().grid.log.borrow().len(), ui.state().other.log.borrow().len());
        ui.click("change");
        (0..3).for_each(|_| ui.advance(Duration::from_millis(50)));
        let (m, n) = (ui.state().grid.counted(a), ui.state().other.counted(b));
        assert!(m[3] > 0 && n[3] == 0, "only m fades: {m:?} {n:?}");
        assert!(n[2] > 0, "n asked its own has_active_highlights: {n:?}");
    });
}

#[test]
fn a_panic_in_each_per_frame_def_fails_the_act_and_poisons_the_app() {
    testing::run(|| {
        for boom in [
            "start_frame",
            "cell_read",
            "has_active_highlights",
            "cell_highlight_alpha",
        ] {
            let mut ui = framing(1000, "", "m");
            ui.state().grid.boom.set(boom);
            let m = poisoned(&mut ui, |ui| {
                ui.click("change");
                (0..3).for_each(|_| ui.advance(Duration::from_millis(50)));
            });
            assert!(
                m.contains("fails on purpose") || m.contains("foreign side keeps its panic"),
                "{boom}: {m}"
            );
        }
    });
}

// ---- A MATRIX THAT LEAVES WITH AN OPEN EDIT: crymbleui commits the edit as the matrix leaves for good (the build
// that left it out went live; crymbleui disposes the old tree, the matrix lets its cells go, its open edit committed
// through its adapter). The commit reaches the grid that was edited, as a Crystal adapter's does: the same acts on the
// Crystal twin (host/spec/matrix_spec.cr, "a matrix that leaves with an open edit") write the same lines ----

// A grid of inputs whose commits are written to `writes` (shared, so they outlive the app)
struct Leaving {
    name: &'static str,
    writes: std::rc::Rc<RefCell<Vec<String>>>,
}

impl Grid<Leave> for Leaving {
    fn row_count(&self) -> usize {
        20
    }
    fn col_count(&self) -> usize {
        4
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Leave>) {
        ui.text_input()
            .value(format!("{}{row}.{col}", self.name))
            .mode(TextInputMode::QuickEntry)
            .action(|_, _| {});
    }
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        self.writes
            .borrow_mut()
            .push(format!("{} ({row},{col}) {value}", self.name));
        (row, col)
    }
}

// Matrix "ma" while `show_a`, "mb" below it when `two`; a timer hides "ma" a second in (an auto-refresh: no press
// commits the edit first); the lens holds `witness` (a lens table kept is a witness alive)
struct Leave {
    a: Leaving,
    b: Leaving,
    show_a: bool,
    two: bool,
    timer: bool,
    witness: std::rc::Rc<()>,
}

impl App for Leave {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("L", 600, 400).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Hide").id("hide").action(|s| s.show_a = false);
                if self.show_a {
                    let w = self.witness.clone();
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(move |s: &Leave| {
                            let _ = &w;
                            &s.a
                        })
                        .id("ma");
                    });
                }
                if self.two {
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(|s: &Leave| &s.b).id("mb");
                    });
                }
            });
        });
    }
    fn start(s: &mut crymbleui::State<'_, Self>) {
        if s.timer {
            s.after(Duration::from_secs(1), |s| s.show_a = false);
        }
    }
}

fn leave(two: bool, timer: bool) -> Headless<Leave> {
    let writes = || std::rc::Rc::new(RefCell::new(Vec::new()));
    Headless::new(Leave {
        a: Leaving {
            name: "a",
            writes: writes(),
        },
        b: Leaving {
            name: "b",
            writes: writes(),
        },
        show_a: true,
        two,
        timer,
        witness: std::rc::Rc::new(()),
    })
    .unwrap()
}

// The commits each grid heard
fn heard(ui: &Headless<Leave>) -> (Vec<String>, Vec<String>) {
    let s = ui.state();
    (s.a.writes.borrow().clone(), s.b.writes.borrow().clone())
}

#[test]
fn a_matrix_that_leaves_with_an_open_edit_commits_it_to_the_grid_edited() {
    testing::run(|| {
        // the twin's lines: one matrix, and a second one after it
        for (two, want) in [(false, "a (6,2) TYPED"), (true, "a (2,2) TYPED")] {
            let mut ui = leave(two, true);
            ui.click("ma");
            ui.type_text("ma", "TYPED");
            ui.advance(Duration::from_secs(2));
            ui.advance(Duration::from_millis(16));
            assert_eq!(heard(&ui), (vec![want.to_string()], vec![]), "two: {two}");
            ui.click("hide"); // not poisoned
        }
    });
}

#[test]
fn a_matrix_that_leaves_with_an_open_edit_and_returns_in_the_next_build_commits_each_edit_to_its_grid() {
    testing::run(|| {
        for two in [false, true] {
            let mut ui = leave(two, false);
            for (k, text) in ["ONE", "TWO"].into_iter().enumerate() {
                ui.click("ma");
                ui.type_text("ma", text);
                ui.state_mut().show_a = false; // the edit open
                assert_eq!(heard(&ui).0.len(), k + 1, "{text} committed as the matrix left");
                ui.state_mut().show_a = true; // back in the next build
                ui.advance(Duration::from_millis(16));
            }
            let (a, b) = heard(&ui);
            let want = if two {
                ["a (2,2) ONE", "a (2,2) TWO"]
            } else {
                ["a (6,2) ONE", "a (6,2) TWO"]
            };
            assert_eq!((a, b), (want.map(String::from).to_vec(), vec![]), "two: {two}");
        }
    });
}

#[test]
fn two_apps_in_turn_each_commit_a_left_matrixs_edit_to_their_own_grid() {
    testing::run(|| {
        for text in ["FIRST", "SECOND"] {
            let mut ui = leave(true, false);
            ui.click("ma");
            ui.type_text("ma", text);
            ui.state_mut().show_a = false;
            assert_eq!(heard(&ui), (vec![format!("a (2,2) {text}")], vec![]));
        }
    });
}

#[test]
fn an_app_that_ends_with_an_edit_open_commits_it_to_its_grid() {
    testing::run(|| {
        for two in [false, true] {
            let mut ui = leave(two, false);
            let (a, b) = (ui.state().a.writes.clone(), ui.state().b.writes.clone());
            ui.click("ma");
            ui.type_text("ma", "END");
            drop(ui);
            let want = if two { "a (2,2) END" } else { "a (6,2) END" };
            assert_eq!(
                (a.borrow().clone(), b.borrow().clone()),
                (vec![want.to_string()], vec![])
            );
        }
    });
}

#[test]
fn a_lens_table_left_behind_is_dropped_by_the_next_build_over_a_thousand_rebuilds() {
    testing::run(|| {
        let mut ui = leave(true, false);
        let w = ui.state().witness.clone();
        for k in 0..500 {
            ui.state_mut().show_a = true;
            if k % 10 == 0 {
                ui.click("ma");
                ui.type_text("ma", "x");
            }
            ui.state_mut().show_a = false;
        }
        ui.advance(Duration::from_millis(16));
        // the witness, the state's, and at most the live build's lens and the one before it
        assert!(std::rc::Rc::strong_count(&w) <= 4, "{}", std::rc::Rc::strong_count(&w));
        assert_eq!(heard(&ui).0.len(), 50, "every edit committed to a");
        assert!(heard(&ui).1.is_empty());
    });
}

// ---- A WRITTEN DEF THAT CALLS ONE OF ITS GRID'S UNWRITTEN DEFS answers itself: only a default of the def asked counts
// as "not answered" (as crymbleui's own defaults call others: `get_sizes` calls `get_scrollorder`, the drag's box
// the cell's). And an unwritten def called from the app's code answers crymbleui's default for it ----

struct Consulting {
    mode: &'static str,
    rows: Cell<usize>,
    painted: RefCell<std::collections::HashSet<(usize, usize)>>,
    assigns: RefCell<Vec<String>>,
}

impl Grid<Consult> for Consulting {
    fn row_count(&self) -> usize {
        self.rows.get()
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Consult>) {
        self.painted.borrow_mut().insert((row, col));
        if self.mode == "assign" {
            ui.text_input()
                .value(format!("{row}.{col}"))
                .mode(TextInputMode::QuickEntry)
                .action(|_, _| {});
        } else {
            ui.text(format!("{row}.{col}")).padding(4.0);
        }
    }
    // consults the header info (not written) before it answers a merge (2,0)-(2,1)
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        let _ = self.cell_get_header_info(row, col);
        if row == 2 && col < 2 {
            ((2, 0), (2, 1))
        } else {
            ((row, col), (row, col))
        }
    }
    // consults the name (not written); "+" appends a row
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        let name = self.cell_get_name(row, col);
        self.assigns.borrow_mut().push(format!("{name} {value}"));
        if value.ends_with('+') {
            self.rows.set(self.rows.get() + 1);
        }
        (row + 1, col)
    }
}

struct Consult {
    grid: Consulting,
}

impl App for Consult {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("C", 600, 400).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Nop").id("nop").action(|_| {});
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s: &Consult| &s.grid).id("m");
                });
            });
        });
    }
}

fn consult(mode: &'static str, rows: usize) -> Headless<Consult> {
    Headless::new(Consult {
        grid: Consulting {
            mode,
            rows: Cell::new(rows),
            painted: RefCell::default(),
            assigns: RefCell::default(),
        },
    })
    .unwrap()
}

#[test]
fn a_written_span_that_calls_an_unwritten_def_keeps_its_merge_after_an_event_and_a_scroll() {
    testing::run(|| {
        let mut ui = consult("span", 1000);
        ui.advance(Duration::from_millis(16));
        let merged = |ui: &Headless<Consult>| {
            let p = ui.state().grid.painted.borrow().clone();
            (p.contains(&(2, 0)), p.contains(&(2, 1)))
        };
        assert_eq!(merged(&ui), (true, false), "merged on the first frame");
        ui.state().grid.painted.borrow_mut().clear();
        ui.click("nop");
        ui.wheel("m", -3.0);
        ui.wheel("m", 3.0);
        ui.advance(Duration::from_millis(16));
        assert_eq!(merged(&ui), (true, false), "merged after an event and a scroll");
    });
}

#[test]
fn a_written_write_that_calls_an_unwritten_def_is_heard_each_commit_and_its_answer_shown() {
    testing::run(|| {
        let mut ui = consult("assign", 5);
        ui.advance(Duration::from_millis(16));
        let s0 = ui.counters().structures;
        assert!(!ui.state().grid.painted.borrow().iter().any(|c| c.0 == 5));
        ui.click("m");
        ui.press("Ctrl+Home");
        (0..4).for_each(|_| ui.press("Down"));
        (0..3).for_each(|_| ui.press("Right"));
        ui.type_text("m", "x+");
        ui.press("Enter");
        ui.advance(Duration::from_millis(16));
        assert_eq!(ui.state().grid.rows.get(), 6);
        assert_eq!(
            ui.counters().structures - s0,
            1,
            "the write's answer taken: the structure asked again"
        );
        assert!(
            ui.state().grid.painted.borrow().iter().any(|c| c.0 == 5),
            "the appended row shows"
        );
        ui.press("Ctrl+Home");
        ui.press("Down");
        ui.press("Right");
        ui.type_text("m", "y");
        ui.press("Enter");
        assert_eq!(
            *ui.state().grid.assigns.borrow(),
            ["4,3 x+", "1,1 y"],
            "both commits heard, the name crymbleui's default"
        );
    });
}

// ---- AN ANNOUNCEMENT'S ANSWER THROUGH A HANDLE NOT OF THE LIVE TREE
// The handle of the build being written answers false without crossing (its matrix reads its grid whole when made);
// one of an older build crosses and answers false (crymbleui no longer holds it), and its matrix reads nothing anew

struct Tally {
    rows: Cell<usize>,
}

impl Grid<Announcing> for Tally {
    fn row_count(&self) -> usize {
        self.rows.get()
    }
    fn col_count(&self) -> usize {
        2
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Announcing>) {
        ui.text(format!("{row}/{col}"));
    }
}

struct Announcing {
    grid: Tally,
    // the first build's handle; the answers of the announcements made in builds, and in actions
    first: Cell<Option<crymbleui::Handle<crymbleui::widget::VirtualMatrix>>>,
    in_build: RefCell<Vec<bool>>,
    said: RefCell<Vec<bool>>,
    // announcements each build makes through its own handle
    per_build: usize,
    rebuilt: u32,
}

impl App for Announcing {
    fn build(&self, ui: &mut Ui<Self>) {
        let _ = self.rebuilt;
        ui.window("A", 400, 300).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Rebuild").id("rebuild").action(|s| s.rebuilt += 1);
                ui.button("Old").id("old").action(|s| {
                    s.grid.rows.set(s.grid.rows.get() + 5);
                    let first = s.first.get().expect("kept");
                    s.said.borrow_mut().push(first.invalidate_all());
                    s.said.borrow_mut().push(first.invalidate_cell(0, 0));
                });
                ui.expanded().children(|ui| {
                    let m = ui.virtual_matrix(|s: &Announcing| &s.grid).id("m").handle();
                    if self.first.get().is_none() {
                        self.first.set(Some(m));
                    }
                    for _ in 0..self.per_build {
                        self.in_build.borrow_mut().push(m.invalidate_all());
                        self.in_build.borrow_mut().push(m.invalidate_cell(0, 0));
                    }
                });
            });
        });
    }
}

fn announcing(per_build: usize) -> Announcing {
    Announcing {
        grid: Tally { rows: Cell::new(4) },
        first: Cell::new(None),
        in_build: RefCell::default(),
        said: RefCell::default(),
        per_build,
        rebuilt: 0,
    }
}

#[test]
fn an_announcement_through_the_handle_of_the_build_being_written_is_false_and_never_crosses() {
    testing::run(|| {
        let mut calls = vec![];
        for per_build in [0, 5] {
            let mut ui = Headless::new(announcing(per_build)).unwrap();
            ui.click("rebuild");
            calls.push(ui.counters().calls);
            let builds = ui.counters().builds as usize;
            assert_eq!(*ui.state().in_build.borrow(), vec![false; 2 * builds * per_build]);
        }
        assert_eq!(
            calls[0], calls[1],
            "ten announcements a build through its own handle: no call crossed"
        );
    });
}

#[test]
fn an_announcement_through_an_older_builds_handle_is_false_and_the_matrix_reads_nothing_anew() {
    testing::run(|| {
        let mut ui = Headless::new(announcing(0)).unwrap();
        ui.click("rebuild");
        let (calls, structures) = (ui.counters().calls, ui.counters().structures);
        ui.click("old");
        assert_eq!(*ui.state().said.borrow(), vec![false, false]);
        assert_eq!(
            ui.counters().calls - calls,
            2,
            "each crossed: crymbleui says it holds that matrix no more"
        );
        ui.advance(Duration::from_millis(20));
        assert_eq!(ui.counters().structures, structures, "the structure is not asked again");
        let shown: Vec<String> = ui.text_log().into_iter().map(|t| t.0).collect();
        assert!(
            !shown.iter().any(|t| t.starts_with("4/")),
            "the rows grown unannounced are not shown: {shown:?}"
        );
    });
}

// ---- AN ANNOUNCEMENT OUTSIDE AN APP EVENT
// A grid that merges cells as it paints one, and announces it there through its matrix's handle: no action, command
// or hook follows to drop the host's span answers, so the announcement itself drops them

struct PaintMerging {
    merged: Cell<bool>,
    matrix: Cell<Option<crymbleui::Handle<crymbleui::widget::VirtualMatrix>>>,
    said: RefCell<Vec<bool>>,
}

impl Grid<PaintMerges> for PaintMerging {
    fn row_count(&self) -> usize {
        30
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<PaintMerges>) {
        if (row, col) == (8, 2) && !self.merged.replace(true) {
            let m = self.matrix.get().expect("the build's handle");
            self.said.borrow_mut().push(m.invalidate_all());
        }
        ui.text(format!("{row}/{col}"));
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if self.merged.get() && row < 2 && col < 2 {
            ((0, 0), (1, 1))
        } else {
            ((row, col), (row, col))
        }
    }
}

struct PaintMerges {
    grid: PaintMerging,
}

impl App for PaintMerges {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("M", 400, 300).children(|ui| {
            ui.expanded().children(|ui| {
                let m = ui.virtual_matrix(|s: &PaintMerges| &s.grid).id("m").handle();
                self.grid.matrix.set(Some(m));
            });
        });
    }
}

#[test]
fn an_announcement_a_grid_makes_as_it_paints_a_cell_drops_the_span_answers_kept() {
    testing::run(|| {
        let grid = PaintMerging {
            merged: Cell::new(false),
            matrix: Cell::new(None),
            said: RefCell::default(),
        };
        let mut ui = Headless::new(PaintMerges { grid }).unwrap();
        ui.advance(Duration::from_millis(20));
        ui.advance(Duration::from_millis(20));
        assert_eq!(
            *ui.state().grid.said.borrow(),
            vec![true],
            "announced once, from the cell's paint"
        );
        let shown: Vec<String> = ui.text_log().into_iter().map(|t| t.0).collect();
        assert!(shown.contains(&"0/0".to_string()), "{shown:?}");
        for covered in ["0/1", "1/0", "1/1"] {
            assert!(
                !shown.contains(&covered.to_string()),
                "{covered} lies under the merge: {shown:?}"
            );
        }
    });
}

// ---- A WRITE THAT MERGES
// A commit whose write merges cells, with no action in its cell: no app event drops the host's span answers, so the
// write does; the merge shows when its cells are made again (scrolled out and back), as crymbleui asks a Crystal
// adapter then

struct WriteMerging {
    merged: Cell<bool>,
}

impl Grid<WriteMerges> for WriteMerging {
    fn row_count(&self) -> usize {
        60
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<WriteMerges>) {
        ui.text_input()
            .value(format!("{row}/{col}"))
            .mode(TextInputMode::QuickEntry);
    }
    fn cell_assign(&self, row: usize, col: usize, _: &str) -> (usize, usize) {
        self.merged.set(true);
        (row, col)
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if self.merged.get() && row < 2 && col < 2 {
            ((0, 0), (1, 1))
        } else {
            ((row, col), (row, col))
        }
    }
}

struct WriteMerges {
    grid: WriteMerging,
}

impl App for WriteMerges {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("W", 400, 300).children(|ui| {
            ui.expanded().children(|ui| {
                ui.virtual_matrix(|s: &WriteMerges| &s.grid).id("m");
            });
        });
    }
}

#[test]
fn a_write_that_merges_cells_drops_the_span_answers_kept_its_merge_shows_when_made_again() {
    testing::run(|| {
        let mut ui = Headless::new(WriteMerges {
            grid: WriteMerging {
                merged: Cell::new(false),
            },
        })
        .unwrap();
        ui.click("m");
        ui.press("Ctrl+Home");
        ui.type_text("m", "x");
        ui.press("Enter");
        assert!(ui.state().grid.merged.get(), "the write was asked");
        ui.wheel("m", -400.0);
        ui.text_log(); // the text drawn so far
        ui.wheel("m", 400.0);
        ui.advance(Duration::from_millis(20));
        let shown: Vec<String> = ui.text_log().into_iter().map(|t| t.0).collect();
        assert!(shown.iter().any(|t| t.starts_with("0/0") || t == "x"), "{shown:?}");
        for covered in ["0/1", "1/0", "1/1"] {
            assert!(
                !shown.contains(&covered.to_string()),
                "{covered} lies under the merge: {shown:?}"
            );
        }
    });
}

// ---- MERGES CHANGED BY A STATE WRITE, AND ANNOUNCED
// Merges a state write changes show at once (the build asks crymbleui's matrix to read its cells again); merges
// changed through a `Cell` and announced show at once too - after a tile that answered none, which keeps its def to
// crymbleui's default until a build places the matrix again, unless the grid says it changed

struct Toggled {
    merged: Cell<bool>,
}

impl Grid<Toggling> for Toggled {
    fn row_count(&self) -> usize {
        30
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Toggling>) {
        ui.text(format!("{row}/{col}"));
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if self.merged.get() && row < 2 && col < 2 {
            ((0, 0), (1, 1))
        } else {
            ((row, col), (row, col))
        }
    }
}

struct Toggling {
    grid: Toggled,
    writes: u32,
}

impl App for Toggling {
    fn build(&self, ui: &mut Ui<Self>) {
        let _ = self.writes;
        ui.window("T", 400, 300).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Write").id("write").action(|s| {
                    s.writes += 1;
                    s.grid.merged.set(!s.grid.merged.get());
                });
                ui.button("Announce").id("announce").action(|s| {
                    s.grid.merged.set(!s.grid.merged.get());
                    if let Some(m) = s.find::<crymbleui::widget::VirtualMatrix>("m") {
                        m.invalidate_all();
                    }
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s: &Toggling| &s.grid).id("m");
                });
            });
        });
    }
}

#[test]
fn merges_a_state_write_changes_show_at_once_and_so_do_merges_announced() {
    testing::run(|| {
        for how in ["write", "announce"] {
            let mut ui = Headless::new(Toggling {
                grid: Toggled {
                    merged: Cell::new(false),
                },
                writes: 0,
            })
            .unwrap();
            for merged in [true, false, true] {
                ui.text_log(); // the text drawn so far
                ui.click(how);
                ui.advance(Duration::from_millis(20));
                assert_eq!(ui.state().grid.merged.get(), merged);
                let shown: Vec<String> = ui.text_log().into_iter().map(|t| t.0).collect();
                for cell in ["0/0", "0/1", "1/0", "1/1"] {
                    let under = merged && cell != "0/0";
                    assert_eq!(
                        shown.contains(&cell.to_string()),
                        !under,
                        "{how}: {cell} merged {merged}: {shown:?}"
                    );
                }
            }
        }
    });
}
