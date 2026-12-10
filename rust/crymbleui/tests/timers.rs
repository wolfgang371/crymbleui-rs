// Repeating timers and the clock an app reads, through the real library, headless (public API only): `every` from the
// start, an action and the build, `Timer::cancel` from an action, from another timer's block in the same pass and from
// its own block, a timer across rebuilds, after a quit and after the drop - each closure counted when it drops: none
// leaked, none dropped while it runs -; a Timer of an ended app, one cancelled where no callback runs, the first
// build's; a tick that starts a timer, a tick that panics; and `local_time`, the held local wall time crymbleui's
// clock moves.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, Commands, State, Timer, Ui};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

// Counts its drops: a closure that captures one drops it with itself
struct Dropped(Rc<Cell<u32>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

// The drop counts of the closures, by name
type Drops = Rc<RefCell<Vec<(&'static str, Rc<Cell<u32>>)>>>;

#[derive(Default)]
struct Ticks {
    // what ran, in order ("a", "b", "self-start", "self-end", "build")
    log: Vec<String>,
    // the timers the app keeps to cancel
    a: Option<Timer>,
    b: Option<Timer>,
    // a timer the build starts once (`self.every` in `build`): a Cell, the build has `&self`
    built: Cell<Option<Timer>>,
    // what the start asks for: 1 one timer, 2 two (a cancels b in its block), 3 one that cancels itself, 4 one whose
    // first run starts another ("inner"), 5 one whose second run panics
    start: u8,
    // the build starts a timer (once: it keeps it)
    in_build: bool,
    // drops of the closures, by name
    drops: Drops,
    // a rebuild's text
    n: i32,
}

impl Ticks {
    // A guard named `name` that the closure capturing it drops with itself
    fn guard(&self, name: &'static str) -> Dropped {
        let c = Rc::new(Cell::new(0));
        self.drops.borrow_mut().push((name, c.clone()));
        Dropped(c)
    }
}

fn drops(ui: &Headless<Ticks>, name: &str) -> u32 {
    let d = ui.state().drops.clone();
    d.borrow()
        .iter()
        .filter(|(n, _)| *n == name)
        .map(|(_, c)| c.get())
        .sum()
}

fn log(ui: &Headless<Ticks>) -> Vec<String> {
    ui.state().log.clone()
}

impl App for Ticks {
    fn build(&self, ui: &mut Ui<Self>) {
        if self.in_build {
            let t = self.built.take().unwrap_or_else(|| {
                let g = self.guard("built");
                self.every(Duration::from_millis(400), move |s| {
                    let _g = &g;
                    s.log.push("build".into());
                })
            });
            self.built.set(Some(t));
        }
        ui.window("Ticks", 300, 240).children(|ui| {
            ui.text(format!("n {} log {}", self.n, self.log.len())).id("n");
            ui.button("write").action(|s| s.n += 1);
            ui.button("arm").action(|s| s.in_build = true);
            ui.button("stop a").action(|s| {
                if let Some(t) = s.a.take() {
                    t.cancel();
                }
            });
            ui.button("stop built").action(|s| {
                s.in_build = false; // and start no other
                if let Some(t) = s.built.take() {
                    t.cancel();
                }
            });
            ui.button("stop kept").action(|_| {
                if let Some(t) = KEPT.with(|k| k.borrow_mut().take()) {
                    t.cancel();
                }
            });
            ui.button("quit").action(|s| s.quit());
        });
    }

    fn start(s: &mut State<'_, Self>) {
        match s.start {
            1 => {
                let g = s.guard("a");
                s.a = Some(s.every(Duration::from_millis(400), move |s| {
                    let _g = &g;
                    s.log.push("a".into());
                }));
            }
            2 => {
                let g = s.guard("a");
                s.a = Some(s.every(Duration::from_millis(400), move |s| {
                    let _g = &g;
                    s.log.push("a".into());
                    if let Some(t) = s.b.take() {
                        t.cancel();
                    }
                }));
                let g = s.guard("b");
                s.b = Some(s.every(Duration::from_millis(400), move |s| {
                    let _g = &g;
                    s.log.push("b".into());
                }));
            }
            3 => {
                let g = s.guard("self");
                let seen = s.drops.clone();
                s.a = Some(s.every(Duration::from_millis(400), move |s| {
                    let _g = &g;
                    s.log.push("self-start".into());
                    if let Some(t) = s.a.take() {
                        t.cancel();
                    }
                    let mine = seen.borrow().iter().find(|(n, _)| *n == "self").map(|(_, c)| c.get());
                    s.log.push(format!("self-end, dropped {mine:?}"));
                }));
            }
            4 => {
                let mut first = true;
                s.a = Some(s.every(Duration::from_millis(400), move |s| {
                    s.log.push("a".into());
                    if std::mem::take(&mut first) {
                        let g = s.guard("inner");
                        s.b = Some(s.every(Duration::from_millis(400), move |s| {
                            let _g = &g;
                            s.log.push("inner".into());
                        }));
                    }
                }));
            }
            5 => {
                let mut n = 0;
                s.a = Some(s.every(Duration::from_millis(400), move |s| {
                    n += 1;
                    s.log.push("a".into());
                    assert!(n < 2, "the tick panics at its run {n}");
                }));
            }
            _ => {}
        }
    }
}

thread_local! {
    // a Timer kept past its app (a test's own place: no app's state)
    static KEPT: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

fn ticks(start: u8) -> Ticks {
    Ticks {
        start,
        ..Ticks::default()
    }
}

#[test]
fn every_runs_its_block_at_each_interval_and_skips_the_ticks_one_advance_jumps() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(1)).unwrap();
        for _ in 0..3 {
            ui.advance(Duration::from_millis(400));
        }
        assert_eq!(log(&ui), ["a", "a", "a"], "three intervals, three runs");
        ui.advance(Duration::from_millis(1200));
        assert_eq!(
            log(&ui).len(),
            4,
            "one advance runs one pass: crymbleui skips the ticks a timer fell behind by, as for a Crystal app"
        );
        assert_eq!(ui.text("n"), "n 0 log 4", "each run wrote the state: rebuilt");
    });
}

