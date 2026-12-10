// Handles through the real library, headless (public API only): a build's `.handle()` writes after its root, `find` names
// the live tree's widget of a class, a write through it takes effect without a rebuild (it shows with the next
// frame) and a read answers it; after a rebuild
// the old handle answers false and None and a new find answers the new instance; `find` in `build` answers the last
// build's widget (none in the first). A build's own handle writes from a later action; a handle reaches its own app
// only, inside its callbacks. A build that panics leaves no write behind for the next app. With repeating timers: a
// tick that writes through a handle (stress_panel_demo's shape), a handle held across ticks and a rebuild, a Timer and a
// Handle of an ended app in the next, and the app's end with a live timer whose block holds a handle.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::widget::{Button, Image, Text, Widget, Window, WindowPanel};
use crymbleui::{App, Color, Commands, Grid, Handle, ImageSource, State, Timer, Ui};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

#[derive(Default)]
struct Lab {
    label: String,
    builds: Cell<u32>,
    found: Cell<Option<Handle<Button>>>,
    log: RefCell<Vec<String>>,
}

impl Lab {
    fn log(&self, s: String) {
        self.log.borrow_mut().push(s)
    }
}

impl App for Lab {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        // the last build's widget, as Crystal's `find` answers in `build`
        self.log(format!(
            "build {}: found {}",
            self.builds.get(),
            self.find::<Text>("t").is_some()
        ));
        ui.window("Lab", 300, 400).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button(self.label.as_str()).id("b").action(|_| {});
                ui.text("t").id("t");
                ui.button("w").id("w").action(|_| {}).handle().set_text("by its handle");
                ui.button("find").id("find").action(|s| {
                    s.found.set(s.find::<Button>("b"));
                    s.log(format!(
                        "find b {}, t as Button {}, t as Widget {}, nope {}",
                        s.found.get().is_some(),
                        s.find::<Button>("t").is_some(),
                        s.find::<Widget>("t").is_some(),
                        s.find::<Widget>("nope").is_some()
                    ));
                });
                ui.button("write").id("write").action(|s| {
                    let h = s.found.get().expect("found first");
                    let wrote = h.set_text("Set");
                    s.log(format!(
                        "write {wrote}, reads {:?}, enabled {:?}",
                        h.text(),
                        h.enabled()
                    ));
                });
                ui.button("rebuild")
                    .id("rebuild")
                    .action(|s| s.label = "Rebuilt".into());
            });
        });
    }
}

#[test]
fn a_handle_writes_without_a_rebuild_and_names_its_instance_only() {
    testing::run(|| {
        let mut ui = Headless::new(Lab {
            label: "B".into(),
            ..Lab::default()
        })
        .unwrap();
        assert_eq!(ui.text("w"), "by its handle", "a build's write through its own handle");
        ui.click("find");
        ui.click("write");
        assert_eq!(ui.text("b"), "Set", "written into the live widget");
        let builds = ui.state().builds.get();
        ui.click("rebuild");
        assert_eq!(ui.text("b"), "Rebuilt");
        ui.click("write"); // the old handle: its build is no longer the live one
        assert_eq!(ui.text("b"), "Rebuilt", "nothing written through a stale handle");
        ui.click("find");
        ui.click("write");
        assert_eq!(ui.text("b"), "Set");
        let s = ui.state();
        assert_eq!(s.builds.get(), builds + 1, "no write rebuilt");
        let log = s.log.borrow();
        let log: Vec<&str> = log
            .iter()
            .map(String::as_str)
            .filter(|l| !l.starts_with("build "))
            .collect();
        assert_eq!(
            log,
            [
                "find b true, t as Button false, t as Widget true, nope false",
                "write true, reads Some(\"Set\"), enabled Some(true)",
                "write false, reads None, enabled None",
                "find b true, t as Button false, t as Widget true, nope false",
                "write true, reads Some(\"Set\"), enabled Some(true)",
            ]
        );
        assert!(s.log.borrow()[0].ends_with("found false"), "{:?}", s.log.borrow());
        assert!(
            s.log
                .borrow()
                .iter()
                .filter(|l| l.starts_with("build "))
                .skip(1)
                .all(|l| l.ends_with("found true"))
        );
    });
}

