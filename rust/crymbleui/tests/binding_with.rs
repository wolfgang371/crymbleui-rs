// Two-way binding where the other parts of the crate meet it, through the real library, headless (public API only): a
// bound edit beside a matrix with merged cells (it ran the app's code: the span memo drops; nothing rebuilds), a bound
// input that carries user data and takes the hover, a worker's post that writes a bound field and idle mailbox ticks
// beside bound edits, a build that fails by a panic that left an element open (and a lens that panics) with bound
// widgets, a theme switch with bound widgets, a bound widget in a build beside an unplaced element, statements and a
// write through a handle, and `testing::run`'s bound (ten minutes) beside the harness uses that wait without one.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::widget::TextInput;
use crymbleui::{App, Commands, Grid, Mailbox, State, Theme, ThemeName, Ui};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const TICK: Duration = Duration::from_millis(10);

type Post = Box<dyn FnOnce(&mut State<'_, Bench>) + Send>;

// what the hover hook saw: the hovered widget's id and its user data `k`, or no widget
type Seen = Option<(Option<String>, Option<String>)>;

// A 200 x 40 sheet of text cells, merged 2 x 2 blocks down its first two columns
struct Sheet;

impl Grid<Bench> for Sheet {
    fn row_count(&self) -> usize {
        200
    }
    fn col_count(&self) -> usize {
        40
    }
    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        (vec![1.0; 200], vec![5.0; 40])
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if col < 2 && row + 1 < 200 {
            let top = row / 2 * 2;
            return ((top, 0), (top + 1, 1));
        }
        ((row, col), (row, col))
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Bench>) {
        ui.text(format!("{row}.{col}"));
    }
}

#[derive(Default)]
struct Bench {
    name: String,
    done: bool,
    // a state write: a rebuild
    n: u32,
    // the matrix is placed
    matrix: bool,
    // the build panics inside an open element, the panic caught by the build
    boom: bool,
    // the name's lens panics
    lens_panics: bool,
    // the name's lens's runs: one when a build reads it, one at each edit
    lens_calls: Rc<Cell<u32>>,
    // what the hover hook saw: the hovered widget's id and its user data `k`
    hovers: RefCell<Vec<Seen>>,
    // what a handle read in an action
    read: RefCell<Vec<String>>,
    asks: Option<Sender<Post>>,
    acks: Option<Receiver<()>>,
    builds: Cell<u32>,
    // held by the state only: its count tells whether the app's end dropped the state
    alive: Rc<()>,
}

impl App for Bench {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        let panics = self.lens_panics;
        let calls = self.lens_calls.clone();
        let name = ui.bind(move |s: &mut Bench| {
            calls.set(calls.get() + 1);
            assert!(!panics, "the name's lens panics");
            &mut s.name
        });
        let done = ui.bind(|s| &mut s.done);
        let theme = Theme::current().name;
        ui.window("Bound with", 800, 600).children(|ui| {
            ui.vstack().id("form").children(|ui| {
                ui.text(format!("n {} {theme}", self.n)).id("n");
                let t = ui.text("before").id("t").handle();
                t.set_text("written in build");
                ui.text_input().bind(name).id("in").user_data(&[("k", "in")]);
                ui.checkbox("Done", done).id("done");
                ui.button("noop").id("noop").action(|_| {});
                ui.button("nested").id("nested").action(|s| {
                    let (tx, rx) = channel();
                    testing::run(move || tx.send(()).unwrap());
                    rx.recv().unwrap();
                    s.n += 1;
                });
                ui.button("read").id("read").action(|s| {
                    let h = s.find::<TextInput>("in").unwrap();
                    let line = format!("{:?} {:?}", h.value(), h.user_data("k"));
                    s.read.borrow_mut().push(line);
                });
                ui.button("dark").id("dark").action(|s| {
                    Theme::set(ThemeName::Dark);
                    s.name.push('!');
                });
                ui.button("hire").id("hire").action(|s| {
                    let (ask_tx, ask_rx) = channel::<Post>();
                    let (ack_tx, ack_rx) = channel();
                    s.spawn(move |mb: Mailbox<Bench>| {
                        for p in ask_rx {
                            mb.post(p);
                            let _ = ack_tx.send(());
                        }
                    });
                    s.asks = Some(ask_tx);
                    s.acks = Some(ack_rx);
                });
                if self.boom {
                    let caught = catch_unwind(AssertUnwindSafe(|| {
                        ui.hstack().id("half").children(|ui| {
                            ui.text("half");
                            panic!("the build fails inside its hstack")
                        });
                    }));
                    assert!(caught.is_err());
                }
                if self.matrix {
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(|_: &Bench| &Sheet).id("m");
                    });
                }
            });
            let _ = ui.unplaced(|ui| ui.button("Item").id("item").action(|_| {}).handle());
        });
        ui.on_closed(|_| {});
        ui.on_hover_change(|s| {
            let seen = s.hovered_widget().map(|h| (h.id().flatten(), h.user_data("k")));
            s.hovers.borrow_mut().push(seen);
        });
    }
}

