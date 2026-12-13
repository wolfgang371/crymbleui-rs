// Matrices above the boundary, through the grid and event trampolines as the library calls them (a fake table, no
// library; under Miri too): a matrix's place in the build (its lens slot), the structure answer (the counts, and the
// scroll order and sizes only when the grid answers them), a cell as one element written from the state as it is
// when asked, its actions kept under the id its answer carries - the ones a cell's action runs, whatever its place
// writes since - and freed when the host says the cell left, at the next build and with the app; and the failures - a
// cell past the counts, a count past i32, a lens the build has not, an id no shown cell holds, a panic in any of the
// grid's methods - each kept and poisoning the app.

use super::decode::{Decoder, dump, panic_text, tree};
use crate::app::Runtime;
use crate::app::{ADAPTER, SPANS};
use crate::boundary::fake;
use crate::generator::Set;
use crate::grid::{CELL, CELLS_LEFT};
use crate::{App, Grid, Ui};
use std::cell::Cell;

// A grid of numbers whose counts the test can change behind the state's back (`shrink`), and that panics on purpose
#[derive(Default)]
struct Numbers {
    rows: usize,
    shrink: Cell<usize>,
    order: bool,
    boom: &'static str,
}

impl<S: 'static> Grid<S> for Numbers {
    fn row_count(&self) -> usize {
        assert!(self.boom != "row_count", "row_count fails on purpose");
        self.rows - self.shrink.get()
    }
    fn col_count(&self) -> usize {
        assert!(self.boom != "col_count", "col_count fails on purpose");
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<S>) {
        assert!(self.boom != "cell_paint", "cell_paint fails on purpose");
        ui.text(format!("{row}.{col}")).padding(4.0);
    }
    // without `order` the default's (the crate's own marker: an app cannot answer "not answered" by a value)
    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        assert!(self.boom != "scroll_order", "scroll_order fails on purpose");
        if !self.order {
            return crate::grid::default::<Self, _>(crate::GRID_DEF_GET_SCROLLORDER, Default::default);
        }
        ((1..self.rows).chain([0]).collect(), vec![0, 1, 2])
    }
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        assert!(self.boom != "sizes", "sizes fails on purpose");
        if !self.order {
            return crate::grid::default::<Self, _>(crate::GRID_DEF_GET_SIZES, Default::default);
        }
        (vec![1.5; self.rows], vec![3.0, 5.0, 5.0])
    }
}

// A grid whose cells hold actions: (r, 0) a button and an input in an hstack, (r, 1) a text
struct Sheet;

impl Grid<Sheets> for Sheet {
    fn row_count(&self) -> usize {
        2
    }
    fn col_count(&self) -> usize {
        2
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Sheets>) {
        if col == 1 {
            ui.text("x");
            return;
        }
        ui.hstack().children(|ui| {
            ui.button("+").action(move |s| s.clicks.push(row));
            ui.text_input().action(move |s, v| s.typed.push((row, v)));
        });
    }
}

#[derive(Default)]
struct Sheets {
    a: Numbers,
    b: Numbers,
    sheet: Option<Sheet>,
    clicks: Vec<usize>,
    typed: Vec<(usize, String)>,
}

impl App for Sheets {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            ui.virtual_matrix(|s| &s.a).id("a").cursor_highlight_delta(-40);
            ui.virtual_matrix(|s| &s.b);
            if self.sheet.is_some() {
                ui.virtual_matrix(|s| s.sheet.as_ref().unwrap());
            }
        });
    }
}

fn app(a: Numbers) -> Runtime<Sheets> {
    let rt = Runtime::new(Sheets {
        a,
        b: Numbers {
            rows: 1,
            ..Numbers::default()
        },
        sheet: Some(Sheet),
        ..Sheets::default()
    });
    assert_eq!(fake::build(&rt), 0);
    rt
}

fn i32s(b: &mut &[u8]) -> i32 {
    let (v, rest) = b.split_at(4);
    *b = rest;
    i32::from_le_bytes(v.try_into().unwrap())
}

// The structure answer read as the host reads it: counts, then each array when present
fn structure(mut b: &[u8]) -> String {
    let b = &mut b;
    let mut s = format!("{} x {}", i32s(b), i32s(b));
    for what in ["order", "sizes"] {
        let (tag, rest) = b.split_first().unwrap();
        *b = rest;
        if *tag == 1 {
            for _ in 0..2 {
                let n = i32s(b) as usize;
                let items: Vec<String> = (0..n)
                    .map(|_| {
                        if what == "order" {
                            i32s(b).to_string()
                        } else {
                            let (v, rest) = b.split_at(8);
                            *b = rest;
                            f64::from_le_bytes(v.try_into().unwrap()).to_string()
                        }
                    })
                    .collect();
                write_items(&mut s, what, &items);
            }
        }
    }
    assert!(b.is_empty(), "the answer ends after its sizes");
    s
}

fn write_items(s: &mut String, what: &str, items: &[String]) {
    s.push_str(&format!(" {what} [{}]", items.join(" ")));
}

// A cell's answer: the id its actions are kept under, then its element
fn cell(rt: &Runtime<Sheets>, lens: u32, row: i32, col: i32) -> String {
    let (rc, b) = fake::grid(rt, lens, row, col);
    assert_eq!(
        rc,
        0,
        "the cell failed: {:?}",
        rt.take_failure().map(|p| panic_text(&p))
    );
    assert_eq!(b[..4], [0; 4], "a cell without actions: id 0");
    Decoder::new(dump(), &b[4..]).all(Set::Element)
}