// A build's own handle (`.handle()`), kept and written from a later action: Rust's count of the builds is the host's
#[derive(Default)]
struct Kept {
    label: String,
    first: Cell<Option<Handle<Button>>>,
    kept: Cell<Option<Handle<Button>>>,
    wrote: RefCell<Vec<bool>>,
}

impl App for Kept {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("K", 200, 160).children(|ui| {
            ui.vstack().children(|ui| {
                let b = ui.button(self.label.as_str()).id("b").action(|_| {}).handle();
                self.kept.set(Some(b));
                if self.first.get().is_none() {
                    self.first.set(Some(b));
                }
                ui.button("go").id("go").action(|s| {
                    let mut w = s.wrote.borrow_mut();
                    w.push(s.kept.get().unwrap().set_text("later"));
                    w.push(s.first.get().unwrap().set_enabled(false));
                });
                ui.button("rebuild")
                    .id("rebuild")
                    .action(|s| s.label = "Rebuilt".into());
            });
        });
    }
}

#[test]
fn a_builds_own_handle_writes_from_a_later_action_until_the_next_build() {
    testing::run(|| {
        let mut ui = Headless::new(Kept::default()).unwrap();
        ui.click("rebuild"); // the first handle is now of an older build
        ui.click("go");
        assert_eq!(ui.text("b"), "later", "the live build's handle wrote");
        assert_eq!(*ui.state().wrote.borrow(), [true, false], "the first build's did not");
        ui.click("rebuild");
        assert_eq!(ui.text("b"), "Rebuilt");
        ui.click("go");
        assert_eq!(ui.text("b"), "later");
        assert_eq!(*ui.state().wrote.borrow(), [true, false, true, false]);
    });
}

// A handle of one app used by the next app of the process, after its app ended, and outside every callback: false and
// None, nothing written, no panic, the app not poisoned
thread_local!(static OTHER: Cell<Option<Handle<Text>>> = const { Cell::new(None) });

#[derive(Default)]
struct Two {
    label: &'static str,
    log: RefCell<Vec<String>>,
}

impl App for Two {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("T", 200, 120).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(self.label).id("t");
                ui.button("go").id("go").action(|s| {
                    let mine = s.find::<Text>("t").expect("its own text"); // its table's first place, as the other's
                    match OTHER.with(Cell::get) {
                        None => OTHER.with(|o| o.set(Some(mine))),
                        Some(h) => {
                            let line = format!("{} {:?} {}", h.set_text("from the other app"), h.text(), h == mine);
                            s.log.borrow_mut().push(line);
                        }
                    }
                });
            });
        });
    }
}

#[test]
fn a_handle_reaches_its_own_app_only() {
    testing::run(|| {
        {
            let mut a = Headless::new(Two {
                label: "first",
                ..Two::default()
            })
            .unwrap();
            a.click("go");
            let h = OTHER.with(Cell::get).unwrap();
            // the app runs, but no callback of it: nothing reaches crymbleui
            assert_eq!((h.set_text("outside"), h.text()), (false, None));
            assert!(a.state().find::<Text>("t").is_none());
            assert_eq!(a.text("t"), "first");
        }
        let h = OTHER.with(Cell::get).unwrap();
        assert_eq!((h.set_text("ended"), h.text()), (false, None), "its app ended");
        let mut b = Headless::new(Two {
            label: "second",
            ..Two::default()
        })
        .unwrap();
        b.click("go");
        b.click("go");
        assert_eq!(b.text("t"), "second", "the other app's handle wrote nothing");
        assert_eq!(*b.state().log.borrow(), ["false None false", "false None false"]);
    });
}

// tutorial-23's shape: `b = button(..)`, `b.enabled = false` right after it, more below - the write shows in the build's
// first frame
struct Disabled(bool);

impl App for Disabled {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("D", 200, 120).children(|ui| {
            ui.vstack().children(|ui| {
                let b = ui.button("Disabled").id("b").action(|_| {}).handle();
                if self.0 {
                    b.set_enabled(false);
                }
                ui.text("below").id("t");
                ui.button("ask").id("ask").action(|s| {
                    let b = s.find::<Button>("b").unwrap();
                    assert_eq!(b.enabled(), Some(!s.0));
                });
            });
        });
    }
}