fn message(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

fn fails(f: impl FnOnce()) -> String {
    message(catch_unwind(AssertUnwindSafe(f)).expect_err("it fails"))
}

// The app with its serving worker (a live mailbox: its tick runs every 10 ms)
fn hired(app: Bench) -> Headless<Bench> {
    let mut ui = Headless::new(app).unwrap();
    ui.click("hire");
    ui
}

// The worker posts `f` (queued: it runs at the next tick)
fn post(ui: &Headless<Bench>, f: impl FnOnce(&mut State<'_, Bench>) + Send + 'static) {
    ui.state().asks.as_ref().unwrap().send(Box::new(f)).unwrap();
    ui.state().acks.as_ref().unwrap().recv().unwrap();
}

// The tiles a row's scroll of the matrix asks
fn scroll_tiles(ui: &mut Headless<Bench>) -> u64 {
    let s = ui.counters().spans;
    ui.wheel("m", -1.0);
    ui.counters().spans - s
}

// A BOUND EDIT BESIDE A MATRIX WITH MERGED CELLS: the edit writes the app's state (its field), so it ran the app's
// code - the host drops the matrix's span tiles as after an action, and the next scroll asks every tile in view
// again; the edit itself builds nothing and asks no tile
#[test]
fn a_bound_edit_beside_a_merged_matrix_drops_its_span_memo_and_builds_nothing() {
    testing::run(|| {
        let mut ui = Headless::new(Bench {
            matrix: true,
            ..Bench::default()
        })
        .unwrap();
        scroll_tiles(&mut ui);
        let quiet = scroll_tiles(&mut ui);
        ui.click("noop");
        let after_action = scroll_tiles(&mut ui);
        assert!(
            quiet < after_action,
            "an action drops the memo ({quiet} against {after_action})"
        );
        let (b0, s0) = (ui.counters().builds, ui.counters().spans);
        ui.type_text("in", "Z");
        assert_eq!(ui.state().name, "Z", "the edit wrote the field");
        assert_eq!(ui.counters().builds, b0, "a bound edit builds nothing");
        assert_eq!(ui.counters().spans, s0, "and asks no tile");
        let after_edit = scroll_tiles(&mut ui);
        println!(
            "[counters] a row's scroll: quiet {quiet}, after an action {after_action}, after a bound edit {after_edit}"
        );
        assert_eq!(
            after_edit, after_action,
            "the bound edit dropped the memo as an action does (quiet: {quiet})"
        );
    });
}

// A BOUND INPUT THAT CARRIES USER DATA AND TAKES THE HOVER: the hover hook sees the input with its user data, a handle
// in an action reads its value and its user data, and the edit still writes the field without a build
#[test]
fn a_bound_input_with_user_data_takes_the_hover_and_its_edits() {
    testing::run(|| {
        let mut ui = Headless::new(Bench::default()).unwrap();
        ui.hover("in");
        let b0 = ui.counters().builds;
        ui.type_text("in", "Zed");
        assert_eq!(ui.state().name, "Zed");
        assert_eq!(ui.counters().builds, b0, "no build");
        ui.hover("noop");
        ui.hover("in");
        let seen: Vec<_> = ui.state().hovers.borrow().clone();
        let input = Some((Some("in".to_string()), Some("in".to_string())));
        assert_eq!(seen.first(), Some(&input), "{seen:?}");
        assert_eq!(seen.last(), Some(&input), "{seen:?}");
        ui.click("read");
        assert_eq!(ui.state().read.borrow().as_slice(), [r#"Some("Zed") Some("in")"#]);
    });
}

// A WORKER'S POST THAT WRITES A BOUND FIELD: one rebuild, the widget shows it, and no edit comes back (no second
// build); idle ticks beside bound edits build nothing, and the edits land in the field
#[test]
fn a_post_writing_a_bound_field_rebuilds_once_and_idle_ticks_beside_bound_edits_build_nothing() {
    testing::run(|| {
        let mut ui = hired(Bench::default());
        ui.advance(TICK);
        let b0 = ui.counters().builds;
        post(&ui, |s| s.name = "posted".into());
        ui.advance(TICK);
        assert_eq!(ui.counters().builds, b0 + 1, "the post's write: one build");
        assert_eq!(ui.text("in"), "posted");
        for _ in 0..5 {
            ui.advance(TICK);
        }
        assert_eq!(ui.counters().builds, b0 + 1, "no edit came back");
        let a0 = ui.counters().actions;
        for c in ["x", "y", "z"] {
            ui.type_text("in", c);
            ui.advance(TICK);
            ui.advance(TICK);
        }
        let c = ui.counters();
        assert_eq!(c.builds, b0 + 1, "bound edits and idle ticks build nothing");
        assert!(c.actions - a0 >= 6, "the ticks ran ({})", c.actions - a0);
        let name = ui.state().name.clone();
        assert_eq!(ui.text("in"), name, "the widget shows the field");
        let mut chars: Vec<char> = name.chars().collect();
        chars.sort_unstable();
        assert_eq!(
            chars.into_iter().collect::<String>(),
            "deopstxyz",
            "the post's value and every key ({name})"
        );
    });
}

// A BUILD THAT FAILS by a caught panic that left an element open, beside bound widgets: the rule's one message; the
// failed app runs none of its code - an edit of its last bound input writes no field - and the next app on the thread
// binds its own, untouched by the Sources the failed one kept
#[test]
fn a_build_that_fails_by_the_panic_rule_beside_bindings_and_the_next_app_is_clean() {
    testing::run(|| {
        let mut ui = Headless::new(Bench::default()).unwrap();
        ui.type_text("in", "a");
        let m = fails(|| ui.state_mut().boom = true);
        assert!(m.contains("a panic left an element open: `hstack`"), "{m}");
        let typed = catch_unwind(AssertUnwindSafe(|| ui.type_text("in", "b")));
        assert_eq!(ui.state().name, "a", "a failed app's edit writes no field");
        if let Err(p) = typed {
            let m = message(p);
            assert!(m.contains("failed before"), "{m}");
        }
        let alive = ui.state().alive.clone();
        drop(ui);
        assert_eq!(Rc::strong_count(&alive), 1, "the failed app's end dropped its state");
        let mut next = Headless::new(Bench::default()).unwrap();
        next.type_text("in", "c");
        assert_eq!(next.state().name, "c", "the next app binds its own");
        assert_eq!(next.text("in"), "c");
    });
}

// A LENS THAT PANICS when the build reads it: the build fails naming the binding, not by the open-element rule (no
// element is open: the lens runs after the build)
#[test]
fn a_lens_that_panics_when_the_build_reads_it_fails_naming_the_binding_not_an_open_element() {
    testing::run(|| {
        let mut ui = Headless::new(Bench::default()).unwrap();
        let m = fails(|| ui.state_mut().lens_panics = true);
        assert!(m.contains("the lens of text_input's binding to a"), "{m}");
        assert!(m.contains("the name's lens panics"), "{m}");
        assert!(!m.contains("left an element open"), "{m}");
    });
}

// A THEME SWITCH WITH BOUND WIDGETS, its action writing a bound field: the switch's rebuild sends the fields and no
// edit comes back from it (the build's own values are written untold); the field's new text and the check show, and
// the next key lands in the same field
#[test]
fn a_theme_switch_keeps_bound_widgets_values_and_their_edits() {
    testing::run(|| {
        let mut ui = Headless::new(Bench::default()).unwrap();
        ui.type_text("in", "abc");
        ui.click("done");
        let b0 = ui.counters().builds;
        let calls = ui.state().lens_calls.get();
        ui.click("dark");
        assert_eq!(ui.counters().builds, b0 + 1, "the switch's one rebuild");
        assert_eq!(
            ui.state().lens_calls.get(),
            calls + 1,
            "the rebuild read the field once, and no edit came back from it"
        );
        assert!(ui.text("n").ends_with("Dark"), "{}", ui.text("n"));
        assert_eq!(ui.text("in"), "abc!", "the field the switch wrote");
        assert!(ui.checked("done"));
        ui.type_text("in", "d");
        assert_eq!(
            ui.state().name,
            "abcd!",
            "the caret stayed where it was, as for a Crystal app's Source write"
        );
        assert_eq!(ui.text("in"), "abcd!");
        assert!(ui.state().done);
        Theme::set(ThemeName::Light);
    });
}

// A BOUND WIDGET IN A BUILD WITH AN UNPLACED ELEMENT, STATEMENTS AFTER THE ROOT AND A WRITE THROUGH A HANDLE: the
// build's sections in their order (root, statements, the bindings' values, the writes) go live; the write shows, the
// edit writes its field, the unplaced element is no part of the tree
#[test]
fn a_bound_widget_beside_an_unplaced_element_statements_and_a_handle_write() {
    testing::run(|| {
        let mut ui = Headless::new(Bench {
            name: "start".into(),
            ..Bench::default()
        })
        .unwrap();
        assert_eq!(ui.text("t"), "written in build");
        assert_eq!(ui.text("in"), "start");
        assert!(!ui.present("item"), "the unplaced element is placed nowhere");
        ui.type_text("in", "!");
        assert_eq!(ui.state().name, "start!");
        ui.state_mut().n += 1;
        assert_eq!(ui.text("t"), "written in build");
        assert_eq!(ui.text("in"), "start!");
    });
}

// THE APP'S END WITH A BOUND INPUT FOCUSED and an edit in it: the end releases the tree and calls nothing of the app's
// (no edit comes back from the release), the state drops, and the next app binds its own
#[test]
fn the_apps_end_with_a_focused_bound_input_drops_the_state_and_the_next_app_binds_its_own() {
    testing::run(|| {
        let mut ui = Headless::new(Bench::default()).unwrap();
        ui.type_text("in", "open");
        let alive = ui.state().alive.clone();
        drop(ui);
        assert_eq!(Rc::strong_count(&alive), 1, "the state dropped");
        let mut next = Headless::new(Bench::default()).unwrap();
        next.type_text("in", "x");
        assert_eq!(next.state().name, "x");
    });
}

// `testing::run`'S BOUND beside the uses that wait without one (a body that blocks on a channel, as the mailbox tests'
// helpers do; `run` called again on the GUI thread, from the body and from an action, as helpers and examples do): a
// call on the GUI thread runs its body there and then - it never queues behind the body that holds the thread, which
// would wait out the bound on itself
#[test]
fn testing_run_on_the_gui_thread_runs_at_once_beside_bodies_that_block_without_a_bound() {
    testing::run(|| {
        let (tx, rx) = channel();
        testing::run(move || tx.send(7).unwrap());
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)),
            Ok(7),
            "the nested body ran at once"
        );
        let mut ui = hired(Bench::default());
        post(&ui, |s| s.name = "posted".into());
        ui.advance(TICK);
        let b0 = ui.counters().builds;
        ui.click("nested");
        assert_eq!(
            ui.counters().builds,
            b0 + 1,
            "the action ran its nested body and wrote the state"
        );
        assert_eq!(ui.text("in"), "posted");
    });
}