#[test]
fn a_matrix_crosses_as_its_lens_slot_with_its_setters() {
    let (t, _, actions) = tree(Sheets {
        sheet: Some(Sheet),
        ..Sheets::default()
    });
    assert_eq!(
        t.trim_end(),
        "vstack#0\n  virtual_matrix#47 grid 0 id=\"a\" cursor_highlight_delta=-40\n  virtual_matrix#47 grid 1\n  \
         virtual_matrix#47 grid 2",
        "one lens a matrix, in build order, with its setters"
    );
    assert_eq!(actions, 0, "a matrix registers no action: its cells' are the cells'");
}

#[test]
fn the_structure_carries_the_counts_and_only_what_the_grid_answers() {
    let rt = app(Numbers {
        rows: 4,
        ..Numbers::default()
    });
    let (rc, b) = fake::grid(&rt, 0, -1, -1);
    assert_eq!(
        (rc, structure(&b)),
        (0, "4 x 3".to_string()),
        "no array for crymbleui's defaults"
    );
    let rt = app(Numbers {
        rows: 3,
        order: true,
        ..Numbers::default()
    });
    let (rc, b) = fake::grid(&rt, 0, -1, -1);
    assert_eq!(
        (rc, structure(&b).as_str()),
        (0, "3 x 3 order [1 2 0] order [0 1 2] sizes [1.5 1.5 1.5] sizes [3 5 5]")
    );
    assert_eq!(
        structure(&fake::grid(&rt, 1, -1, -1).1),
        "1 x 3",
        "the second matrix's own"
    );
}

#[test]
fn a_cell_is_one_element_written_from_the_state_as_it_is_when_asked() {
    let rt = app(Numbers {
        rows: 5,
        ..Numbers::default()
    });
    assert_eq!(cell(&rt, 0, 4, 2), cell_text("4.2"));
    rt.state_mut().a.rows = 9; // no build between: the cell reads the state of the moment
    assert_eq!(cell(&rt, 0, 8, 0), cell_text("8.0"));
    assert_eq!(
        cell(&rt, 1, 0, 1),
        cell_text("0.1"),
        "the second lens finds the second grid"
    );
    assert_eq!(rt.kept(), 0, "text cells keep nothing");
}

fn cell_text(t: &str) -> String {
    let rt = Runtime::new(One(t.to_string()));
    assert_eq!(fake::build(&rt), 0);
    Decoder::new(dump(), &rt.output()).all(Set::Element)
}

// The element a cell of that text writes, as a build writes it
struct One(String);
impl App for One {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.text(&self.0).padding(4.0);
    }
}

fn fails(rt: &Runtime<Sheets>, lens: u32, row: i32, col: i32) -> String {
    let (rc, _) = fake::grid(rt, lens, row, col);
    assert_eq!(rc, -1, "the answer fails");
    assert!(rt.poisoned(), "and poisons the app");
    assert_eq!(fake::grid(rt, 0, -1, -1).0, -1, "which answers nothing more");
    assert_eq!(fake::build(rt), -1);
    panic_text(&rt.take_failure().expect("the panic is kept"))
}

#[test]
fn a_cell_past_counts_that_changed_without_a_state_write_is_a_named_panic() {
    let rt = app(Numbers {
        rows: 10,
        ..Numbers::default()
    });
    rt.state().a.shrink.set(4); // a Cell: no state write, no rebuild
    let m = fails(&rt, 0, 7, 0);
    assert!(
        m.contains("cell (7, 0) of a 6 x 3 grid asked: its counts changed without a state write or an announcement"),
        "{m}"
    );
    let m = fails(
        &app(Numbers {
            rows: 2,
            ..Numbers::default()
        }),
        0,
        0,
        3,
    );
    assert!(m.contains("cell (0, 3) of a 2 x 3 grid"), "a column too: {m}");
    let m = fails(
        &app(Numbers {
            rows: 2,
            ..Numbers::default()
        }),
        0,
        0,
        -2,
    );
    assert!(m.contains("cell (0, -2) asked: no cell has a negative index"), "{m}");
}

#[test]
fn a_lens_the_build_has_not_is_a_named_panic() {
    let m = fails(
        &app(Numbers {
            rows: 2,
            ..Numbers::default()
        }),
        3,
        0,
        0,
    );
    assert!(
        m.contains("matrix lens 3 is of neither the live build (lenses 0..3) nor the one before it (0..0)"),
        "{m}"
    );
}

#[test]
fn a_lens_names_its_build_the_one_before_the_live_one_is_still_found_and_none_older() {
    let rt = app(Numbers {
        rows: 2,
        ..Numbers::default()
    });
    rt.state_mut().sheet = None;
    assert_eq!(fake::build(&rt), 0);
    let (rc, b) = fake::answer(&rt, crate::app::SPANS, &tile(4, 0, 0, 0, 1, 1));
    assert_eq!((rc, b), (0, vec![0]), "the live build's lens 4: grid b");
    assert!(cell(&rt, 0, 1, 2).contains("1.2"), "lens 0 of the build before: grid a");
    assert!(cell(&rt, 4, 0, 2).contains("0.2"), "lens 4 of the live build: grid b");
    assert_eq!(fake::build(&rt), 0);
    let m = fails(&rt, 0, 0, 0);
    assert!(
        m.contains("matrix lens 0 is of neither the live build (lenses 5..7) nor the one before it (3..5)"),
        "{m}"
    );
}

#[test]
fn a_count_past_i32_is_a_named_panic() {
    let m = fails(
        &app(Numbers {
            rows: 1 << 31,
            ..Numbers::default()
        }),
        0,
        -1,
        -1,
    );
    assert!(
        m.contains("a grid's row_count of 2147483648: the wire's counts are below 2^31"),
        "{m}"
    );
}

#[test]
fn a_panic_in_any_of_the_grids_methods_is_kept_and_poisons() {
    for (boom, row) in [
        ("row_count", -1),
        ("col_count", -1),
        ("scroll_order", -1),
        ("sizes", -1),
        ("cell_paint", 0),
        ("row_count", 0),
        ("col_count", 0),
    ] {
        let m = fails(
            &app(Numbers {
                rows: 2,
                order: true,
                boom,
                ..Numbers::default()
            }),
            0,
            row,
            0,
        );
        assert_eq!(m, format!("{boom} fails on purpose"));
    }
}

