// A matrix where the other parts of the crate meet it, through the real library, headless (public API only): a
// worker's mailbox ticking beside merged cells (a tick that ran no post keeps the span memo, one that ran a post drops
// it), the hover over a matrix (a cell's widget, a merged cell; user data refused in a cell), a post that writes the
// grid's data and announces it through a handle, a panic in a write (`cell_assign`), in a cell's element and in a
// composite holding a matrix (each one message), a theme switch while a highlight fades, and a widget drag (an unplaced
// widget) over a matrix, held while the adapter's per-frame answers cross. And a matrix that leaves with an open edit
// beside a build that fails, the idle tick, and the app's end with a hook and a pending post.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::widget::VirtualMatrix;
use crymbleui::{
    App, Commands, Composite, DragData, Grid, Handle, Placed, Slot, State, TextInputMode, Theme, ThemeName, Ui,
};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(10);

// what the hover hook saw: the hovered widget's id and its user data `k`, or no widget
type Seen = Option<(Option<String>, Option<String>)>;

type Post = Box<dyn FnOnce(&mut State<'_, Mixed>) + Send>;

// What a test makes the grid do
#[derive(Clone, Copy, PartialEq, Default)]
enum Mode {
    #[default]
    Plain,
    // one merged block over the matrix's middle, (1, 0)-(4, 1) of a 6 x 2 sheet of large cells
    Merge,
    // a cell gives its button user data
    UserData,
    // a cell panics inside its own element
    CellPanics,
    // `cell_assign` panics
    AssignPanics,
}

// The sheet: `rows` x `cols` text cells (input cells where an edit is wanted), merged 2 x 2 blocks down its first two
// columns, a highlight on every cell while `glow` (milliseconds of crymbleui's clock when it began) is under 3 s old
struct Sheet {
    mode: Mode,
    rows: Cell<usize>,
    cols: usize,
    big: bool,
    inputs: bool,
    glow: Cell<Option<u64>>,
    alphas: Cell<u64>,
    // the commits (`cell_assign`), and what the app's end tests note beside them (shared: it outlives the app)
    assigned: Rc<RefCell<Vec<String>>>,
}

impl Sheet {
    fn left(&self) -> u64 {
        self.glow
            .get()
            .map_or(0, |t| 3000u64.saturating_sub(now_ms().saturating_sub(t)))
    }
}

fn now_ms() -> u64 {
    crymbleui::local_time("%s%L").parse().unwrap_or(0)
}

impl Grid<Mixed> for Sheet {
    fn row_count(&self) -> usize {
        self.rows.get()
    }
    fn col_count(&self) -> usize {
        self.cols
    }
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        let (h, w) = if self.big { (12.0, 40.0) } else { (1.0, 5.0) };
        (vec![h; self.rows.get()], vec![w; self.cols])
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if self.mode == Mode::Merge {
            return if (1..=4).contains(&row) && col <= 1 {
                ((1, 0), (4, 1))
            } else {
                ((row, col), (row, col))
            };
        }
        if col < 2 && row + 1 < self.rows.get() {
            let top = row / 2 * 2;
            return ((top, 0), (top + 1, 1));
        }
        ((row, col), (row, col))
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Mixed>) {
        let id = format!("c{row}.{col}");
        match self.mode {
            Mode::UserData => {
                ui.button(id.clone()).id(id).user_data(&[("k", "cell")]).action(|_| {});
            }
            Mode::CellPanics if row == 0 => {
                ui.hstack().children(|ui| {
                    ui.text("half");
                    panic!("the cell fails inside its hstack")
                });
            }
            _ if self.inputs => {
                ui.text_input()
                    .id(id)
                    .value(format!("{row}.{col}"))
                    .mode(TextInputMode::QuickEntry)
                    .action(|_, _| {});
            }
            _ => {
                ui.text(format!("{row}.{col}")).id(id);
            }
        }
    }
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        assert!(self.mode != Mode::AssignPanics, "cell_assign fails on purpose");
        self.assigned.borrow_mut().push(format!("{row}.{col}={value}"));
        (row + 1, col)
    }
    fn has_active_highlights(&self) -> bool {
        self.left() > 0
    }
    fn cell_highlight_alpha(&self, _: usize, _: usize) -> u8 {
        self.alphas.set(self.alphas.get() + 1);
        u8::try_from(255 * self.left() / 3000).unwrap_or(255)
    }
}

crymbleui::data! {
    // a composite holding the matrix; `boom` panics after the matrix is written
    struct Holder { boom: bool = false }
}