#[test]
fn a_builds_own_write_shows_in_its_first_frame() {
    testing::run(|| {
        let plain = Headless::new(Disabled(false)).unwrap().pixels();
        let mut ui = Headless::new(Disabled(true)).unwrap();
        assert_ne!(ui.pixels(), plain, "the first frame shows the button disabled");
        ui.click("ask");
    });
}

// A build that panics after a write through its own handle
struct Panics;

impl App for Panics {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("P", 200, 100).children(|ui| {
            ui.text("kept").handle().set_text("leaked");
            panic!("a build panics after a write");
        });
    }
}

// An app without handles: a write left behind would name a place its build has not
struct Bare;

impl App for Bare {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("B", 200, 100).children(|ui| {
            ui.text("bare").id("t");
        });
    }
}

#[test]
fn a_panicking_builds_writes_reach_no_later_app() {
    testing::run(|| {
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Headless::new(Panics).is_ok()));
        assert!(panicked.is_err(), "the build panicked");
        let ui = Headless::new(Bare).expect("the next app starts");
        assert_eq!(ui.text("t"), "bare");
    });
}

// A timer whose block writes through handles (stress_panel_demo's shape: `every` + `find` + a setter): `found` finds
// its text at every tick, `held` writes through the handle it found at its first tick; `label` is what the build
// writes, `wrote` what each held write answered
#[derive(Default)]
struct Ticker {
    held: bool,
    label: String,
    builds: Cell<u32>,
    ticks: Cell<u32>,
    kept: Cell<Option<Handle<Text>>>,
    wrote: RefCell<Vec<bool>>,
    timer: Option<Timer>,
}

impl App for Ticker {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        ui.window("Ticker", 240, 120).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(self.label.as_str()).id("t");
                ui.button("rebuild")
                    .id("rebuild")
                    .action(|s| s.label = "rebuilt".into());
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        s.timer = Some(s.every(Duration::from_millis(400), |s| {
            let n = s.ticks.get() + 1;
            s.ticks.set(n);
            if s.held {
                let h = s.kept.get().unwrap_or_else(|| s.find::<Text>("t").expect("its text"));
                s.kept.set(Some(h));
                let wrote = h.set_text(format!("held {n}"));
                s.wrote.borrow_mut().push(wrote);
            } else {
                s.find::<Text>("t").expect("its text").set_text(format!("tick {n}"));
            }
        }));
    }
}

// (a) the tick's write shows in the next frame, without a rebuild: the frame is the one an app that BUILT that text shows
#[test]
fn a_tick_that_writes_through_a_handle_shows_in_the_next_frame_without_a_rebuild() {
    testing::run(|| {
        let built = Headless::new(Ticker {
            label: "tick 1".into(),
            ..Ticker::default()
        })
        .unwrap()
        .pixels();
        let mut ui = Headless::new(Ticker {
            label: "start".into(),
            ..Ticker::default()
        })
        .unwrap();
        let before = ui.pixels();
        let builds = ui.state().builds.get();
        ui.advance(Duration::from_millis(400));
        assert_eq!(ui.text("t"), "tick 1");
        assert_eq!(
            (ui.state().ticks.get(), ui.state().builds.get()),
            (1, builds),
            "one tick, no rebuild"
        );
        let after = ui.pixels();
        assert_ne!(after, before, "the frame changed");
        assert!(after == built, "the frame is the one of a build that wrote \"tick 1\"");
        ui.advance(Duration::from_millis(400));
        assert_eq!(ui.text("t"), "tick 2");
        assert_eq!(ui.state().builds.get(), builds);
    });
}