// A cell as the host shows it, asked as crymbleui asks it when it makes the cell: the id its answer carried
struct ShownCell(u32);

fn show<A: App>(rt: &Runtime<A>, lens: u32, row: i32, col: i32) -> ShownCell {
    let (rc, b) = fake::grid(rt, lens, row, col);
    assert_eq!(rc, 0, "the cell is shown");
    ShownCell(u32::from_le_bytes(b[..4].try_into().unwrap()))
}

// Its action at `k` fired, as the host fires it: the CELL slot, the cell's id, `k`, then the block's payload
fn press<A: App>(rt: &Runtime<A>, c: &ShownCell, k: u32, rest: &[u8]) -> i32 {
    let mut p = Vec::new();
    for v in [c.0, k] {
        p.extend_from_slice(&v.to_le_bytes());
    }
    p.extend_from_slice(rest);
    fake::event(rt, CELL, &p)
}

// The host's word that cells left: a count and their ids
fn left<A: App>(rt: &Runtime<A>, ids: &[u32]) -> i32 {
    let mut p = u32::try_from(ids.len()).unwrap().to_le_bytes().to_vec();
    for id in ids {
        p.extend_from_slice(&id.to_le_bytes());
    }
    fake::event(rt, CELLS_LEFT, &p)
}

#[test]
fn a_cells_actions_are_kept_under_the_id_its_answer_carries_in_the_order_written() {
    let rt = app(Numbers {
        rows: 1,
        ..Numbers::default()
    });
    let (one, zero) = (show(&rt, 2, 1, 0), show(&rt, 2, 0, 0));
    assert!(
        one.0 != 0 && zero.0 != 0 && one.0 != zero.0,
        "an id each: {} {}",
        one.0,
        zero.0
    );
    assert_eq!(show(&rt, 2, 0, 1).0, 0, "the text cell keeps nothing");
    assert_eq!(rt.kept(), 2);
    assert_eq!(
        press(&rt, &one, 0, &[]),
        1,
        "the button of row 1: a state write, a rebuild"
    );
    assert_eq!(press(&rt, &zero, 1, &key("hi")), 1, "the input of row 0, its value");
    assert_eq!(rt.state().clicks, vec![1]);
    assert_eq!(rt.state().typed, vec![(0, "hi".to_string())]);
    assert_eq!(rt.actions(), 0, "the build's own table is untouched");
}

#[test]
fn an_id_no_shown_cell_holds_is_a_named_panic() {
    let fresh = || {
        app(Numbers {
            rows: 1,
            ..Numbers::default()
        })
    };
    let says = |rt: &Runtime<Sheets>, rc: i32| {
        assert_eq!(rc, -1);
        assert!(rt.poisoned());
        panic_text(&rt.take_failure().unwrap())
    };
    let rt = fresh();
    let m = says(&rt, press(&rt, &ShownCell(7), 0, &[]));
    assert!(
        m.contains("action 0 of cell id 7 fired, which no shown cell holds (a host's error)"),
        "{m}"
    );
    let rt = fresh();
    let m = says(&rt, press(&rt, &ShownCell(0), 0, &[]));
    assert!(
        m.contains("action 0 of cell id 0 fired, which no shown cell holds"),
        "id 0 names no cell: {m}"
    );
    let rt = fresh();
    let c = show(&rt, 2, 0, 0);
    let m = says(&rt, press(&rt, &c, 5, &[]));
    assert!(
        m.contains("action 5 of cell id 1 fired, but its cell has only 2 (a host's error)"),
        "the cell is held, the action is not: {m}"
    );
    let rt = fresh();
    let c = show(&rt, 2, 0, 0);
    assert_eq!(left(&rt, &[c.0]), 0, "the cell left");
    let m = says(&rt, press(&rt, &c, 0, &[]));
    assert!(m.contains("no shown cell holds"), "a cell that left fires nothing: {m}");
    let rt = fresh();
    let c = show(&rt, 2, 0, 0);
    assert_eq!(fake::build(&rt), 0);
    let m = says(&rt, press(&rt, &c, 0, &[]));
    assert!(m.contains("no shown cell holds"), "an older build's cell: {m}");
    let rt = fresh();
    let m = says(&rt, left(&rt, &[3]));
    assert!(
        m.contains("a cell left under cell id 3, which no shown cell holds"),
        "{m}"
    );
    let rt = fresh();
    let c = show(&rt, 2, 0, 0);
    let m = says(&rt, left(&rt, &[c.0, c.0]));
    assert!(
        m.contains("a cell left under cell id 1, which no shown cell holds"),
        "an id left twice: {m}"
    );
}

// A grid whose every cell is a button holding a witness: the witnesses alive are the actions kept
struct Witnessed(std::rc::Rc<()>);

impl Grid<Witnessing> for Witnessed {
    fn row_count(&self) -> usize {
        100
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, _: usize, ui: &mut Ui<Witnessing>) {
        let w = self.0.clone();
        ui.button("b").action(move |s| {
            let _ = &w;
            s.pressed.push(row);
        });
    }
}

struct Witnessing {
    grid: Witnessed,
    pressed: Vec<usize>,
}

impl App for Witnessing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.virtual_matrix(|s| &s.grid);
    }
}

