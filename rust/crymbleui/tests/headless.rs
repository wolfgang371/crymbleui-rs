// The runtime through the real library, headless, as an application's tests use it (public API only): starting and
// dropping apps, the start hook, timers, a run inside a run, and every failure path - a panic in build, in an action, in a timer block,
// a build crymbleui refuses, a call off the GUI thread or a query outside a callback, a second live app, a second
// runtime - each coming back to the caller as a panic or an error, never an abort. Custom widgets: tests/custom.rs.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, Commands, Drag, DragData, Error, State, Ui};
use std::any::Any;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

#[derive(Default)]
struct Counter {
    count: i32,
    // a fault to plant: 0 none, 1 build panics, 2 the click panics, 3 the click asks for a panicking timer, 4 a build
    // whose root is no window, 5 the click asks for a build crymbleui refuses (a tab outside tabs), 6 that build
    fault: u8,
    // what the click asks for: a timer adding 10 after a second
    timer: bool,
    // what the app's start asks for: a timer adding 1,000 after half a second
    on_start: bool,
    // whether the app's start writes the state too: the count set to 7
    start_writes: bool,
}

impl App for Counter {
    fn build(&self, ui: &mut Ui<Self>) {
        if self.fault == 1 {
            panic!("build fails on purpose");
        }
        let body = |ui: &mut Ui<Self>| {
            ui.text(format!("Count: {}", self.count)).id("count");
            ui.button("Inc").id("inc").action(|s| {
                s.count += 1;
                match s.fault {
                    2 => panic!("an action fails on purpose"),
                    3 => s.after(Duration::from_millis(100), |_| panic!("a timer block fails on purpose")),
                    5 => s.fault = 6,
                    _ => {}
                }
                if s.timer {
                    s.after(Duration::from_secs(1), |s| s.count += 10);
                }
            });
        };
        if self.fault == 4 {
            ui.vstack().children(body); // no window
        } else if self.fault == 6 {
            ui.window("Counter", 200, 100).children(|ui| ui.tab("t").children(body));
        } else {
            ui.window("Counter", 200, 100).children(|ui| ui.vstack().children(body));
        }
    }

    fn start(s: &mut State<'_, Self>) {
        if s.on_start {
            s.after(Duration::from_millis(500), |s| s.count += 1000);
        }
        if s.start_writes {
            s.count = 7;
        }
    }
}

fn counter(fault: u8) -> Counter {
    Counter {
        fault,
        ..Counter::default()
    }
}

fn message(p: Box<dyn Any + Send>) -> String {
    match p.downcast::<String>() {
        Ok(s) => *s,
        Err(p) => p.downcast_ref::<&str>().map(|s| s.to_string()).unwrap_or_default(),
    }
}

fn fails(f: impl FnOnce()) -> String {
    message(catch_unwind(AssertUnwindSafe(f)).expect_err("a panic"))
}

#[test]
fn an_app_starts_acts_and_is_dropped() {
    testing::run(|| {
        let mut ui = Headless::new(Counter::default()).unwrap();
        assert_eq!(ui.text("count"), "Count: 0");
        ui.click("inc");
        assert_eq!(ui.text("count"), "Count: 1");
        assert_eq!(ui.pixels().len(), 200 * 100 * 4, "the window's size, from its build");
        drop(ui);
        let again = Headless::new(Counter::default()).unwrap();
        assert_eq!(again.text("count"), "Count: 0", "a fresh app");
    });
}

#[test]
fn the_tree_names_the_window_and_every_widget_by_its_path_id() {
    testing::run(|| {
        let mut ui = Headless::new(Counter::default()).unwrap();
        let tree =
            "window 200x100 \"Counter\" quits 0\nWindow\nWindow/VStack\nWindow/VStack/count\nWindow/VStack/inc\n";
        assert_eq!(ui.tree(), tree);
        ui.click("inc");
        assert_eq!(ui.tree(), tree, "an id names its widget whatever it shows");
    });
}

// An app whose window asks for a resizable OS window or not (`None`: the builder's default); its button flips it
struct Sizable {
    resizable: Option<bool>,
}

impl App for Sizable {
    fn build(&self, ui: &mut Ui<Self>) {
        let mut window = ui.window("Sizable", 200, 100);
        if let Some(r) = self.resizable {
            window = window.resizable(r);
        }
        window.children(|ui| {
            ui.button("Flip")
                .id("flip")
                .action(|s| s.resizable = Some(!s.resizable.unwrap_or(true)));
        });
    }
}