#[test]
fn a_cancel_from_an_action_stops_the_timer_and_drops_its_block_at_once() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(1)).unwrap();
        ui.advance(Duration::from_millis(400));
        assert_eq!(drops(&ui, "a"), 0);
        ui.click("stop a");
        assert_eq!(drops(&ui, "a"), 1, "dropped by the cancel");
        ui.advance(Duration::from_millis(400));
        ui.advance(Duration::from_secs(5));
        assert_eq!(log(&ui), ["a"], "a cancel then an advance: the block does not run");
        assert_eq!(drops(&ui, "a"), 1, "dropped once");
    });
}

#[test]
fn a_block_that_cancels_its_own_timer_runs_to_its_end_and_is_dropped_after_it() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(3)).unwrap();
        ui.advance(Duration::from_millis(400));
        assert_eq!(
            log(&ui),
            ["self-start", "self-end, dropped Some(0)"],
            "the block ran to its end, not dropped while it ran"
        );
        assert_eq!(drops(&ui, "self"), 1, "dropped once it returned");
        ui.advance(Duration::from_millis(400));
        ui.advance(Duration::from_secs(5));
        assert_eq!(log(&ui).len(), 2, "not run again");
    });
}

#[test]
fn a_timer_cancelled_by_another_block_in_the_same_pass_still_runs_there_as_crystals_does() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(2)).unwrap();
        ui.advance(Duration::from_millis(400));
        assert_eq!(
            log(&ui),
            ["a", "b"],
            "a cancels b, both due in this pass: crymbleui runs b after its cancel (it took the due timers off its queue)"
        );
        assert_eq!(drops(&ui, "b"), 1, "b's block dropped after its last run");
        ui.advance(Duration::from_millis(400));
        ui.advance(Duration::from_millis(400));
        assert_eq!(log(&ui), ["a", "b", "a", "a"], "b runs no more");
        assert_eq!((drops(&ui, "a"), drops(&ui, "b")), (0, 1));
    });
}

// Three timers due in one pass: a cancels b, b still runs there (its block's place freed after its last run), then c
// starts a block that runs once - which takes the place b's block left
#[derive(Default)]
struct Reuse {
    b: Option<Timer>,
    fired: u32,
    started: bool,
}