#[test]
fn the_actions_kept_go_when_their_cells_leave_at_the_next_build_and_with_the_app() {
    let w = std::rc::Rc::new(());
    let alive = || std::rc::Rc::strong_count(&w) - 1;
    let rt = Runtime::new(Witnessing {
        grid: Witnessed(w.clone()),
        pressed: Vec::new(),
    });
    assert_eq!(fake::build(&rt), 0);
    let base = alive(); // the state's own witness
    let cells: Vec<ShownCell> = (0..10).map(|r| show(&rt, 0, r, 0)).collect();
    assert_eq!((rt.kept(), alive() - base), (10, 10), "a cell shown keeps its actions");
    assert_eq!(left(&rt, &[cells[2].0, cells[5].0]), 0, "cells left: no rebuild");
    assert_eq!((rt.kept(), alive() - base), (8, 8), "their actions dropped");
    // a freed id serves the next cell shown, which runs its own action
    let again = show(&rt, 0, 50, 0);
    assert!(
        again.0 == cells[2].0 || again.0 == cells[5].0,
        "a freed id again: {}",
        again.0
    );
    assert_eq!(press(&rt, &again, 0, &[]), 1);
    assert_eq!(press(&rt, &cells[3], 0, &[]), 1);
    assert_eq!(rt.state().pressed, [50, 3]);
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(
        (rt.kept(), alive() - base),
        (0, 0),
        "a build drops every cell's actions"
    );
    for r in 0..4 {
        show(&rt, 0, r, 1);
    }
    assert_eq!(rt.kept(), 4);
    drop(rt);
    assert_eq!(alive(), 0, "the app's end drops the rest");
}

// A cell whose element follows an edit kept without a state write (the `RefCell` pattern): a lone input while its
// edit is empty, a "clear" button then the input once it has one - so its action 0 is another action after the edit
struct Edits {
    edit: std::cell::RefCell<String>,
}

impl Grid<Edited> for Edits {
    fn row_count(&self) -> usize {
        1
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _r: usize, _c: usize, ui: &mut Ui<Edited>) {
        let e = self.edit.borrow().clone();
        let input = |ui: &mut Ui<Edited>| {
            ui.text_input()
                .value(e.clone())
                .action(|s, v| *s.grid.edit.borrow_mut() = v);
        };
        if e.is_empty() {
            input(ui);
        } else {
            ui.hstack().children(|ui| {
                ui.button("clear").action(|s| s.cleared += 1);
                input(ui);
            });
        }
    }
}

struct Edited {
    grid: Edits,
    cleared: u32,
}

impl App for Edited {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.virtual_matrix(|s| &s.grid);
    }
}

// The payload of a key typed into an input: its text
fn key(t: &str) -> Vec<u8> {
    let mut b = Vec::new();
    crate::Wire::put(&t.to_string(), &mut b);
    b
}

#[test]
fn a_cell_reshaped_by_an_interior_edit_runs_the_input_it_showed() {
    let rt = Runtime::new(Edited {
        grid: Edits {
            edit: std::cell::RefCell::new(String::new()),
        },
        cleared: 0,
    });
    assert_eq!(fake::build(&rt), 0);
    // the shown cell: one input; the first key is an interior write, no rebuild
    let c = show(&rt, 0, 0, 0);
    assert_eq!(press(&rt, &c, 0, &key("Z")), 0);
    // the next key on the same shown input, although the cell at its place writes a button and an input now
    let rc = press(&rt, &c, 0, &key("Ze"));
    assert_eq!(rc, 0, "{:?}", rt.take_failure().map(|p| panic_text(&p)));
    assert_eq!(*rt.state().grid.edit.borrow(), "Ze", "the shown input's action ran");
    assert_eq!(rt.state().cleared, 0, "the button it never showed did not");
}

// Cells that change without a state write while the action count stays: (a) another kind (a lone input while the
// edit is empty, a lone "revert" button once it has one), (b) another closure of one kind (a button whose action
// follows a flag), (c) rows inserted through a `RefCell` (a cell's button captures its row's id)
struct Same {
    mode: u8,
    edit: std::cell::RefCell<String>,
    flag: Cell<bool>,
    ids: std::cell::RefCell<Vec<u32>>,
}

impl Grid<SameApp> for Same {
    fn row_count(&self) -> usize {
        self.ids.borrow().len()
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, r: usize, _c: usize, ui: &mut Ui<SameApp>) {
        let empty = self.edit.borrow().is_empty();
        match (self.mode, empty, self.flag.get()) {
            (0, true, _) => {
                ui.text_input().action(|s, v| *s.grid.edit.borrow_mut() = v);
            }
            (0, false, _) | (1, _, true) => {
                ui.button("revert").action(|s| s.ran.push("revert".into()));
            }
            (1, _, false) => {
                ui.button("save").action(|s| s.ran.push("save".into()));
            }
            _ => {
                let id = self.ids.borrow()[r];
                ui.button(format!("del {id}"))
                    .action(move |s| s.ran.push(format!("del {id}")));
            }
        }
    }
}

struct SameApp {
    grid: Same,
    ran: Vec<String>,
}

impl App for SameApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.virtual_matrix(|s| &s.grid);
    }
}

fn same(mode: u8) -> Runtime<SameApp> {
    let rt = Runtime::new(SameApp {
        grid: Same {
            mode,
            edit: std::cell::RefCell::new(String::new()),
            flag: Cell::new(false),
            ids: std::cell::RefCell::new((0..5).collect()),
        },
        ran: Vec::new(),
    });
    assert_eq!(fake::build(&rt), 0);
    rt
}

#[test]
fn a_cells_action_is_the_one_it_showed_when_its_place_writes_another_kind_since() {
    // (a) the shown input; after its first key the cell at its place is a "revert" button
    let rt = same(0);
    let c = show(&rt, 0, 0, 0);
    assert_eq!(press(&rt, &c, 0, &key("Z")), 0);
    let rc = press(&rt, &c, 0, &key("Ze"));
    assert_eq!(rc, 0, "{:?}", rt.take_failure().map(|p| panic_text(&p)));
    assert_eq!(
        *rt.state().grid.edit.borrow(),
        "Ze",
        "another kind: the shown input typed"
    );
    assert!(rt.state().ran.is_empty(), "the button never shown never ran");
}