#[test]
fn the_tree_says_when_the_window_was_asked_not_to_be_resizable() {
    testing::run(|| {
        let first = |ui: &Headless<Sizable>| ui.tree().lines().next().unwrap_or_default().to_string();
        let ui = Headless::new(Sizable { resizable: None }).unwrap();
        assert_eq!(
            first(&ui),
            "window 200x100 \"Sizable\" quits 0",
            "the default: resizable, not said"
        );
        drop(ui);
        let ui = Headless::new(Sizable { resizable: Some(true) }).unwrap();
        assert_eq!(first(&ui), "window 200x100 \"Sizable\" quits 0");
        drop(ui);
        let mut ui = Headless::new(Sizable { resizable: Some(false) }).unwrap();
        assert_eq!(
            first(&ui),
            "window 200x100 \"Sizable\" quits 0 not resizable",
            "crymbleui's Window#resizable"
        );
        ui.click("flip");
        assert_eq!(
            first(&ui),
            "window 200x100 \"Sizable\" quits 0",
            "the tree says what the last build asked"
        );
    });
}

// An app whose one button quits
#[derive(Default)]
struct Quitter;

impl App for Quitter {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Quitter", 100, 50).children(|ui| {
            ui.button("Quit").id("quit").action(|s| s.quit());
        });
    }
}

#[test]
fn a_quit_closes_nothing_headless_and_the_tree_counts_it() {
    testing::run(|| {
        let mut ui = Headless::new(Quitter).unwrap();
        let tree = |quits: u32| format!("window 100x50 \"Quitter\" quits {quits}\nWindow\nWindow/quit\n");
        assert_eq!(ui.tree(), tree(0));
        ui.click("quit");
        assert_eq!(ui.tree(), tree(1), "the quit asked");
        ui.click("quit");
        assert_eq!(ui.tree(), tree(2), "the app goes on: each quit asked is counted");
    });
}

// An app that quits, then fails: its failure ends it (a window closes), but it is no quit the app asked for
#[derive(Default)]
struct QuitsThenFails;

impl App for QuitsThenFails {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Fails", 200, 100).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("Quit").id("quit").action(|s| s.quit());
                ui.button("Boom").id("boom").action(|_| panic!("boom"));
            });
        });
    }
}

#[test]
fn a_failure_is_no_quit_the_app_asked_for() {
    testing::run(|| {
        let mut ui = Headless::new(QuitsThenFails).unwrap();
        let tree = |quits: u32| {
            format!(
                "window 200x100 \"Fails\" quits {quits}\nWindow\nWindow/VStack\nWindow/VStack/quit\nWindow/VStack/boom\n"
            )
        };
        ui.click("quit");
        assert_eq!(ui.tree(), tree(1), "the quit asked");
        assert_eq!(fails(|| ui.click("boom")), "boom");
        assert_eq!(ui.tree(), tree(1), "the failure counts no quit");
    });
}

#[test]
fn the_start_hook_runs_once_before_the_first_frame_and_can_ask_for_timers() {
    testing::run(|| {
        let mut ui = Headless::new(Counter {
            on_start: true,
            ..Counter::default()
        })
        .unwrap();
        assert_eq!(ui.text("count"), "Count: 0");
        ui.advance(Duration::from_millis(400));
        assert_eq!(
            ui.text("count"),
            "Count: 0",
            "not due yet: the clock is crymbleui's, held"
        );
        ui.advance(Duration::from_millis(200));
        assert_eq!(ui.text("count"), "Count: 1000");
        ui.advance(Duration::from_secs(5));
        assert_eq!(ui.state().count, 1000, "once");
    });
}

// The Crystal twin (host/spec/boundary_spec.cr, "builds once more after the start only when it rebuilds") builds 2 and
// 3: two to start (the first gives the window's size), one more only after an on_start that called a setter
#[test]
fn the_start_rebuilds_only_when_it_writes_the_state_as_a_crystal_on_start_does() {
    testing::run(|| {
        let asks = Headless::new(Counter {
            on_start: true,
            ..Counter::default()
        })
        .unwrap();
        assert_eq!(
            asks.counters().builds,
            2,
            "a start that only asks for a timer: no rebuild"
        );
        drop(asks);
        let writes = Headless::new(Counter {
            on_start: true,
            start_writes: true,
            ..Counter::default()
        })
        .unwrap();
        assert_eq!(
            writes.counters().builds,
            3,
            "a start that writes the state: one rebuild"
        );
        assert_eq!(writes.text("count"), "Count: 7", "the rebuild shows the write");
    });
}