impl App for Reuse {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Reuse", 200, 80).children(|ui| {
            ui.text(format!("{}", self.fired)).id("fired");
            ui.button("poke").action(|_| {});
        });
    }

    fn start(s: &mut State<'_, Self>) {
        let _a = s.every(Duration::from_millis(400), |s| {
            if let Some(t) = s.b.take() {
                t.cancel();
            }
        });
        s.b = Some(s.every(Duration::from_millis(400), |_| {}));
        let _c = s.every(Duration::from_millis(400), |s| {
            if !s.started {
                s.started = true;
                s.after(Duration::from_secs(1), |s| s.fired += 1);
            }
        });
    }
}

#[test]
fn a_place_a_cancelled_block_left_in_a_pass_and_a_later_block_of_that_pass_took_stays_that_blocks() {
    testing::run(|| {
        let mut ui = Headless::new(Reuse::default()).unwrap();
        ui.advance(Duration::from_millis(400));
        ui.click("poke");
        ui.advance(Duration::from_millis(1200));
        assert_eq!(
            ui.text("fired"),
            "1",
            "the block c started runs once, after the next action"
        );
    });
}

#[test]
fn a_timer_lives_across_rebuilds_and_after_a_quit_headless() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(1)).unwrap();
        ui.click("write");
        ui.click("write");
        ui.advance(Duration::from_millis(400));
        assert_eq!(log(&ui), ["a"], "two rebuilds later the timer runs");
        ui.click("quit");
        ui.advance(Duration::from_millis(400));
        assert_eq!(
            log(&ui),
            ["a", "a"],
            "headless a quit closes nothing: the timer runs on, as the original's"
        );
        assert!(ui.tree().starts_with("window 300x240 \"Ticks\" quits 1"));
    });
}

// A build after the first, as stress_test's (the first headless build runs before the testing Driver installs its
// scheduler: a timer it starts is in the scheduler the Driver replaces, for a Crystal app too)
#[test]
fn every_from_the_build_starts_a_timer_there() {
    testing::run(|| {
        let mut ui = Headless::new(Ticks::default()).unwrap();
        ui.click("arm");
        ui.advance(Duration::from_millis(400));
        ui.click("write");
        ui.advance(Duration::from_millis(400));
        assert_eq!(log(&ui), ["build", "build"], "one timer, kept across the builds");
        assert_eq!(drops(&ui, "built"), 0);
    });
}

#[test]
fn the_drop_drops_every_block_once_and_runs_none() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(2)).unwrap();
        let drops = ui.state().drops.clone();
        let log = Rc::new(RefCell::new(Vec::new()));
        ui.advance(Duration::from_millis(400));
        *log.borrow_mut() = ui.state().log.clone();
        drop(ui);
        let counts: Vec<(&str, u32)> = drops.borrow().iter().map(|(n, c)| (*n, c.get())).collect();
        assert_eq!(counts, [("a", 1), ("b", 1)], "none leaked, none dropped twice");
        let mut next = Headless::new(ticks(0)).unwrap();
        next.advance(Duration::from_secs(3));
        assert!(
            next.state().log.is_empty(),
            "the dropped app's timers run in no later app"
        );
        assert_eq!(*log.borrow(), ["a", "b"]);
    });
}

// A Timer of an ended app used in the next app's action: it names a timer of a scheduler and an app that are gone, so
// it stops nothing there and frees no block of the live app (crymbleui's own Timer cancels in its own scheduler)
#[test]
fn a_timer_of_an_ended_app_cancels_nothing_in_the_next() {
    testing::run(|| {
        let mut gone = Headless::new(ticks(1)).unwrap();
        gone.advance(Duration::from_millis(400));
        let t = gone.state_mut().a.take().unwrap();
        KEPT.with(|k| *k.borrow_mut() = Some(t));
        drop(gone);
        let mut ui = Headless::new(ticks(1)).unwrap();
        ui.advance(Duration::from_millis(400));
        ui.click("stop kept");
        assert!(KEPT.with(|k| k.borrow().is_none()), "the action took and cancelled it");
        ui.advance(Duration::from_millis(400));
        ui.advance(Duration::from_millis(400));
        assert_eq!(log(&ui), ["a", "a", "a"], "the live app's timer runs on");
        assert_eq!(drops(&ui, "a"), 0, "and its block is kept");
        ui.click("stop a");
        ui.advance(Duration::from_millis(400));
        assert_eq!((log(&ui).len(), drops(&ui, "a")), (3, 1), "its own Timer stops it");
    });
}