#[test]
fn a_cells_action_is_the_one_it_showed_when_its_place_writes_another_closure_since() {
    // (b) "save" shown; another cell's interior write flips the flag
    let rt = same(1);
    let c = show(&rt, 0, 0, 0);
    rt.state().grid.flag.set(true);
    assert_eq!(press(&rt, &c, 0, &[]), 1);
    assert_eq!(rt.state().ran, ["save"], "another closure: the shown one");
}

#[test]
fn a_cells_action_is_the_one_it_showed_when_rows_moved_under_it_since() {
    // (c) "del 2" shown at (2, 0); a row inserted at 0 through the RefCell
    let rt = same(2);
    let c = show(&rt, 0, 2, 0);
    rt.state().grid.ids.borrow_mut().insert(0, 99);
    assert_eq!(press(&rt, &c, 0, &[]), 1);
    assert_eq!(rt.state().ran, ["del 2"], "another row at its place: the shown row's");
    let now = show(&rt, 0, 2, 0); // the cell crymbleui makes there from now on is the new row's
    assert_eq!(press(&rt, &now, 0, &[]), 1);
    assert_eq!(rt.state().ran, ["del 2", "del 1"]);
}

// A lens that fails: the app's own closure, called whenever crymbleui asks the matrix
struct Lensing;

impl App for Lensing {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.virtual_matrix(|_: &Lensing| -> &dyn Grid<Lensing> { panic!("the lens fails on purpose") });
    }
}

#[test]
fn a_panic_in_the_lens_is_kept_and_poisons() {
    for row in [-1, 0] {
        let rt = Runtime::new(Lensing);
        assert_eq!(fake::build(&rt), 0);
        assert_eq!(fake::grid(&rt, 0, row, 0).0, -1);
        assert!(rt.poisoned());
        assert_eq!(panic_text(&rt.take_failure().unwrap()), "the lens fails on purpose");
    }
}

// SPANS (merged cells): the host asks a tile at a time through the answer callback's reserved slot, the span def's
// index among the dump's span lines, the tile's first row and column and its rows and columns (host/docs/
// dump_format.md, "Merged cells")

// A grid of 40 x 3 whose spans are its own: row 3 merges its first two columns, the rest answers as `answers` says -
// itself, written out ("self"), or handed on to a grid without spans of its own ("inner"); or it panics ("boom")
struct Spanned {
    answers: &'static str,
    inner: Numbers,
}

impl Grid<Spanning> for Spanned {
    fn row_count(&self) -> usize {
        40
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Spanning>) {
        ui.text(format!("{row}.{col}"));
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        assert!(self.answers != "boom", "cell_get_bounding_box fails on purpose");
        match (row, col) {
            (3, 0..=1) => ((3, 0), (3, 1)),
            _ if self.answers == "inner" => <Numbers as Grid<Spanning>>::cell_get_bounding_box(&self.inner, row, col),
            _ => ((row, col), (row, col)),
        }
    }
}

struct Spanning {
    grid: Spanned,
}

impl App for Spanning {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            ui.virtual_matrix(|s: &Spanning| &s.grid);
        });
    }
}

// The span question's arguments as the host writes them
fn tile(lens: u32, k: u32, row: i32, col: i32, rows: i32, cols: i32) -> Vec<u8> {
    [lens, k]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .chain([row, col, rows, cols].iter().flat_map(|v| v.to_le_bytes()))
        .collect()
}

// A span answer read as the host reads it: "none", or each cell's box ("r0,c0-r1,c1"; "-" for its default's)
fn spans(b: &[u8]) -> String {
    let (tag, mut rest) = b.split_first().expect("a tag");
    if *tag == 0 {
        assert!(rest.is_empty());
        return "none".into();
    }
    assert_eq!(*tag, 1);
    let mut cells = Vec::new();
    while !rest.is_empty() {
        let v: Vec<i32> = (0..4).map(|_| i32s(&mut rest)).collect();
        cells.push(if v == [-1, 0, 0, 0] {
            "-".to_string()
        } else {
            format!("{},{}-{},{}", v[0], v[1], v[2], v[3])
        });
    }
    cells.join(" ")
}

fn spanning(answers: &'static str) -> Runtime<Spanning> {
    let rt = Runtime::new(Spanning {
        grid: Spanned {
            answers,
            inner: Numbers::default(),
        },
    });
    assert_eq!(fake::build(&rt), 0);
    rt
}

#[test]
fn a_grid_without_spans_of_its_own_answers_none_for_a_tile() {
    let rt = app(Numbers {
        rows: 40,
        ..Numbers::default()
    });
    let (rc, b) = fake::answer(&rt, SPANS, &tile(0, 0, 0, 0, 16, 3));
    assert_eq!((rc, spans(&b)), (0, "none".to_string()));
}

#[test]
fn a_tile_carries_each_cells_span_row_by_row_and_a_default_answered_cell_as_its_own() {
    let rt = spanning("self");
    let (rc, b) = fake::answer(&rt, SPANS, &tile(0, 0, 2, 0, 2, 3));
    assert_eq!(rc, 0);
    assert_eq!(spans(&b), "2,0-2,0 2,1-2,1 2,2-2,2 3,0-3,1 3,0-3,1 3,2-3,2");
    // handed on to a grid without spans: those cells are its default's (crymbleui answers them), row 3 the grid's
    let rt = spanning("inner");
    let (rc, b) = fake::answer(&rt, SPANS, &tile(0, 0, 2, 0, 2, 3));
    assert_eq!(rc, 0);
    assert_eq!(spans(&b), "- - - 3,0-3,1 3,0-3,1 -");
    // a tile of handed-on cells only: each the default's, for this tile (the grid writes the def: not "none")
    assert_eq!(
        spans(&fake::answer(&rt, SPANS, &tile(0, 0, 16, 0, 16, 3)).1),
        vec!["-"; 48].join(" ")
    );
}