impl Composite for Holder {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack().children(|ui| {
            ui.text("holder");
            assert!(!self.boom, "the holder fails after its matrix");
        })
    }
}

struct Mixed {
    sheet: Sheet,
    // the matrix sits in the composite (`Holder`) instead of the window's stack
    held: bool,
    // the matrix is placed (else the build leaves it out)
    show: bool,
    // the build writes the window's `on_closed` (noted in `sheet.assigned`)
    closing: bool,
    holder_boom: bool,
    holder_caught: bool,
    // a state write: a rebuild
    n: u32,
    matrix: Cell<Option<Handle<VirtualMatrix>>>,
    // what the hover hook saw each time it ran: the hovered widget's id and its user data `k`
    hovers: RefCell<Vec<Seen>>,
    // what a post noted (interior: no state write, no rebuild)
    notes: RefCell<Vec<String>>,
    dropped: RefCell<Vec<Option<String>>>,
    asks: Option<Sender<Post>>,
    acks: Option<Receiver<()>>,
    workers: RefCell<Vec<JoinHandle<()>>>,
}

fn mixed(mode: Mode) -> Mixed {
    Mixed {
        sheet: Sheet {
            mode,
            rows: Cell::new(200),
            cols: 40,
            big: false,
            inputs: false,
            glow: Cell::new(None),
            alphas: Cell::new(0),
            assigned: Rc::default(),
        },
        held: false,
        show: true,
        closing: false,
        holder_boom: false,
        holder_caught: false,
        n: 0,
        matrix: Cell::new(None),
        hovers: RefCell::default(),
        notes: RefCell::default(),
        dropped: RefCell::default(),
        asks: None,
        acks: None,
        workers: RefCell::default(),
    }
}

impl App for Mixed {
    fn build(&self, ui: &mut Ui<Self>) {
        let theme = Theme::current().name;
        ui.window("Matrix with", 800, 600).children(|ui| {
            ui.vstack().children(|ui| {
                ui.hstack().children(|ui| {
                    ui.text(format!("n {} {theme}", self.n)).id("n");
                    ui.button("Save").id("save").user_data(&[("k", "save")]).action(|_| {});
                    ui.button("hire").id("hire").action(|s| {
                        let (ask_tx, ask_rx) = channel::<Post>();
                        let (ack_tx, ack_rx) = channel();
                        let w = s.spawn(move |mb| {
                            for p in ask_rx {
                                mb.post(p);
                                let _ = ack_tx.send(());
                            }
                        });
                        s.workers.borrow_mut().push(w);
                        s.asks = Some(ask_tx);
                        s.acks = Some(ack_rx);
                    });
                    ui.button("glow")
                        .id("glow")
                        .action(|s| s.sheet.glow.set(Some(now_ms())));
                    ui.button("dark").id("dark").action(|s| {
                        Theme::set(ThemeName::Dark);
                        s.n += 1;
                    });
                    let item = ui.unplaced(|ui| ui.button("Item").id("item").action(|_| {}).handle());
                    ui.draggable(Some(DragData::widget(item))).id("src").children(|ui| {
                        ui.text("drag me");
                    });
                    ui.drop_zone(&["widget"])
                        .id("zone")
                        .on_drop(|s, d, _| {
                            let w = d.widget_as::<crymbleui::widget::Button>();
                            s.dropped.borrow_mut().push(w.and_then(|b| b.id()).flatten());
                        })
                        .children(|ui| {
                            ui.text("Drop here");
                        });
                });
                if self.held {
                    if self.holder_caught {
                        let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Holder { boom: self.holder_boom })));
                        assert_eq!(caught.is_err(), self.holder_boom);
                    } else {
                        ui.compose(Holder { boom: self.holder_boom });
                    }
                }
                if self.show {
                    ui.expanded().children(|ui| {
                        let m = ui.virtual_matrix(|s: &Mixed| &s.sheet).id("m").handle();
                        self.matrix.set(Some(m));
                    });
                }
            });
        });
        if self.closing {
            ui.on_closed(|s| s.sheet.assigned.borrow_mut().push("on_closed".into()));
        }
        ui.on_hover_change(|s| {
            let seen = s.hovered_widget().map(|h| (h.id().flatten(), h.user_data("k")));
            s.hovers.borrow_mut().push(seen);
        });
    }
}