// (b) a handle held across ticks writes while no rebuild happens; after one it writes nothing (its widget left the live
// tree), and the rebuilt widget keeps what the build wrote
#[test]
fn a_handle_held_across_ticks_stays_valid_until_a_rebuild() {
    testing::run(|| {
        let mut ui = Headless::new(Ticker {
            held: true,
            label: "start".into(),
            ..Ticker::default()
        })
        .unwrap();
        let builds = ui.state().builds.get();
        ui.advance(Duration::from_millis(400));
        ui.advance(Duration::from_millis(400));
        assert_eq!(ui.text("t"), "held 2");
        ui.click("rebuild");
        assert_eq!(ui.text("t"), "rebuilt");
        ui.advance(Duration::from_millis(400));
        assert_eq!(ui.text("t"), "rebuilt", "the stale handle wrote nothing");
        let s = ui.state();
        assert_eq!(*s.wrote.borrow(), [true, true, false]);
        assert_eq!(s.builds.get(), builds + 1, "only the click rebuilt");
    });
}

// (c) A Timer and a Handle of an ended app, used in the next app's action: the timer stops nothing (the live app's runs
// on), the handle writes nothing and reads None (the live app's text, at the same place of its table, unchanged)
thread_local!(static ENDED: RefCell<Option<(Timer, Handle<Text>)>> = const { RefCell::new(None) });

#[derive(Default)]
struct Next {
    ticks: Cell<u32>,
    answers: RefCell<Vec<String>>,
}

impl App for Next {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Next", 200, 120).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text("mine").id("t");
                ui.button("old").id("old").action(|s| {
                    let (t, h) = ENDED.with(|e| e.borrow_mut().take()).expect("the ended app's");
                    t.cancel();
                    let line = format!("{} {:?}", h.set_text("from the ended app"), h.text());
                    s.answers.borrow_mut().push(line);
                });
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        // its timer and its text are the first of its app, as the ended app's were
        let t = s.every(Duration::from_millis(400), |s| s.ticks.set(s.ticks.get() + 1));
        let h = s.find::<Text>("t").expect("its text");
        ENDED.with(|e| {
            let mut e = e.borrow_mut();
            if e.is_none() {
                *e = Some((t, h));
            }
        });
    }
}

#[test]
fn a_timer_and_a_handle_of_an_ended_app_answer_nothing_in_the_next() {
    testing::run(|| {
        let mut gone = Headless::new(Next::default()).unwrap();
        gone.advance(Duration::from_millis(400));
        assert_eq!(gone.state().ticks.get(), 1);
        drop(gone);
        let mut ui = Headless::new(Next::default()).unwrap();
        ui.advance(Duration::from_millis(400));
        ui.click("old");
        ui.advance(Duration::from_millis(400));
        assert_eq!(ui.text("t"), "mine", "the ended app's handle wrote nothing");
        let s = ui.state();
        assert_eq!(*s.answers.borrow(), ["false None"]);
        assert_eq!(s.ticks.get(), 2, "the ended app's timer stopped nothing here");
    });
}

// (d) The app ends while a timer runs whose block holds a handle, and a guard in the block writes through that handle
// when it drops: the block is dropped once, with the app; the write there answers false (no callback of the app runs);
// nothing panics; the handle answers nothing afterwards and the next app runs
struct Writes {
    h: Handle<Text>,
    dropped: Rc<RefCell<Vec<bool>>>,
}

impl Drop for Writes {
    fn drop(&mut self) {
        self.dropped.borrow_mut().push(self.h.set_text("from the drop"));
    }
}

#[derive(Default)]
struct Holds {
    dropped: Rc<RefCell<Vec<bool>>>,
    out: Cell<Option<Handle<Text>>>,
    ticks: Cell<u32>,
}

impl App for Holds {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Holds", 200, 120).children(|ui| {
            ui.text("t").id("t");
        });
    }

    fn start(s: &mut State<'_, Self>) {
        let h = s.find::<Text>("t").expect("its text");
        s.out.set(Some(h));
        let w = Writes {
            h,
            dropped: s.dropped.clone(),
        };
        // never cancelled: it runs until the app ends
        let _ = s.every(Duration::from_millis(400), move |s| {
            let w = &w; // the whole guard, not its field alone
            s.ticks.set(s.ticks.get() + 1);
            w.h.set_text(format!("tick {}", s.ticks.get()));
        });
    }
}