#[test]
fn a_span_tile_past_the_counts_a_def_the_dump_has_not_a_lens_the_build_has_not_and_a_panic_poison() {
    for (args, says) in [
        (
            tile(0, 0, 32, 0, 16, 3),
            "crymbleui: the spans of cells (32, 0) to (47, 2) of a 40 x 3 grid asked: its counts changed without a state \
             write or an announcement",
        ),
        (
            tile(0, 0, 0, 0, 1, 4),
            "crymbleui: the spans of cells (0, 0) to (0, 3) of a 40 x 3 grid asked",
        ),
        (
            tile(0, 0, -1, 0, 1, 1),
            "crymbleui: the spans of cells from (-1, 0) asked: no cell has a negative index",
        ),
        (tile(0, 2, 0, 0, 1, 1), "crymbleui: span def 2 asked: the dump has 2"),
        (
            tile(3, 0, 0, 0, 1, 1),
            "crymbleui: matrix lens 3 is of neither the live build (lenses 0..1) nor the one before it (0..0)",
        ),
        (
            tile(0, 0, 0, 0, 1, 1)[..20].to_vec(),
            "crymbleui: the span question is 24 bytes, not 20",
        ),
    ] {
        let rt = spanning("self");
        assert_eq!(fake::answer(&rt, SPANS, &args).0, -1, "{says}");
        assert!(rt.poisoned());
        let m = panic_text(&rt.take_failure().unwrap());
        assert!(m.starts_with(says), "{m}");
    }
    let rt = spanning("boom");
    assert_eq!(fake::answer(&rt, SPANS, &tile(0, 0, 0, 0, 1, 1)).0, -1);
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "cell_get_bounding_box fails on purpose"
    );
}

// THE ADAPTER (host/docs/dump_format.md, "The adapter"): the host asks an `answer` or `write` def at the answer
// callback's third reserved slot, its arguments the lens, the def's place among those lines, then the def's own

// A grid answering some of the adapter's defs for row 3 and its default for the rest, or panicking ("boom"); its
// `cell_get_name` handed on to a grid that answers none (the delegating residual, B6) when `inner`
struct Answering {
    boom: bool,
    inner: Option<Numbers>,
}

impl Grid<Answers> for Answering {
    fn row_count(&self) -> usize {
        40
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Answers>) {
        ui.text(format!("{row}.{col}"));
    }
    fn cell_get_name(&self, row: usize, col: usize) -> String {
        assert!(!self.boom, "cell_get_name fails on purpose");
        if let Some(inner) = &self.inner {
            return <Numbers as Grid<Answers>>::cell_get_name(inner, row, col);
        }
        if row != 3 {
            return <Numbers as Grid<Answers>>::cell_get_name(&Numbers::default(), row, col);
        }
        format!("R{row}C{col}")
    }
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        (row + value.len(), col)
    }
    fn cell_has_content(&self, _row: usize, col: usize) -> bool {
        col == 1
    }
    fn cell_natural_size(&self, row: usize, col: usize) -> (f64, f64, usize) {
        (row as f64 + 0.5, col as f64, 2)
    }
    fn cell_get_header_info(&self, row: usize, _col: usize) -> Option<(bool, usize)> {
        (row == 0).then_some((true, 1))
    }
    fn cell_move(&self, _: usize, _: usize, to_row: usize, to_col: usize) -> (usize, usize) {
        (to_row, to_col + 1)
    }
}

struct Answers {
    grid: Answering,
}

impl App for Answers {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            ui.virtual_matrix(|s: &Answers| &s.grid);
        });
    }
}

fn answers(boom: bool, inner: Option<Numbers>) -> Runtime<Answers> {
    let rt = Runtime::new(Answers {
        grid: Answering { boom, inner },
    });
    assert_eq!(fake::build(&rt), 0);
    rt
}

// An argument of an adapter question, written into it
type Arg = dyn Fn(&mut Vec<u8>);

// The adapter question as the host writes it: lens, the def's number among the answer and write lines, its arguments
fn ask(lens: u32, def: &str, args: &[&Arg]) -> Vec<u8> {
    let defs = dump();
    let k = defs
        .grid
        .iter()
        .filter(|g| g.form == "answer" || g.form == "write")
        .position(|g| g.name == def)
        .unwrap_or(99) as u32;
    let mut b: Vec<u8> = [lens, k].iter().flat_map(|v| v.to_le_bytes()).collect();
    for a in args {
        a(&mut b);
    }
    b
}

fn i(v: i32) -> impl Fn(&mut Vec<u8>) {
    move |b| b.extend(v.to_le_bytes())
}