#[test]
fn a_timer_asked_in_an_action_fires_once_after_its_delay() {
    testing::run(|| {
        let mut ui = Headless::new(Counter {
            timer: true,
            ..Counter::default()
        })
        .unwrap();
        ui.click("inc");
        ui.advance(Duration::from_millis(900));
        assert_eq!(ui.text("count"), "Count: 1");
        ui.advance(Duration::from_millis(200));
        assert_eq!(ui.text("count"), "Count: 11");
        ui.advance(Duration::from_secs(3));
        assert_eq!(ui.text("count"), "Count: 11");
    });
}

// A recursive grid: a 2x2 grid whose top right cell is a nested grid of two rows (the left cells span them); the
// bottom row ragged (one cell) when asked
#[derive(Default)]
struct Cells {
    clicked: String,
    ragged: bool,
}

impl App for Cells {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Cells", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(format!("clicked {}", self.clicked)).id("clicked");
                ui.recursive_grid().spacing(5.0).rows(|g| {
                    g.row(|ui| {
                        ui.button("A").id("a").action(|s| s.clicked = "A".into());
                        ui.recursive_grid().id("inner").rows(|g| {
                            g.row(|ui| {
                                ui.button("B1").id("b1").action(|s| s.clicked = "B1".into());
                            });
                            g.row(|ui| {
                                ui.button("B2").id("b2").action(|s| s.clicked = "B2".into());
                            });
                        });
                    });
                    g.row(|ui| {
                        ui.button("C").id("c").action(|s| s.clicked = "C".into());
                        if !self.ragged {
                            ui.button("D").id("d").action(|s| s.clicked = "D".into());
                        }
                    });
                });
            });
        });
    }
}

#[test]
fn a_recursive_grid_places_each_cell_in_its_row_and_each_action_fires_its_own() {
    testing::run(|| {
        let mut ui = Headless::new(Cells::default()).unwrap();
        assert_eq!(
            ui.tree(),
            "window 300x200 \"Cells\" quits 0\nWindow\nWindow/VStack\nWindow/VStack/clicked\n\
             Window/VStack/recursive_grid\nWindow/VStack/recursive_grid/a\nWindow/VStack/recursive_grid/c\n\
             Window/VStack/recursive_grid/d\nWindow/VStack/recursive_grid/inner\n\
             Window/VStack/recursive_grid/inner/b1\nWindow/VStack/recursive_grid/inner/b2\n"
        );
        for id in ["a", "b1", "b2", "c", "d"] {
            ui.click(id);
            assert_eq!(ui.text("clicked"), format!("clicked {}", id.to_uppercase()));
        }
    });
}

crymbleui::data! {
    // A drag type of the app's own: a card and its number
    struct Card { title: String, number: i32 }
}

impl Drag for Card {
    const DATA_TYPE: &'static str = "card";
    fn display_text(&self) -> Option<&str> {
        Some(&self.title)
    }
}

// Drags of the app's own type and of text onto zones of either type, and a multi-select combo box's set
#[derive(Default)]
struct Board {
    got: Vec<String>,
    picked: BTreeSet<i32>,
}

impl App for Board {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Board", 400, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.hstack().spacing(10.0).children(|ui| {
                    let card = Card {
                        title: "Seven".into(),
                        number: 7,
                    };
                    ui.draggable(Some(DragData::new(card))).id("card").children(|ui| {
                        ui.text("Card");
                    });
                    ui.draggable(Some(DragData::text("plain"))).id("note").children(|ui| {
                        ui.text("Note");
                    });
                    ui.draggable(None).id("empty").children(|ui| {
                        ui.text("Empty");
                    });
                    ui.drop_zone(&["card"])
                        .id("cards")
                        .on_drop(|s, d, _| {
                            // the app's own type comes back as itself
                            let c = d.get::<Card>().expect("a card");
                            s.got.push(format!("{} {} {:?}", c.title, c.number, d.display_text()));
                        })
                        .children(|ui| {
                            ui.text("Cards");
                        });
                    ui.drop_zone(&["text"])
                        .id("texts")
                        .on_drop(|s, d, _| {
                            s.got.push(format!(
                                "{} {:?} {}",
                                d.data_type(),
                                d.display_text(),
                                d.get::<Card>().is_none()
                            ));
                        })
                        .children(|ui| {
                            ui.text("Texts");
                        });
                });
                ui.combo_box_items(&["a", "b", "c", "d"], &self.picked)
                    .id("multi")
                    .action(|s, v| s.picked = v);
                ui.text(format!("{:?}", self.picked)).id("picked");
            });
        });
    }
}