// The app with its serving worker (a live mailbox: its tick runs every 10 ms)
fn hired(app: Mixed) -> Headless<Mixed> {
    let mut ui = Headless::new(app).unwrap();
    ui.click("hire");
    ui
}

// The worker posts `f` (queued: it runs at the next tick)
fn post(ui: &Headless<Mixed>, f: impl FnOnce(&mut State<'_, Mixed>) + Send + 'static) {
    ui.state().asks.as_ref().unwrap().send(Box::new(f)).unwrap();
    ui.state().acks.as_ref().unwrap().recv().unwrap();
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

fn fails(f: impl FnOnce()) -> String {
    panic_text(catch_unwind(AssertUnwindSafe(f)).expect_err("it fails"))
}

// THE IDLE TICK: a worker's mailbox ticks every 10 ms; a tick that found nothing queued ran none of the app's code, so
// the host keeps the matrix's span tiles (the event answers 2), and a later scroll asks only the tiles that came into
// view. A tick that ran a post (one that writes no state: no rebuild places the matrix) dropped them: the same scroll
// asks every tile in view again
#[test]
fn an_idle_mailbox_tick_keeps_the_matrix_span_memo_and_a_tick_that_ran_a_post_drops_it() {
    testing::run(|| {
        let mut ui = hired(mixed(Mode::Plain));
        ui.advance(TICK);
        let s0 = ui.counters().spans;
        let a0 = ui.counters().actions;
        for _ in 0..20 {
            ui.advance(TICK);
        }
        let c = ui.counters();
        assert_eq!(c.actions - a0, 20, "twenty ticks ran");
        assert_eq!(c.spans, s0, "idle ticks ask no tile");
        ui.wheel("m", -1.0);
        let after_idle = ui.counters().spans - c.spans;
        post(&ui, |s| s.notes.borrow_mut().push("ran".into()));
        let b0 = ui.counters().builds;
        ui.advance(TICK);
        assert_eq!(ui.state().notes.borrow().as_slice(), ["ran"]);
        assert_eq!(ui.counters().builds, b0, "the post wrote no state: no build");
        let s1 = ui.counters().spans;
        ui.wheel("m", -1.0);
        let after_post = ui.counters().spans - s1;
        println!(
            "[counters] a row's scroll after 20 idle ticks: {after_idle} tiles; after a tick that ran a post: {after_post}"
        );
        assert!(
            after_idle < after_post,
            "idle ticks kept the tiles ({after_idle}), a post's tick dropped them ({after_post})"
        );
        // and again, idle: kept
        for _ in 0..5 {
            ui.advance(TICK);
        }
        let s2 = ui.counters().spans;
        ui.wheel("m", -1.0);
        let again = ui.counters().spans - s2;
        println!("[counters] and after 5 idle ticks more: {again}");
        assert!(again < after_post, "kept again across idle ticks ({again})");
    });
}

// THE HOVER OVER A MATRIX: the act refuses a target inside one, but the pointer reaches a cell as a user's does - by a
// wheel over the matrix's centre (a wheel reports the pointer): the app's hook fires, and `hovered_widget` answers the
// MATRIX, over a plain cell and over a merged one alike, without user data - crymbleui's `VirtualMatrix#hit_test`
// answers the grid itself, never a cell's widget (`virtual_matrix/event_handlers.cr`); a cell's `.user_data` is refused
// by name
#[test]
fn the_hover_over_a_matrix_cell_or_merged_cell_is_the_matrixs_and_user_data_in_a_cell_is_refused() {
    testing::run(|| {
        for mode in [Mode::Plain, Mode::Merge] {
            let mut app = mixed(mode);
            app.sheet.rows.set(6);
            app.sheet.cols = 2;
            app.sheet.big = true;
            let mut ui = Headless::new(app).unwrap();
            let m = fails(|| ui.hover("c0.0"));
            assert!(m.contains("VirtualMatrix"), "{m}");
            ui.hover("save");
            ui.wheel("m", 0.0);
            let hovers = ui.state().hovers.borrow().clone();
            assert_eq!(
                hovers[0],
                Some((Some("save".into()), Some("save".into()))),
                "{hovers:?}"
            );
            assert_eq!(hovers.len(), 2, "the wheel moved the pointer once: {hovers:?}");
            assert_eq!(
                hovers[1],
                Some((Some("m".into()), None)),
                "the matrix under the pointer"
            );
        }
        let m = fails(|| {
            let _ = Headless::new(mixed(Mode::UserData));
        });
        assert!(m.contains("`.user_data` is given in `build`"), "{m}");
    });
}

// A POST THAT WRITES THE GRID'S DATA AND ANNOUNCES IT through the matrix's handle: no state write, so no build; the
// announcement answers true (the handle is the live build's), and the grown table shows
#[test]
fn a_post_that_grows_the_grid_and_announces_it_through_a_handle_shows_the_new_rows_without_a_build() {
    testing::run(|| {
        let mut ui = hired(mixed(Mode::Plain));
        let before = ui.counters();
        post(&ui, |s| {
            s.sheet.rows.set(205);
            let said = s.matrix.get().unwrap().invalidate_all();
            s.notes.borrow_mut().push(format!("announced {said}"));
        });
        ui.advance(TICK);
        ui.advance(TICK);
        let c = ui.counters();
        assert_eq!(ui.state().notes.borrow().as_slice(), ["announced true"]);
        assert_eq!(c.builds, before.builds, "no state write: no build");
        assert_eq!(c.structures - before.structures, 1, "the structure asked again once");
        ui.wheel("m", -1000.0);
        let drawn: Vec<String> = ui.text_log().into_iter().map(|t| t.0).collect();
        assert!(drawn.contains(&"204.2".to_string()), "the new last row shows");
    });
}

// A PANIC IN A WRITE: `cell_assign` panics - its one message fails the act, the app is poisoned; no element was open,
// so nothing else is said, and the next app (the same thread) builds and writes as if none failed
#[test]
fn a_cell_assign_that_panics_fails_by_its_own_message_and_the_next_app_is_clean() {
    testing::run(|| {
        let mut app = mixed(Mode::AssignPanics);
        app.sheet.inputs = true;
        let mut ui = Headless::new(app).unwrap();
        ui.type_text("m", "Z");
        let m = fails(|| ui.press("Enter"));
        assert!(m.contains("cell_assign fails on purpose"), "{m}");
        assert!(!m.contains("left an element open"), "{m}");
        assert!(fails(|| ui.advance(TICK)).contains("failed before"), "poisoned");
        drop(ui);
        let mut app = mixed(Mode::Plain);
        app.sheet.inputs = true;
        let mut ui = Headless::new(app).unwrap();
        ui.type_text("m", "Q");
        ui.press("Enter");
        assert_eq!(ui.state().sheet.assigned.borrow().len(), 1, "the next app writes");
    });
}

// A PANIC IN A CELL'S ELEMENT, not caught: the panic's own message fails the act (the cell's open hstack adds none)
#[test]
fn a_cell_that_panics_inside_its_element_fails_by_the_panics_message_alone() {
    testing::run(|| {
        let m = fails(|| {
            let _ = Headless::new(mixed(Mode::CellPanics));
        });
        assert!(m.contains("the cell fails inside its hstack"), "{m}");
        assert!(!m.contains("left an element open"), "one message: {m}");
    });
}

// A MATRIX IN A COMPOSITE WHOSE BUILD PANICS: uncaught, the panic's message; caught by the app, the rule's one message
// (the element it left open, in the composite) - the matrix written before it changes neither, at the first build and
// at a rebuild
#[test]
fn a_matrix_beside_a_composite_whose_build_panics_fails_the_build_by_one_message() {
    testing::run(|| {
        for caught in [false, true] {
            let mut app = mixed(Mode::Merge);
            app.held = true;
            app.holder_boom = true;
            app.holder_caught = caught;
            let m = fails(|| {
                let _ = Headless::new(app);
            });
            let expected = if caught {
                "crymbleui: a panic left an element open: `vstack`, in the composite `Holder`; the app caught it, but a \
                 build cannot take back an element it began, so the build fails"
            } else {
                "the holder fails after its matrix"
            };
            assert!(m.contains(expected), "{m}");
            assert_eq!(m.matches("crymbleui:").count(), usize::from(caught), "one message: {m}");
            // at a rebuild
            let mut app = mixed(Mode::Merge);
            app.held = true;
            app.holder_caught = caught;
            let mut ui = Headless::new(app).unwrap();
            ui.wheel("m", -1.0);
            let m = fails(|| ui.state_mut().holder_boom = true);
            assert!(m.contains(expected), "{m}");
        }
    });
}

// A THEME SWITCH WHILE A HIGHLIGHT FADES: the fade goes on by crymbleui's clock through the rebuild the switch asks
// (alphas asked every frame), stops at 3 s, and the matrix then looks as in an app that switched without a highlight
#[test]
fn a_theme_switch_while_a_highlight_fades_keeps_the_fade_and_ends_as_without_one() {
    testing::run(|| {
        let mut ui = Headless::new(mixed(Mode::Merge)).unwrap();
        ui.click("glow");
        ui.advance(Duration::from_millis(1000));
        let a = ui.state().sheet.alphas.get();
        assert!(a > 0, "alphas asked while it fades");
        ui.click("dark");
        assert_eq!(ui.text("n"), "n 1 Dark");
        ui.advance(Duration::from_millis(500));
        let b = ui.state().sheet.alphas.get();
        assert!(b > a, "asked on after the switch's rebuild");
        ui.advance(Duration::from_millis(2000));
        ui.advance(Duration::from_millis(100));
        let c = ui.state().sheet.alphas.get();
        ui.advance(Duration::from_millis(100));
        assert_eq!(ui.state().sheet.alphas.get(), c, "none asked once the fade is over");
        let faded = ui.pixels();
        drop(ui);
        let mut plain = Headless::new(mixed(Mode::Merge)).unwrap();
        plain.click("dark");
        plain.advance(Duration::from_millis(3600));
        assert!(faded == plain.pixels(), "the faded matrix equals one never highlighted");
    });
}

// AN UNPLACED WIDGET DRAGGED OVER A MATRIX, and AN ADAPTER ANSWER DURING A HELD WIDGET DRAG: a drag with an end in the
// matrix is refused by name and leaves nothing held (the same drag then drops on its zone); a held drag of the unplaced
// widget while the matrix's highlight fades - its alphas cross every frame - drops the instance it took
#[test]
fn an_unplaced_widget_dragged_over_a_matrix_is_refused_and_a_held_drag_drops_while_the_adapter_answers() {
    testing::run(|| {
        let mut ui = Headless::new(mixed(Mode::Merge)).unwrap();
        let m = fails(|| ui.drag("src", "m"));
        assert!(m.contains("VirtualMatrix"), "{m}");
        let m = fails(|| ui.hold("src", "c0.3"));
        assert!(m.contains("VirtualMatrix"), "{m}");
        ui.drag("src", "zone");
        assert_eq!(ui.state().dropped.borrow().as_slice(), [Some("item".to_string())]);
        ui.click("glow");
        ui.hold("src", "zone");
        let before = ui.counters().grid_answers;
        for _ in 0..5 {
            ui.advance(Duration::from_millis(100));
        }
        let answers = ui.counters().grid_answers - before;
        assert!(answers > 0, "the adapter's answers crossed while the drag was held");
        ui.release();
        assert_eq!(ui.state().dropped.borrow().len(), 2, "the held drag drops");
        assert_eq!(ui.state().dropped.borrow()[1], Some("item".to_string()));
    });
}

// ---- THE JOINS of the matrix that leaves with an open edit (its commit through the lens of the build that placed it,
// the host's left adapters bound until the next build, the app's end releasing the tree before its callbacks end) with
// a build that fails by a panic that left an element open, the mailbox's idle tick, and the app's end beside a hook and
// a pending post ----

// An app with input cells and an edit open in cell 0.0 ("TYPED", not committed)
fn typed(app: Mixed) -> Headless<Mixed> {
    let mut app = app;
    app.sheet.inputs = true;
    app.sheet.big = true;
    let mut ui = Headless::new(app).unwrap();
    ui.click("m");
    ui.type_text("m", "TYPED");
    assert!(ui.state().sheet.assigned.borrow().is_empty(), "the edit is open");
    ui
}

// A FAILED BUILD (a caught panic that left an element open) while an edit is open: the build fails by the rule's one
// message and the app with it - no table of its lenses went live (the live build and the one before it are the last
// good ones), and nothing runs any more: no later build leaves the matrix out, and the app's end, which releases the
// tree, commits nothing through the failed app (crymbleui's commit is a callback, and a failed app's callbacks are
// refused). Its end is clean: the state dropped (the worker's queue with it), and the next app on the thread commits
// its own edit to its own grid
#[test]
fn a_build_that_fails_while_an_edit_is_open_fails_the_app_and_its_end_commits_nothing() {
    testing::run(|| {
        let mut app = mixed(Mode::Plain);
        app.held = true;
        app.holder_caught = true;
        let mut ui = typed(app);
        let log = ui.state().sheet.assigned.clone();
        let m = fails(|| ui.state_mut().holder_boom = true);
        assert_eq!(
            m,
            "crymbleui: a panic left an element open: `vstack`, in the composite `Holder`; the app caught it, but a \
             build cannot take back an element it began, so the build fails"
        );
        assert!(
            fails(|| ui.state_mut().show = false).contains("failed before"),
            "poisoned: no good build follows"
        );
        drop(ui);
        assert!(
            log.borrow().is_empty(),
            "nothing committed through the failed app: {:?}",
            log.borrow()
        );
        assert_eq!(
            Rc::strong_count(&log),
            1,
            "the failed app's state is dropped at its end"
        );
        // the next app: its edit, its grid
        let mut ui = typed(mixed(Mode::Plain));
        let next = ui.state().sheet.assigned.clone();
        ui.state_mut().show = false;
        assert_eq!(
            next.borrow().as_slice(),
            ["0.0=TYPED"],
            "the next app's matrix left: its edit committed"
        );
    });
}

// THE IDLE TICK while a left matrix's adapter waits for the next build: the edit stays open across idle ticks (none of
// the app's code ran: no commit, no build); the post that hides the matrix commits it to its grid once, as the matrix
// leaves; the idle ticks after it, while the host keeps the left adapter bound, cross nothing to it and build nothing;
// the next post that writes the state builds (unbinding it), and the app's end commits nothing more
#[test]
fn idle_mailbox_ticks_around_a_left_matrixs_commit_neither_lose_nor_repeat_it() {
    testing::run(|| {
        let mut app = mixed(Mode::Plain);
        app.sheet.inputs = true;
        app.sheet.big = true;
        let mut ui = hired(app);
        ui.click("m");
        ui.type_text("m", "TYPED");
        let log = ui.state().sheet.assigned.clone();
        let c0 = ui.counters();
        for _ in 0..20 {
            ui.advance(TICK);
        }
        let c1 = ui.counters();
        assert_eq!(c1.actions - c0.actions, 20, "twenty ticks ran");
        assert_eq!(c1.builds, c0.builds, "idle ticks build nothing");
        assert!(log.borrow().is_empty(), "the edit stays open across idle ticks");
        post(&ui, |s| s.show = false);
        ui.advance(TICK);
        assert_eq!(log.borrow().as_slice(), ["0.0=TYPED"], "committed as the matrix left");
        let c2 = ui.counters();
        assert_eq!(c2.builds, c1.builds + 1, "the post's write built once");
        for _ in 0..20 {
            ui.advance(TICK);
        }
        let c3 = ui.counters();
        assert_eq!(c3.actions - c2.actions, 20, "twenty ticks ran");
        assert_eq!(c3.builds, c2.builds, "idle ticks build nothing");
        assert_eq!(
            (c3.grid_answers, c3.cells, c3.structures, c3.spans),
            (c2.grid_answers, c2.cells, c2.structures, c2.spans),
            "nothing crosses for the left matrix"
        );
        post(&ui, |s| s.n += 1);
        ui.advance(TICK);
        assert_eq!(ui.counters().builds, c3.builds + 1, "the next build");
        drop(ui);
        assert_eq!(log.borrow().as_slice(), ["0.0=TYPED"], "committed once");
    });
}

// THE APP'S END with a hook (the window's `on_closed`), a pending post and an open edit: crymbleui releases the tree
// and commits the edit to its grid (a Crystal app's commit reaches its adapter as it ends); the window's close was not
// asked, so `on_closed` does not run (crymbleui's release does not ask it); the queued post never runs and is dropped
// with the app - nothing of the app runs after its end but the commit
struct Counted(Arc<AtomicUsize>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn the_apps_end_commits_an_open_edit_runs_no_hook_and_drops_the_pending_post() {
    testing::run(|| {
        let mut app = mixed(Mode::Plain);
        app.closing = true;
        app.sheet.inputs = true;
        app.sheet.big = true;
        let mut ui = hired(app);
        ui.click("m");
        ui.type_text("m", "END");
        let log = ui.state().sheet.assigned.clone();
        let queued = Arc::new(AtomicUsize::new(0));
        let counted = Counted(queued.clone());
        post(&ui, move |s| {
            let _c = &counted;
            s.sheet.assigned.borrow_mut().push("post".into());
        });
        drop(ui);
        assert_eq!(log.borrow().as_slice(), ["0.0=END"], "the commit, and nothing else ran");
        assert_eq!(
            queued.load(Ordering::SeqCst),
            1,
            "the pending post dropped with the app"
        );
        assert_eq!(Rc::strong_count(&log), 1, "the state dropped");
    });
}