fn s(v: &'static str) -> impl Fn(&mut Vec<u8>) {
    move |b| {
        b.extend((v.len() as u32).to_le_bytes());
        b.extend(v.as_bytes())
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn each_adapter_def_answers_its_value_as_it_crosses_and_its_default_answers_none() {
    let rt = answers(false, None);
    let q = |def, args: &[&Arg]| {
        let (rc, b) = fake::answer(&rt, ADAPTER, &ask(0, def, args));
        assert_eq!(rc, 0, "{def}");
        hex(&b)
    };
    // "R3C1": tag, u32 length, bytes
    assert_eq!(q("cell_get_name", &[&i(3), &i(1)]), "010400000052334331");
    assert_eq!(
        q("cell_get_name", &[&i(4), &i(1)]),
        "02",
        "handed on to another grid's default: crymbleui's for this question"
    );
    assert_eq!(q("cell_has_content?", &[&i(4), &i(1)]), "0101");
    assert_eq!(q("cell_has_content?", &[&i(4), &i(2)]), "0100");
    // (4.5, 1.0, 2): two f64, an i32
    assert_eq!(
        q("cell_natural_size", &[&i(4), &i(1)]),
        format!("01{}{}02000000", hex(&4.5f64.to_le_bytes()), hex(&1.0f64.to_le_bytes()))
    );
    assert_eq!(q("cell_get_header_info", &[&i(0), &i(1)]), "01010101000000");
    assert_eq!(
        q("cell_get_header_info", &[&i(2), &i(1)]),
        "0100",
        "None: a nil, answered"
    );
    assert_eq!(q("cell_assign", &[&i(4), &i(1), &s("abc")]), "010700000001000000");
    assert_eq!(q("cell_move", &[&i(1), &i(1), &i(2), &i(2)]), "010200000003000000");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "one question per adapter def (some 35 minutes under Miri while each question parsed the dump; not \
              measured since it is parsed once); `a_def_handed_on..` and `each_adapter_def..` cross the same path"
)]
fn a_grid_answering_no_adapter_def_answers_none_for_each() {
    let rt = app(Numbers {
        rows: 40,
        ..Numbers::default()
    });
    let dump = dump();
    for g in dump.grid.iter().filter(|g| g.form == "answer" || g.form == "write") {
        let args: Vec<Box<Arg>> = g
            .args
            .iter()
            .map(|(_, k)| -> Box<Arg> {
                if matches!(k, crate::generator::GridKind::Str) {
                    Box::new(s("x"))
                } else {
                    Box::new(i(1))
                }
            })
            .collect();
        let refs: Vec<&Arg> = args.iter().map(|b| b.as_ref()).collect();
        let (rc, b) = fake::answer(&rt, ADAPTER, &ask(0, &g.name, &refs));
        assert_eq!((rc, hex(&b)), (0, "00".to_string()), "{}", g.name);
    }
}

#[test]
fn a_def_handed_on_to_another_grids_default_answers_that_question_only() {
    // the grid that hands on answers crymbleui's default through the other grid's default: for that question (u8 2),
    // not for the matrix (u8 0, its own type's default)
    let rt = answers(false, Some(Numbers::default()));
    let (rc, b) = fake::answer(&rt, ADAPTER, &ask(0, "cell_get_name", &[&i(3), &i(1)]));
    assert_eq!((rc, hex(&b)), (0, "02".to_string()));
    // a grid of the same type over another state is another grid
    struct Twice<S>(std::marker::PhantomData<S>);
    impl<S: 'static> Grid<S> for Twice<S> {
        fn row_count(&self) -> usize {
            40
        }
        fn col_count(&self) -> usize {
            3
        }
        fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<S>) {}
    }
    let mut out = Vec::new();
    let g: &dyn Grid<Answers> = &Twice::<Answers>(std::marker::PhantomData);
    crate::grid::answered_by(g, crate::GRID_DEF_CELL_GET_NAME, || g.cell_get_name(1, 1), &mut out);
    let other = Twice::<Spanning>(std::marker::PhantomData);
    crate::grid::answered_by(
        g,
        crate::GRID_DEF_CELL_GET_NAME,
        || Grid::<Spanning>::cell_get_name(&other, 1, 1),
        &mut out,
    );
    assert_eq!(out, [0, 2], "its own type's default, then another's");
}

#[test]
fn an_adapter_question_a_def_the_dump_has_not_a_lens_the_build_has_not_a_negative_index_and_a_panic_poison() {
    for (args, says) in [
        (
            ask(0, "no_such_def", &[]),
            "crymbleui: adapter def 99 asked: the dump has 10",
        ),
        (
            ask(3, "cell_get_name", &[&i(3), &i(1)]),
            "crymbleui: matrix lens 3 is of neither the live build (lenses 0..1) nor the one before it (0..0)",
        ),
        (
            ask(0, "cell_get_name", &[&i(-1), &i(1)]),
            "crymbleui: a matrix asked about index -1 (a host's error)",
        ),
        (
            ask(0, "cell_get_name", &[&i(3), &i(1), &i(7)]),
            "crymbleui: the question of adapter def 6 holds more than its arguments (a host's error)",
        ),
    ] {
        let rt = answers(false, None);
        assert_eq!(fake::answer(&rt, ADAPTER, &args).0, -1, "{says}");
        assert!(rt.poisoned());
        let m = panic_text(&rt.take_failure().unwrap());
        assert!(m.starts_with(says), "{m}");
    }
    let rt = answers(true, None);
    assert_eq!(
        fake::answer(&rt, ADAPTER, &ask(0, "cell_get_name", &[&i(3), &i(1)])).0,
        -1
    );
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "cell_get_name fails on purpose"
    );
    assert!(rt.poisoned());
}

#[test]
fn the_adapters_constants_are_crymbleuis_and_a_grid_is_a_trait_object() {
    use crate::matrix_adapter::{DEFAULT_COLUMN_WIDTH, DEFAULT_ROW_HEIGHT};
    let dump = dump();
    let value = |name: &str| {
        dump.consts
            .iter()
            .find(|c| c.0 == "MatrixAdapter" && c.1 == name)
            .map(|c| c.3.parse::<f64>().unwrap())
    };
    assert_eq!(value("DEFAULT_ROW_HEIGHT"), Some(DEFAULT_ROW_HEIGHT));
    assert_eq!(value("DEFAULT_COLUMN_WIDTH"), Some(DEFAULT_COLUMN_WIDTH));
    let g: &dyn Grid<Answers> = &Numbers::default();
    assert_eq!(g.col_count(), 3);
}

// AN UNWRITTEN DEF CALLED FROM THE APP'S CODE answers crymbleui's default for it (adapter.cr; the cross-check compares
// each with crymbleui's own for a sample of cells): a grid of 10 x 6 that writes nothing it need not, and one whose
// cells (2, 0) and (2, 1) are merged (the drag's box is the cell's box, as crymbleui's default)
struct Bare;