#[test]
fn the_apps_end_with_a_live_timer_whose_block_holds_a_handle() {
    testing::run(|| {
        let mut ui = Headless::new(Holds::default()).unwrap();
        ui.advance(Duration::from_millis(400));
        assert_eq!(ui.text("t"), "tick 1");
        let dropped = ui.state().dropped.clone();
        let h = ui.state().out.get().unwrap();
        assert!(dropped.borrow().is_empty(), "the block lives with its timer");
        drop(ui);
        assert_eq!(
            *dropped.borrow(),
            [false],
            "dropped once, with the app; its write there wrote nothing"
        );
        assert_eq!((h.set_text("after"), h.text()), (false, None));
        let mut next = Headless::new(Holds::default()).unwrap();
        next.advance(Duration::from_millis(400));
        assert_eq!(next.text("t"), "tick 1", "the next app's own timer and handle");
        assert_eq!(*dropped.borrow(), [false], "the ended app's block ran no more");
    });
}

// ---- the live-tree read: `root()` and `find_all::<C>()` ----

#[derive(Default)]
struct Panels {
    label: String,
    builds: Cell<u32>,
    held: Cell<Option<Handle<Widget>>>,
    log: RefCell<Vec<String>>,
}

impl Panels {
    fn log(&self, s: String) {
        self.log.borrow_mut().push(s)
    }

    // panels_demo's count, read in `build`: the previous build's tree (none in the first)
    fn open(&self) -> Option<usize> {
        let r = self.root()?;
        Some(
            r.find_all::<WindowPanel>()
                .iter()
                .filter(|p| p.closed() == Some(false))
                .count(),
        )
    }
}

impl App for Panels {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        self.log(format!("build {}: open {:?}", self.builds.get(), self.open()));
        ui.window("Panels", 400, 300).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(self.label.as_str()).id("t");
                ui.button("look").id("look").action(|s| {
                    let r = s.root().expect("a live tree");
                    let texts: Vec<String> = r.find_all::<Text>().iter().filter_map(|t| t.text()).collect();
                    let all = r.find_all::<Widget>();
                    s.log(format!(
                        "look: texts {texts:?}, the root first {}, the same places again {}, a text's own {}",
                        all.first() == Some(&r),
                        r.find_all::<Widget>() == all && s.root() == Some(r),
                        s.find::<Text>("t").map(|t| t.find_all::<Text>() == [t]) == Some(true)
                    ));
                    s.held.set(Some(r));
                });
                ui.button("stale").id("stale").action(|s| {
                    let r = s.held.get().expect("looked first");
                    s.log(format!(
                        "stale: {} widgets, enabled {:?}",
                        r.find_all::<Widget>().len(),
                        r.enabled()
                    ));
                });
                ui.button("rebuild")
                    .id("rebuild")
                    .action(|s| s.label = "rebuilt".into());
            });
            ui.window_panel("A", 10.0, 150.0, 150.0, 100.0).id("a").children(|ui| {
                ui.text("in a");
            });
            ui.window_panel("B", 200.0, 150.0, 150.0, 100.0).id("b").children(|ui| {
                ui.text("in b");
            });
        });
    }
}

// `root()` and `find_all` answer the live tree: in `build` the last build's (none in the first), so a panel closed
// by its close button reads `closed()` true there; from an action the tree shown, the receiver first, each widget at
// its one place; a root held past a rebuild answers no widgets
#[test]
fn root_and_find_all_read_the_live_tree_in_build_the_last_builds() {
    testing::run(|| {
        let mut ui = Headless::new(Panels {
            label: "t".into(),
            ..Panels::default()
        })
        .unwrap();
        assert_eq!(ui.state().root(), None, "outside a callback of its app: none, no call");
        ui.click("look");
        ui.close_panel("a");
        assert_eq!(ui.text("t"), "t");
        ui.click("stale");
        ui.click("rebuild");
        let s = ui.state();
        assert_eq!(
            *s.log.borrow(),
            [
                "build 1: open None",
                "build 2: open Some(2)",
                "look: texts [\"t\", \"in a\", \"in b\"], the root first true, the same places again true, a text's own true",
                "build 3: open Some(1)",
                "stale: 0 widgets, enabled None",
                "build 4: open Some(1)",
            ]
        );
    });
}