#[test]
fn a_drag_of_the_apps_own_type_comes_back_as_itself_and_a_refused_drop_drops_nothing() {
    testing::run(|| {
        let mut ui = Headless::new(Board::default()).unwrap();
        ui.drag("card", "cards");
        ui.drag("note", "texts");
        assert_eq!(ui.state().got, ["Seven 7 Some(\"Seven\")", "text Some(\"plain\") true"]);
        let refused = fails(|| ui.drag("card", "texts"));
        assert!(
            refused.contains("the drop was refused: \"texts\" does not accept (a card drag)"),
            "{refused}"
        );
        let refused = fails(|| ui.drag("empty", "cards"));
        assert!(refused.contains("gave no drag data"), "{refused}");
        assert_eq!(ui.state().got.len(), 2, "a refused drop drops nothing");
        ui.drag("card", "cards");
        assert_eq!(ui.state().got.len(), 3, "and a drag lands after it");
    });
}

#[test]
fn a_multi_select_combo_box_hands_the_whole_set_to_its_action_and_shows_the_state_set() {
    testing::run(|| {
        let mut ui = Headless::new(Board::default()).unwrap();
        ui.click("multi");
        ui.press("Down");
        ui.press("Down");
        ui.type_text("text_input", " ");
        ui.press("Up");
        ui.type_text("text_input", " ");
        assert_eq!(ui.state().picked, BTreeSet::from([1, 2]));
        assert_eq!(ui.text("picked"), "{1, 2}");
        ui.press("Escape");
        ui.state_mut().picked = BTreeSet::from([3, 0]);
        assert_eq!(ui.text("picked"), "{0, 3}");
        ui.click("multi");
        // the state's set is crymbleui's: a space typed on the highlighted row (the lowest selected, a) takes a out
        ui.type_text("text_input", " ");
        assert_eq!(ui.state().picked, BTreeSet::from([3]));
    });
}

// Rows of different lengths: crymbleui refuses them (its grid "needs to be rectangular"), at the first build as at a
// rebuild; the Rust side restates no rule of crymbleui's grid
#[test]
fn a_ragged_recursive_grid_is_refused_by_crymbleui_at_the_start_and_at_a_rebuild() {
    testing::run(|| {
        let first = Headless::new(Cells {
            ragged: true,
            ..Cells::default()
        });
        let Err(Error::Runtime(e)) = first else {
            panic!("a ragged grid starts")
        };
        assert!(e.contains("local input matrix needs to be rectangular"), "{e}");
        let mut ui = Headless::new(Cells::default()).unwrap();
        let e = fails(|| ui.state_mut().ragged = true);
        assert!(e.contains("local input matrix needs to be rectangular"), "{e}");
    });
}

static FIRED: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
struct Pending;
impl App for Pending {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Pending", 100, 60).children(|ui| {
            ui.button("arm").action(|s| {
                s.after(Duration::from_secs(1), |_| {
                    FIRED.fetch_add(1, Ordering::SeqCst);
                })
            });
        });
    }
}

#[test]
fn an_app_dropped_with_a_timer_pending_never_runs_it() {
    testing::run(|| {
        let mut ui = Headless::new(Pending).unwrap();
        ui.click("arm");
        drop(ui);
        let mut next = Headless::new(Pending).unwrap();
        next.advance(Duration::from_secs(3));
        assert_eq!(
            FIRED.load(Ordering::SeqCst),
            0,
            "the dropped app's block was not called"
        );
        next.click("arm");
        next.advance(Duration::from_secs(3));
        assert_eq!(FIRED.load(Ordering::SeqCst), 1, "the control: the live app's fires");
    });
}

#[test]
fn a_panic_in_the_first_build_comes_back_from_new() {
    testing::run(|| {
        assert_eq!(fails(|| drop(Headless::new(counter(1)))), "build fails on purpose");
        // nothing stays live
        assert!(Headless::new(Counter::default()).is_ok());
    });
}

#[test]
fn a_panic_in_an_action_comes_back_from_the_act_and_poisons_the_app() {
    testing::run(|| {
        let mut ui = Headless::new(counter(2)).unwrap();
        assert_eq!(fails(|| ui.click("inc")), "an action fails on purpose");
        let later = fails(|| ui.click("inc"));
        assert!(later.contains("the app failed before"), "{later}");
        assert_eq!(ui.state().count, 1, "no action ran again");
        assert_eq!(
            ui.text("count"),
            "Count: 0",
            "reads still answer: no rebuild after the failure"
        );
    });
}