impl Grid<Answers> for Bare {
    fn row_count(&self) -> usize {
        10
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<Answers>) {}
}

struct Merged;

impl Grid<Answers> for Merged {
    fn row_count(&self) -> usize {
        10
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<Answers>) {}
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if row == 2 && col < 2 {
            ((2, 0), (2, 1))
        } else {
            ((row, col), (row, col))
        }
    }
}

#[test]
fn an_unwritten_def_called_from_the_apps_code_answers_crymbleuis_default() {
    let g: &dyn Grid<Answers> = &Bare;
    assert!(g.cell_has_content(3, 4));
    assert_eq!(g.cell_get_name(3, 4), "3,4");
    assert_eq!(g.cell_get_bounding_box(3, 4), ((3, 4), (3, 4)));
    assert_eq!(g.cell_get_drag_bounding_box(3, 4), ((3, 4), (3, 4)));
    assert_eq!(g.cell_get_header_info(3, 4), None);
    assert_eq!(g.scrollorder(), ((0..10).collect(), (0..6).collect()));
    use crate::matrix_adapter::{DEFAULT_COLUMN_WIDTH, DEFAULT_ROW_HEIGHT};
    assert_eq!(g.sizes(), (vec![DEFAULT_ROW_HEIGHT; 10], vec![DEFAULT_COLUMN_WIDTH; 6]));
    assert_eq!(g.cell_assign(3, 4, "v"), (3, 4));
    assert_eq!(g.cell_move(1, 2, 3, 4), (3, 4));
    assert_eq!(g.cell_highlight_alpha(3, 4), 0);
    assert!(!g.has_active_highlights());
    assert_eq!(g.cell_read(3, 4), "");
    g.start_frame();
    let m: &dyn Grid<Answers> = &Merged;
    assert_eq!(
        m.cell_get_drag_bounding_box(2, 1),
        ((2, 0), (2, 1)),
        "the drag's box is the cell's"
    );
}

#[test]
fn a_default_the_apps_code_ran_before_a_question_is_no_answer_of_it() {
    let rt = answers(false, None);
    // the app's code asked another grid's unwritten def: its default ran, outside any question
    assert!(<Numbers as Grid<Answers>>::cell_has_content(&Numbers::default(), 4, 1));
    let (rc, b) = fake::answer(&rt, ADAPTER, &ask(0, "cell_has_content?", &[&i(4), &i(1)]));
    assert_eq!((rc, hex(&b)), (0, "0101".to_string()), "the grid's own answer");
}

#[test]
fn two_grid_types_of_one_name_are_two_types() {
    // block-local types of one function: `type_name` names both alike
    fn name_of<T: ?Sized>(_: &T) -> &'static str {
        std::any::type_name::<T>()
    }
    let (inner, inner_name): (Box<dyn Grid<Answers>>, _) = {
        struct Same;
        impl Grid<Answers> for Same {
            fn row_count(&self) -> usize {
                10
            }
            fn col_count(&self) -> usize {
                6
            }
            fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<Answers>) {}
        }
        (Box::new(Same), name_of(&Same))
    };
    let (outer, names) = {
        struct Same(Box<dyn Grid<Answers>>);
        impl Grid<Answers> for Same {
            fn row_count(&self) -> usize {
                10
            }
            fn col_count(&self) -> usize {
                6
            }
            fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<Answers>) {}
            fn cell_get_name(&self, row: usize, col: usize) -> String {
                self.0.cell_get_name(row, col)
            }
        }
        let outer = Same(inner);
        let names = (name_of(&outer), inner_name);
        (outer, names)
    };
    assert_eq!(names.0, names.1, "one name");
    let mut out = Vec::new();
    let g: &dyn Grid<Answers> = &outer;
    crate::grid::answered_by(g, crate::GRID_DEF_CELL_GET_NAME, || g.cell_get_name(1, 1), &mut out);
    assert_eq!(out, [2], "handed on to another type's default, not its own type's");
}

// THE DEFAULT'S VALUE IS MADE ONLY WHEN READ: asked as itself, a default body answers by its mark and its value is not
// made (crymbleui answers with its own); read by a written def of the grid, it is made
thread_local! {
    static MADE: Cell<u32> = const { Cell::new(0) };
}

struct Costly;

impl<S: 'static> Grid<S> for Costly {
    fn row_count(&self) -> usize {
        3
    }
    fn col_count(&self) -> usize {
        2
    }
    fn cell_paint(&self, _row: usize, _col: usize, ui: &mut Ui<S>) {
        ui.text("c");
    }
    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        crate::grid::default::<Self, _>(crate::GRID_DEF_GET_SCROLLORDER, || {
            MADE.set(MADE.get() + 1);
            ((0..3).collect(), (0..2).collect())
        })
    }
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        let (rows, cols) = Grid::<S>::scrollorder(self);
        (vec![20.0; rows.len()], vec![60.0; cols.len()])
    }
}

#[test]
fn a_default_asked_as_itself_is_not_made_and_is_made_when_a_written_def_reads_it() {
    MADE.set(0);
    let g: &dyn Grid<()> = &Costly;
    let mut out = Vec::new();
    crate::grid::answered(g, crate::GRID_DEF_GET_SCROLLORDER, || g.scrollorder(), &mut out);
    assert_eq!(
        (out.as_slice(), MADE.get()),
        (&[0u8][..], 0),
        "crymbleui's own answer: the value not made"
    );
    out.clear();
    crate::grid::answered(g, crate::GRID_DEF_GET_SIZES, || g.sizes(), &mut out);
    assert_eq!((out[0], MADE.get()), (1, 1), "read by the written sizes: made once");
}