// The window's close (no on_closed: the app quits, counted in the tree) and a panel's close button
#[test]
fn close_is_the_windows_close_and_close_panel_a_panels_close_button() {
    testing::run(|| {
        let mut ui = Headless::new(Panels::default()).unwrap();
        ui.close_panel("b");
        assert_eq!(ui.state().builds.get(), 3, "the close asked for a rebuild");
        assert!(ui.tree().starts_with("window 400x300 \"Panels\" quits 0\n"));
        ui.close();
        assert!(
            ui.tree().starts_with("window 400x300 \"Panels\" quits 1\n"),
            "{}",
            ui.tree()
        );
        let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.close_panel("t")));
        let m = refused
            .err()
            .and_then(|p| p.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        assert!(m.contains("close t: a Text, not a window panel"), "{m}");
    });
}

// A panel's close names its panel: an empty or unknown target is refused by name - never the window's close
#[test]
fn close_panel_without_a_panel_is_refused_not_the_windows_close() {
    testing::run(|| {
        let mut ui = Headless::new(Panels::default()).unwrap();
        for (target, why) in [("", "target \"\": no key"), ("nope", "no widget is \"nope\"")] {
            let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.close_panel(target)));
            let m = refused
                .err()
                .and_then(|p| p.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            assert!(m.contains(why), "close_panel({target:?}): {m:?}");
        }
        assert!(
            ui.tree().starts_with("window 400x300 \"Panels\" quits 0\n"),
            "{}",
            ui.tree()
        );
    });
}

// 1,000 handles find_all answered, held across later find_alls (each of them adding new widgets to the live table,
// so it sweeps) and clicks: every one stays valid and reaches ITS widget, at the place it had
#[derive(Default)]
struct Thousand {
    held: RefCell<Vec<Handle<Text>>>,
    log: RefCell<Vec<String>>,
}

impl App for Thousand {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Thousand", 300, 200).children(|ui| {
            ui.button("go").id("go").action(|s| {
                let r = s.root().expect("a live tree");
                if s.held.borrow().is_empty() {
                    *s.held.borrow_mut() = r.find_all::<Text>();
                }
                for _ in 0..5 {
                    let _ = r.find_all::<Widget>();
                }
                let held = s.held.borrow();
                let own = held
                    .iter()
                    .enumerate()
                    .all(|(i, t)| t.text().as_deref() == Some(format!("x{i}").as_str()));
                let same = *held == r.find_all::<Text>();
                s.log.borrow_mut().push(format!(
                    "held {}, the same places {same}, each its own text {own}",
                    held.len()
                ));
            });
            ui.vstack().children(|ui| {
                for i in 0..1000 {
                    ui.text(format!("x{i}"));
                }
            });
        });
    }
}

#[test]
fn a_thousand_held_handles_survive_the_tables_sweeps() {
    testing::run(|| {
        let mut ui = Headless::new(Thousand::default()).unwrap();
        for _ in 0..4 {
            ui.click("go");
        }
        assert_eq!(
            *ui.state().log.borrow(),
            vec!["held 1000, the same places true, each its own text true"; 4]
        );
    });
}

// A timer's tick reads the whole tree, 10,000 times without a rebuild: each widget answers its one place every time
// (the live table does not grow), and a handle of the first tick still writes at the last
#[derive(Default)]
struct Walker {
    first: RefCell<Vec<Handle<Widget>>>,
    last: RefCell<Vec<Handle<Widget>>>,
    ticks: Cell<u32>,
    builds: Cell<u32>,
}