// A Timer cancelled where no callback of any app runs (a test between its acts): refused by name, nothing stopped
#[test]
fn a_cancel_outside_every_callback_panics_and_stops_nothing() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(1)).unwrap();
        let t = ui.state_mut().a.take().unwrap();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.cancel()));
        let m = panic_text(r.unwrap_err());
        assert!(
            m.contains("Timer::cancel runs inside a build, an action or a command block"),
            "{m}"
        );
        ui.advance(Duration::from_millis(400));
        assert_eq!(
            (log(&ui), drops(&ui, "a")),
            (vec!["a".to_string()], 0),
            "the timer runs on"
        );
    });
}

// The first headless build runs before the testing Driver installs its scheduler (as for a Crystal app: crymbleui's
// `on_start` is where timers start): a timer that build starts never runs, and its Timer cancels nothing else - not the
// start's timer, which runs in the live scheduler
#[test]
fn a_timer_the_first_build_started_cancels_no_other() {
    testing::run(|| {
        let mut ui = Headless::new(Ticks {
            start: 1,
            in_build: true,
            ..Ticks::default()
        })
        .unwrap();
        ui.advance(Duration::from_millis(400));
        ui.click("stop built");
        assert_eq!(drops(&ui, "built"), 1, "its block freed by the cancel");
        ui.advance(Duration::from_millis(400));
        ui.advance(Duration::from_millis(400));
        assert_eq!(log(&ui), ["a", "a", "a"], "the start's timer runs on");
    });
}

#[test]
fn a_tick_that_starts_a_timer_runs_on_with_it() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(4)).unwrap();
        for _ in 0..3 {
            ui.advance(Duration::from_millis(400));
        }
        // within one pass crymbleui runs the due timers in its queue's order (by wake time; equal ones as its sort
        // leaves them, which is no order to assert)
        let count = |name: &str| log(&ui).iter().filter(|l| *l == name).count();
        assert_eq!(
            (count("a"), count("inner")),
            (3, 2),
            "the inner timer from the second interval on"
        );
        ui.click("stop a");
        ui.advance(Duration::from_millis(400));
        assert_eq!(log(&ui).len(), 6, "the inner timer runs on alone");
        assert_eq!(drops(&ui, "inner"), 0);
    });
}

#[test]
fn a_tick_that_panics_reaches_the_caller_and_the_app_runs_no_more() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(5)).unwrap();
        ui.advance(Duration::from_millis(400));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.advance(Duration::from_millis(400))));
        let m = panic_text(r.unwrap_err());
        assert!(m.contains("the tick panics at its run 2"), "{m}");
        let again = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.advance(Duration::from_millis(400))));
        assert!(again.is_err(), "a poisoned app's acts are refused");
        assert_eq!(log(&ui), ["a", "a"], "its timer ran no more");
    });
}

// A Timer in a guard that cancels it when it drops (ordinary Rust): the guard drops with the app's state, so at the
// app's end too - also while a panic unwinds
struct Guard(Option<Timer>);

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() {
            t.cancel();
        }
    }
}

#[derive(Default)]
struct Guarded {
    guard: Option<Guard>,
    n: u32,
}

impl App for Guarded {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Guarded", 200, 80).children(|ui| {
            ui.text(format!("{}", self.n)).id("n");
            ui.button("drop guard").action(|s| s.guard = None);
            ui.button("boom").action(|_| panic!("the action's own panic"));
        });
    }

    fn start(s: &mut State<'_, Self>) {
        s.guard = Some(Guard(Some(s.every(Duration::from_millis(400), |s| s.n += 1))));
    }
}