#[test]
fn a_panic_in_a_rebuild_comes_back_from_the_act() {
    testing::run(|| {
        let mut ui = Headless::new(Counter::default()).unwrap();
        ui.state_mut().fault = 0;
        let r = fails(|| ui.state_mut().fault = 1);
        assert_eq!(r, "build fails on purpose");
        let later = fails(|| ui.click("inc"));
        assert!(later.contains("the app failed before"), "{later}");
    });
}

// An input whose every edit writes the state (a rebuild, which holds the next keystroke back until it is made) and a
// build that panics once the state holds its first letter
#[derive(Default)]
struct Typed {
    text: String,
}

impl App for Typed {
    fn build(&self, ui: &mut Ui<Self>) {
        assert!(self.text.is_empty(), "the build fails at the first letter");
        ui.window("Typed", 200, 100).children(|ui| {
            ui.text_input().id("in").on_event(|s, text, _| s.text = text);
        });
    }
}

#[test]
fn a_panic_in_the_rebuild_a_keystroke_asked_ends_the_act_with_the_letters_after_it_held() {
    testing::run(|| {
        let mut ui = Headless::new(Typed::default()).unwrap();
        let r = fails(|| ui.type_text("in", "abc"));
        assert_eq!(r, "the build fails at the first letter");
        let later = fails(|| ui.type_text("in", "d"));
        assert!(later.contains("the app failed before"), "{later}");
    });
}

#[test]
fn a_panic_in_a_timer_block_comes_back_from_the_act_that_ran_it() {
    testing::run(|| {
        let mut ui = Headless::new(counter(3)).unwrap();
        ui.click("inc");
        assert_eq!(
            fails(|| ui.advance(Duration::from_secs(1))),
            "a timer block fails on purpose"
        );
    });
}

#[test]
fn a_build_crymbleui_refuses_is_a_failure_too() {
    testing::run(|| {
        let e = Headless::new(counter(4)).err().expect("refused");
        assert!(matches!(&e, Error::Runtime(m) if m.contains("not a window")), "{e}");
        let mut ui = Headless::new(counter(5)).unwrap();
        let r = fails(|| ui.click("inc"));
        assert_eq!(r, "crymbleui: tab(\"t\") must be used inside a tabs block");
        let later = fails(|| ui.click("inc"));
        assert!(later.contains("the app failed before"), "poisoned: {later}");
        drop(ui);
        // the same build asked by a rebuild in a frame (crymbleui's frame rescues it: the host does not)
        let mut ui = Headless::new(Counter::default()).unwrap();
        let r = fails(|| ui.state_mut().fault = 6);
        assert_eq!(r, "crymbleui: tab(\"t\") must be used inside a tabs block");
    });
}

#[test]
fn a_second_live_app_is_refused() {
    testing::run(|| {
        let mut first = Headless::new(Counter::default()).unwrap();
        let second = Headless::new(Counter::default());
        assert!(
            matches!(&second, Err(Error::Runtime(m)) if m.contains("a headless app is live")),
            "{:?}",
            second.err()
        );
        first.click("inc");
        assert_eq!(first.text("count"), "Count: 1", "the first is untouched");
    });
}

#[test]
fn a_target_that_names_nothing_or_several_is_refused() {
    testing::run(|| {
        let mut ui = Headless::new(Counter::default()).unwrap();
        let r = fails(|| ui.click("nope"));
        assert_eq!(
            r,
            "crymbleui: nope: no widget is \"nope\"; there are Window, VStack, count, inc"
        );
        let r = fails(|| ui.click("Inc"));
        assert_eq!(r, "crymbleui: Inc: no widget is \"Inc\"; near it: inc (shows \"Inc\")");
        let r = fails(|| drop(ui.text("nope")));
        assert!(r.contains("no widget with id \"nope\""), "{r}");
        assert!(!ui.present("nope"));
    });
}

#[test]
fn off_the_gui_thread_every_call_is_a_clean_error() {
    // on a thread of its own, not the tests' GUI thread
    std::thread::spawn(|| {
        assert!(matches!(Headless::new(Counter::default()), Err(Error::NotGuiThread)));
        let r = fails(|| {
            crymbleui::measure_text("x", 0);
        });
        assert!(
            r.starts_with("crymbleui: `measure_text` needs a running app on this thread, and none runs here"),
            "{r}"
        );
        let r = fails(|| Counter::default().quit());
        assert!(
            r.starts_with("crymbleui: `quit` needs a running app on this thread, and none runs here"),
            "{r}"
        );
    })
    .join()
    .unwrap();
}