impl App for Walker {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        ui.window("Walker", 240, 160).children(|ui| {
            ui.vstack().children(|ui| {
                for i in 0..8 {
                    ui.text(format!("t{i}")).id(format!("t{i}"));
                }
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        let _ = s.every(Duration::from_millis(10), |s| {
            s.ticks.set(s.ticks.get() + 1);
            let all = s.root().expect("a live tree").find_all::<Widget>();
            if s.first.borrow().is_empty() {
                *s.first.borrow_mut() = all;
            } else {
                *s.last.borrow_mut() = all;
            }
        });
    }
}

#[test]
fn ten_thousand_ticks_of_find_all_answer_the_same_places() {
    testing::run(|| {
        let mut ui = Headless::new(Walker::default()).unwrap();
        let builds = ui.state().builds.get();
        for _ in 0..10_000 {
            ui.advance(Duration::from_millis(10));
        }
        let s = ui.state();
        assert_eq!((s.ticks.get(), s.builds.get()), (10_000, builds));
        assert_eq!(s.first.borrow().len(), 10, "the window, the vstack, 8 texts");
        assert!(
            *s.first.borrow() == *s.last.borrow(),
            "the same places at the last tick"
        );
        // `Handle<Widget>(build 2, #9)`: its place in the live table
        let places: Vec<u32> = s
            .last
            .borrow()
            .iter()
            .map(|h| {
                let d = format!("{h:?}");
                d[d.rfind('#').unwrap() + 1..d.len() - 1].parse().unwrap()
            })
            .collect();
        assert_eq!(places, (0..10).collect::<Vec<u32>>(), "ten places, the first ten");
    });
}

// Cells a matrix let go, within the live generation (no rebuild): the handles find_all answered for them write
// nothing and read None; found again, the new cells answer
struct Rows;

impl Grid<Celled> for Rows {
    fn row_count(&self) -> usize {
        1000
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Celled>) {
        ui.text(format!("{row}.{col}"));
    }
}

#[derive(Default)]
struct Celled {
    rows: Option<Rows>,
    builds: Cell<u32>,
    kept: RefCell<Vec<Handle<Text>>>,
    log: RefCell<Vec<String>>,
}

impl App for Celled {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        ui.window("Celled", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("look").id("look").action(|s| {
                    let old = s.kept.take();
                    let wrote = old.iter().filter(|t| t.set_text("x")).count();
                    let read = old.iter().filter(|t| t.text().is_some()).count();
                    let cells = s.root().expect("a live tree").find_all::<Text>();
                    let first = cells.first().and_then(|t| t.text());
                    s.log.borrow_mut().push(format!(
                        "kept {} wrote {wrote} read {read}; found {} first {first:?}",
                        old.len(),
                        !cells.is_empty()
                    ));
                    *s.kept.borrow_mut() = cells;
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| s.rows.as_ref().unwrap()).id("m");
                });
            });
        });
    }
}

#[test]
fn a_cell_the_matrix_let_go_answers_nothing_within_the_live_build() {
    testing::run(|| {
        let mut ui = Headless::new(Celled {
            rows: Some(Rows),
            ..Celled::default()
        })
        .unwrap();
        let builds = ui.state().builds.get();
        ui.click("look");
        ui.click("look"); // nothing moved: the same cells, written
        ui.wheel("m", -500.0); // scrolled: the cells shown before let go
        ui.click("look");
        let s = ui.state();
        assert_eq!(s.builds.get(), builds, "no rebuild");
        let log = s.log.borrow();
        // the cells the first look found: as many as the second found, all written
        let n: usize = log[1]["kept ".len()..log[1].find(" wrote").unwrap()].parse().unwrap();
        assert!(n > 5, "{log:?}");
        assert_eq!(log[0], "kept 0 wrote 0 read 0; found true first Some(\"0.0\")");
        assert_eq!(
            log[1],
            format!("kept {n} wrote {n} read {n}; found true first Some(\"x\")")
        );
        assert!(
            log[2].starts_with(&format!("kept {n} wrote 0 read 0; found true first Some(")),
            "{log:?}"
        );
        assert!(
            !log[2].ends_with("Some(\"x\")") && !log[2].ends_with("Some(\"0.0\")"),
            "{log:?}"
        );
    });
}

// A visual property written through a handle shows with the next frame, without a rebuild, as a Crystal app's write of
// the same setter: a window panel's `closeable` (the close button goes), an image's `source` and `tint` (the image
// drawn again, with the new key and tint: the image log), the window's `title`. Written from a timer, so that nothing
// else of the app asks for a repaint: a write that asked for none would show nothing until something else repaints
// (the image log empty, the close button drawn) - as crymbleui's plain setters did before it made these reactive. The
// title cannot tell here: headless every act ends in a frame, and crymbleui applies the title at a frame's tail (the
// tree reads the window's title), so a title that asked for no frame shows too; a real window idles without one.
struct Visual {
    // what the next build gives; the timer writes the live widgets and these alike
    closeable: Cell<bool>,
    title: Cell<&'static str>,
    key: Cell<&'static str>,
    tint: Cell<Color>,
    write: bool,
}