#[test]
fn a_guard_that_cancels_its_timer_stops_it_in_an_action_and_the_apps_end_does_not_panic() {
    testing::run(|| {
        let mut ui = Headless::new(Guarded::default()).unwrap();
        ui.advance(Duration::from_millis(400));
        ui.click("drop guard");
        ui.advance(Duration::from_millis(400));
        assert_eq!(ui.text("n"), "1", "the guard's drop stopped it");
        drop(ui);
        let ui = Headless::new(Guarded::default()).unwrap();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(ui)));
        assert!(
            r.is_ok(),
            "the app's end: its guard's cancel stops nothing and does not panic"
        );
    });
}

// Each of the next two aborted the whole test binary while its app's state still cancelled at the app's end (a panic
// while a panic unwinds), losing the panic it reports
#[test]
fn a_test_that_fails_while_such_an_app_lives_keeps_its_own_panic() {
    testing::run(|| {
        let r = std::panic::catch_unwind(|| {
            let ui = Headless::new(Guarded::default()).unwrap();
            assert_eq!(ui.text("n"), "1", "the test's own failure");
        });
        let m = panic_text(r.unwrap_err());
        assert!(m.contains("the test's own failure"), "{m}");
    });
}

// The test holds the guard (declared after the app, so it drops first) and fails: its cancel runs while the panic
// unwinds and the app still lives, where no callback runs - it stops nothing there, so the test's own panic is reported
// (a second panic would abort the test binary)
#[test]
fn a_test_that_holds_such_a_guard_and_fails_keeps_its_own_panic() {
    testing::run(|| {
        let r = std::panic::catch_unwind(|| {
            let mut ui = Headless::new(Guarded::default()).unwrap();
            let _guard = ui.state_mut().guard.take();
            assert_eq!(ui.text("n"), "1", "the test's own failure");
        });
        let m = panic_text(r.unwrap_err());
        assert!(m.contains("the test's own failure"), "{m}");
    });
}

#[test]
fn an_action_that_panics_in_such_an_app_reaches_the_caller() {
    testing::run(|| {
        let r = std::panic::catch_unwind(|| {
            let mut ui = Headless::new(Guarded::default()).unwrap();
            ui.click("boom");
        });
        assert_eq!(panic_text(r.unwrap_err()), "the action's own panic");
    });
}

#[test]
fn an_ended_apps_timer_cancelled_outside_every_callback_stops_nothing() {
    testing::run(|| {
        let mut ui = Headless::new(ticks(1)).unwrap();
        let t = ui.state_mut().a.take().unwrap();
        drop(ui);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.cancel()));
        assert!(r.is_ok(), "no panic: its app ended");
        let mut ui = Headless::new(ticks(1)).unwrap();
        ui.advance(Duration::from_millis(400));
        assert_eq!(log(&ui), ["a"], "the next app's timer runs");
    });
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

#[derive(Default)]
struct Clock {
    now: String,
}

impl App for Clock {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Clock", 200, 80).children(|ui| {
            ui.text(&self.now).id("clock");
        });
    }

    fn start(s: &mut State<'_, Self>) {
        s.now = crymbleui::local_time("%Y-%m-%d %H:%M:%S");
        s.every(Duration::from_secs(1), |s| {
            s.now = crymbleui::local_time("%Y-%m-%d %H:%M:%S")
        });
    }
}

#[test]
fn local_time_is_a_held_local_wall_time_that_crymbleuis_clock_moves() {
    testing::run(|| {
        let mut ui = Headless::new(Clock::default()).unwrap();
        assert_eq!(
            ui.text("clock"),
            "2000-01-15 12:00:00",
            "the session's epoch, in any zone"
        );
        ui.advance(Duration::from_secs(1));
        assert_eq!(ui.text("clock"), "2000-01-15 12:00:01");
        ui.advance(Duration::from_secs(3600));
        assert_eq!(ui.text("clock"), "2000-01-15 13:00:01");
        drop(ui);
        let ui = Headless::new(Clock::default()).unwrap();
        assert_eq!(ui.text("clock"), "2000-01-15 12:00:00", "each app starts at the epoch");
    });
}

#[test]
fn local_time_outside_a_callback_is_refused() {
    testing::run(|| {
        let r = std::panic::catch_unwind(|| crymbleui::local_time("%H"));
        let p = r.unwrap_err();
        let m = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        assert!(m.contains("local_time: a query answers a callback"), "{m}");
    });
}