#[test]
fn a_second_runtime_is_refused_without_starting_one() {
    testing::run(|| {}); // the tests' runtime runs
    let r = crymbleui::run(Counter::default);
    assert!(
        matches!(&r, Err(Error::Runtime(m)) if m.contains("starts once per process")),
        "{r:?}"
    );
}

#[test]
fn a_command_outside_an_action_is_refused_naming_it() {
    testing::run(|| {
        let r = fails(|| Counter::default().quit());
        assert!(r.contains("quit: a command needs a running app"), "{r}");
    });
}

#[test]
fn a_query_outside_every_callback_is_refused_naming_it_and_a_method_answers() {
    testing::run(|| {
        // measure_text answers a custom widget's measure or paint (tests/custom.rs); outside every callback the font it
        // would measure with is no running app's
        let r = fails(|| {
            crymbleui::measure_text("Hello", 0);
        });
        assert!(
            r.contains("measure_text: a query answers a callback while it runs"),
            "{r}"
        );
        let c = crymbleui::BoxConstraints {
            max_width: 50.0,
            max_height: 10.0,
            ..crymbleui::BoxConstraints::default()
        };
        assert_eq!(c.constrain(crymbleui::Size::new(80, 4)), crymbleui::Size::new(50, 4));
    });
}

static NESTED: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
struct Nests;
impl App for Nests {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Nests", 100, 60).children(|ui| {
            ui.button("nest").action(|_| {
                testing::run(|| {
                    NESTED.fetch_add(10, Ordering::SeqCst);
                })
            });
        });
    }
}

#[test]
fn a_run_inside_a_run_or_an_action_runs_there_and_then() {
    testing::run(|| {
        // a helper the body calls that runs its work itself (it is a test's body elsewhere)
        testing::run(|| {
            NESTED.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(NESTED.load(Ordering::SeqCst), 1, "ran before the caller went on");
        assert_eq!(
            fails(|| testing::run(|| panic!("the inner body fails"))),
            "the inner body fails"
        );
        let mut ui = Headless::new(Nests).unwrap();
        ui.click("nest");
        assert_eq!(NESTED.load(Ordering::SeqCst), 11, "inside an action");
    });
}

// THE REBUILD RULE: an action (or a command block) rebuilds the app only when it took the state mutably
#[derive(Default)]
struct Rebuilds {
    n: i32,
    seen: i32,
}

fn reset(s: &mut Rebuilds) {
    s.seen = 0;
}

impl App for Rebuilds {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Rebuilds", 200, 300).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(format!("n {}", self.n)).id("n");
                ui.button("read").id("read").action(|s| assert!(s.n >= 0));
                ui.button("equal").id("equal").action(|s| s.n = 0);
                ui.button("on").id("on").action(|s| reset(&mut *s));
                ui.button("later").id("later").action(|s| {
                    s.after(Duration::from_millis(10), |s| assert!(s.n >= 0));
                    s.after(Duration::from_millis(20), |s| s.n += 1);
                });
            });
        });
    }
}

#[test]
fn an_action_rebuilds_only_when_it_took_the_state_mutably() {
    testing::run(|| {
        let mut ui = Headless::new(Rebuilds::default()).unwrap();
        let builds = |ui: &Headless<Rebuilds>| ui.counters().builds;
        let b0 = builds(&ui);
        ui.click("read");
        assert_eq!(builds(&ui), b0, "a read: no rebuild");
        ui.click("equal");
        assert_eq!(
            builds(&ui),
            b0 + 1,
            "a write of an equal value rebuilds, as a Crystal setter does"
        );
        ui.click("on");
        assert_eq!(builds(&ui), b0 + 2, "`&mut *s` passed on is a write");
        ui.click("later");
        assert_eq!(builds(&ui), b0 + 2, "commands (`after`) are no write");
        ui.advance(Duration::from_millis(15));
        assert_eq!(builds(&ui), b0 + 2, "a command block that reads: no rebuild");
        ui.advance(Duration::from_millis(10));
        assert_eq!(builds(&ui), b0 + 3, "one that writes rebuilds");
        assert_eq!(ui.text("n"), "n 1");
        assert_eq!(ui.counters().actions, 6, "every action and block ran");
    });
}