impl Visual {
    fn new(closeable: bool, write: bool) -> Self {
        Visual {
            closeable: Cell::new(closeable),
            title: Cell::new("Visual"),
            key: Cell::new("a.png"),
            tint: Cell::new(Color::WHITE),
            write,
        }
    }
}

impl App for Visual {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window(self.title.get(), 300, 300).id("win").children(|ui| {
            ui.vstack().children(|ui| {
                // no state taken mutably: no rebuild
                ui.button("w").id("w").action(|s| {
                    if !s.write {
                        return;
                    }
                    s.after(Duration::from_secs(1), |s| {
                        s.closeable.set(false);
                        s.title.set("Written");
                        s.key.set("b.png");
                        s.tint.set(Color::new(255, 0, 0));
                        let p = s.find::<WindowPanel>("p").unwrap();
                        assert!(p.set_closeable(false) && p.closeable() == Some(false));
                        assert!(s.find::<Window>("win").unwrap().set_title("Written"));
                        let image = s.find::<Image>("img").unwrap();
                        assert!(image.set_source(ImageSource::new("b.png", None::<&[u8]>)));
                        assert!(image.set_tint(Color::new(255, 0, 0)));
                    });
                });
                ui.image(&ImageSource::new(self.key.get(), None::<&[u8]>))
                    .id("img")
                    .width(16.0)
                    .height(16.0)
                    .tint(self.tint.get());
            });
            ui.window_panel("Panel", 10.0, 120.0, 200.0, 120.0)
                .id("p")
                .closeable(self.closeable.get())
                .children(|ui| {
                    ui.text("t");
                });
        });
    }
}

#[test]
fn a_visual_property_written_through_a_handle_shows_with_the_next_frame_without_a_rebuild() {
    testing::run(|| {
        // clicked, the timer's second passed, the logs emptied: the click's own marks (focus, hover) alike in every arm
        let played = |closeable: bool, write: bool| {
            let mut ui = Headless::new(Visual::new(closeable, write)).unwrap();
            ui.click("w");
            drop(ui.image_log());
            let builds = ui.counters().builds;
            ui.advance(Duration::from_secs(1));
            assert_eq!(
                ui.counters().builds,
                builds,
                "the timer took no state mutably: no rebuild"
            );
            ui
        };
        let shown = played(true, false).pixels();
        let not_shown = played(false, false).pixels();
        assert!(shown != not_shown, "a closeable panel draws its close button");
        let mut ui = played(true, true);
        assert!(ui.pixels() == not_shown, "the close button is gone with the next frame");
        let title = |ui: &Headless<Visual>| ui.tree().lines().next().unwrap().to_string();
        assert_eq!(
            title(&ui),
            "window 300x300 \"Written\" quits 0",
            "the window shows the new title"
        );
        let red = Color::new(255, 0, 0);
        let drawn = ui.image_log();
        assert!(
            drawn.len() == 1 && drawn[0].0 == "b.png" && drawn[0].2 == red,
            "the image drawn again, with its new source and tint: {drawn:?}"
        );
        // a rebuild shows the same: the build gives what the timer wrote
        drop(ui.state_mut());
        assert!(ui.pixels() == not_shown, "a rebuild shows the write");
        assert_eq!(title(&ui), "window 300x300 \"Written\" quits 0");
        let drawn = ui.image_log();
        assert!(drawn.iter().all(|d| d.0 == "b.png" && d.2 == red), "{drawn:?}");
        drop(ui);
        // the arm without the write: the timer never ran, the window shows its first title, no image drawn again
        let mut ui = played(true, false);
        assert_eq!(title(&ui), "window 300x300 \"Visual\" quits 0");
        assert!(ui.image_log().is_empty(), "nothing drew the image again");
    });
}
