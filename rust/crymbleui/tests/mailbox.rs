// Worker threads through a mailbox, through the real library, headless (public API only). A worker is a thread of
// `State::spawn`; the test steers it through channels and joins it, then lets crymbleui's clock pass (`advance`): no
// sleep, no wall clock. What a post does reaches the app at the next tick (10 ms of crymbleui's clock), in order,
// exactly once - posted from `start`, during a build, during an action, while a drag is held, while the app is idle,
// by many threads, through a clone moved to another thread -; it rebuilds when it wrote, quits, or fails the app as a
// panicking action does. The tick runs while a mailbox lives and stops one tick after the last one dropped; an idle
// tick asks no build. After the app ended a post is dropped, and a second app never sees it. A worker's panic stays
// its own; a call into crymbleui from a worker is refused by name.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, Commands, DragData, Mailbox, State, Ui};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(10);

// A post as the test hands it to the worker
type Post = Box<dyn FnOnce(&mut State<'_, Work>) + Send>;

// What the test asks its worker to do; each is answered on the ack channel once done
enum Ask {
    // post a push of this text
    Post(&'static str),
    // post a push of this text from a thread of its own, through a clone of the mailbox moved there
    Clone(&'static str),
    // post a push of this text holding the counter, which counts the post's drop
    Counted(&'static str, Arc<AtomicUsize>),
    // post this closure
    Run(Post),
    // post a push of this text, then panic
    Panic(&'static str),
}

// The worker: serves the asks until the test drops its sender, then drops its mailbox
fn serve(mb: Mailbox<Work>, asks: Receiver<Ask>, acks: Sender<()>) {
    for ask in asks {
        match ask {
            Ask::Post(t) => mb.post(move |s| s.log.push(t.into())),
            Ask::Clone(t) => {
                let mine = mb.clone();
                std::thread::spawn(move || mine.post(move |s| s.log.push(t.into())))
                    .join()
                    .unwrap();
            }
            Ask::Counted(t, n) => {
                let g = Counted(n);
                mb.post(move |s| {
                    let _g = &g;
                    s.log.push(t.into())
                })
            }
            Ask::Run(f) => mb.post(f),
            Ask::Panic(t) => {
                mb.post(move |s| s.log.push(t.into()));
                let _ = acks.send(());
                panic!("the worker's own panic");
            }
        }
        let _ = acks.send(());
    }
}

struct Counted(Arc<AtomicUsize>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct Work {
    log: Vec<String>,
    // what `start` does: 0 nothing, 1 starts the serving worker, 2 also a worker that posts at once
    start: u8,
    // the serving worker's channels (the test's ends), and the workers to join
    asks: Option<Sender<Ask>>,
    acks: Option<Receiver<()>>,
    workers: RefCell<Vec<JoinHandle<()>>>,
    // the next build asks the worker to post (and waits until it did)
    post_in_build: Cell<bool>,
    n: i32,
}

impl Work {
    fn ask(&self, a: Ask) {
        self.asks.as_ref().expect("a worker serves").send(a).unwrap();
        self.acks.as_ref().unwrap().recv().unwrap();
    }
}

// Start the serving worker
fn hire(s: &mut State<'_, Work>) {
    let (ask_tx, ask_rx) = channel();
    let (ack_tx, ack_rx) = channel();
    let w = s.spawn(move |mb| serve(mb, ask_rx, ack_tx));
    s.workers.borrow_mut().push(w);
    s.asks = Some(ask_tx);
    s.acks = Some(ack_rx);
}

impl App for Work {
    fn build(&self, ui: &mut Ui<Self>) {
        if self.post_in_build.take() {
            self.ask(Ask::Post("during a build"));
        }
        ui.window("Work", 400, 500).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(format!("n {} log {}", self.n, self.log.len())).id("n");
                ui.button("hire").action(hire);
                ui.button("write").action(|s| s.n += 1);
                ui.button("post here").action(|s| {
                    s.ask(Ask::Post("during an action"));
                    s.log.push("the action".into());
                });
                ui.button("build post").action(|s| {
                    s.post_in_build.set(true);
                    s.n += 1; // a write: the rebuild posts
                });
                ui.button("fire").action(|s| {
                    // the test's end of the channels dropped: the worker ends and drops its mailbox
                    s.asks = None;
                    s.acks = None;
                });
                ui.button("four").action(|s| {
                    for t in 0..4 {
                        let w = s.spawn(move |mb| {
                            for i in 0..250 {
                                mb.post(move |s| s.log.push(format!("{t} {i}")));
                            }
                        });
                        s.workers.borrow_mut().push(w);
                    }
                });
                ui.draggable(Some(DragData::text("x"))).id("src").children(|ui| {
                    ui.text("drag me");
                });
                ui.drop_zone(&["text"])
                    .id("zone")
                    .on_drop(|s, _, _| s.log.push("dropped".into()))
                    .children(|ui| {
                        ui.text("Drop here");
                    });
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        if s.start >= 1 {
            hire(s);
        }
        if s.start >= 2 {
            let w = s.spawn(|mb| mb.post(|s| s.log.push("from start".into())));
            s.workers.borrow_mut().push(w);
        }
    }
}

fn app(start: u8) -> Headless<Work> {
    Headless::new(Work {
        start,
        ..Work::default()
    })
    .unwrap()
}

fn log(ui: &Headless<Work>) -> Vec<String> {
    ui.state().log.clone()
}

fn join(ui: &Headless<Work>) {
    let ws = std::mem::take(&mut *ui.state().workers.borrow_mut());
    for w in ws {
        w.join().unwrap();
    }
}

// The ticks one advance ran: the app's actions and command blocks counted
fn ticks(ui: &mut Headless<Work>, time: Duration) -> u64 {
    let a = ui.counters().actions;
    ui.advance(time);
    ui.counters().actions - a
}

#[test]
fn a_post_reaches_the_app_at_the_next_tick_exactly_once() {
    testing::run(|| {
        let mut ui = app(1);
        ui.state().ask(Ask::Post("idle"));
        assert!(log(&ui).is_empty(), "nothing runs where the worker posts");
        ui.advance(TICK / 2);
        assert!(log(&ui).is_empty(), "not before its tick is due");
        ui.advance(TICK / 2);
        assert_eq!(
            log(&ui),
            ["idle"],
            "the idle app's next tick runs it: one tick of latency"
        );
        ui.advance(TICK * 3);
        assert_eq!(log(&ui), ["idle"], "once");
    });
}

#[test]
fn posts_from_start_run_at_the_first_tick() {
    testing::run(|| {
        let mut ui = app(2);
        join_last(&ui);
        ui.advance(TICK);
        assert_eq!(log(&ui), ["from start"]);
    });
}

// Join the last worker started (the one that posts at once)
fn join_last(ui: &Headless<Work>) {
    let w = ui.state().workers.borrow_mut().pop().unwrap();
    w.join().unwrap();
}

#[test]
fn a_post_made_during_a_build_runs_after_it_at_the_next_tick() {
    testing::run(|| {
        let mut ui = app(1);
        ui.click("build post");
        assert!(
            log(&ui).is_empty(),
            "the build waited while the worker posted; the post did not run inside it"
        );
        ui.advance(TICK);
        assert_eq!(log(&ui), ["during a build"]);
    });
}

#[test]
fn a_post_made_during_an_action_runs_after_it() {
    testing::run(|| {
        let mut ui = app(1);
        ui.click("post here");
        assert_eq!(log(&ui), ["the action"]);
        ui.advance(TICK);
        assert_eq!(log(&ui), ["the action", "during an action"]);
    });
}

#[test]
fn a_post_made_while_a_drag_is_held_runs_while_it_is_held() {
    testing::run(|| {
        let mut ui = app(1);
        ui.hold("src", "zone");
        ui.state().ask(Ask::Post("held"));
        ui.advance(TICK);
        assert_eq!(log(&ui), ["held"]);
        ui.release();
        assert_eq!(log(&ui), ["held", "dropped"], "the drag still drops");
    });
}

#[test]
fn many_workers_each_post_once_in_their_order() {
    testing::run(|| {
        let mut ui = app(0);
        ui.click("four");
        join(&ui);
        assert_eq!(
            ticks(&mut ui, TICK),
            1,
            "one tick drains all, and finds no mailbox left"
        );
        let log = log(&ui);
        assert_eq!(log.len(), 1000);
        for t in 0..4 {
            let mine: Vec<&String> = log.iter().filter(|l| l.starts_with(&format!("{t} "))).collect();
            let want: Vec<String> = (0..250).map(|i| format!("{t} {i}")).collect();
            assert_eq!(mine, want.iter().collect::<Vec<_>>(), "worker {t}");
        }
        assert_eq!(ticks(&mut ui, TICK * 5), 0, "it stopped");
    });
}

#[test]
fn a_clone_moved_to_another_thread_posts_as_the_mailbox() {
    testing::run(|| {
        let mut ui = app(1);
        ui.state().ask(Ask::Post("a"));
        ui.state().ask(Ask::Clone("b"));
        ui.state().ask(Ask::Post("c"));
        ui.advance(TICK);
        assert_eq!(log(&ui), ["a", "b", "c"]);
    });
}

#[test]
fn a_post_that_writes_rebuilds_and_an_idle_tick_asks_no_build() {
    testing::run(|| {
        let mut ui = app(1);
        ui.advance(TICK);
        let before = ui.counters();
        assert_eq!(ticks(&mut ui, TICK), 1, "a live mailbox: the tick runs");
        let idle = ui.counters();
        assert_eq!(idle.builds, before.builds, "an idle tick: no build");
        assert_eq!(idle.layouts, before.layouts, "nor a layout");
        ui.state().ask(Ask::Run(Box::new(|s| s.n = 7)));
        ui.advance(TICK);
        assert_eq!(ui.counters().builds, idle.builds + 1, "a write: one rebuild");
        assert_eq!(ui.text("n"), "n 7 log 0");
        let read = ui.counters().builds;
        ui.state().ask(Ask::Run(Box::new(|s| assert_eq!(s.n, 7))));
        ui.advance(TICK);
        assert_eq!(ui.counters().builds, read, "a read: none");
    });
}

#[test]
fn a_click_while_a_worker_lives_shows_at_once() {
    testing::run(|| {
        let mut ui = app(1);
        ui.click("write");
        assert_eq!(ui.text("n"), "n 1 log 0");
    });
}

#[test]
fn a_post_that_quits_quits() {
    testing::run(|| {
        let mut ui = app(1);
        ui.state().ask(Ask::Run(Box::new(|s| s.quit())));
        ui.advance(TICK);
        assert!(
            ui.tree().starts_with("window 400x500 \"Work\" quits 1\n"),
            "{}",
            ui.tree()
        );
    });
}

#[test]
fn a_post_that_panics_fails_its_tick_as_an_action_does() {
    testing::run(|| {
        let mut ui = app(1);
        ui.state().ask(Ask::Run(Box::new(|_| panic!("the post's own panic"))));
        let r = catch_unwind(AssertUnwindSafe(|| ui.advance(TICK)));
        assert_eq!(panic_text(r.unwrap_err()), "the post's own panic");
        let again = catch_unwind(AssertUnwindSafe(|| ui.advance(TICK)));
        assert!(again.is_err(), "a poisoned app's acts are refused");
    });
}

#[test]
fn a_worker_that_panics_keeps_its_panic_and_the_app_runs_on() {
    testing::run(|| {
        let mut ui = app(1);
        ui.state().ask(Ask::Panic("before the panic"));
        let w = ui.state().workers.borrow_mut().pop().unwrap();
        assert_eq!(panic_text(w.join().unwrap_err()), "the worker's own panic");
        ui.advance(TICK);
        assert_eq!(log(&ui), ["before the panic"]);
        assert_eq!(
            ticks(&mut ui, TICK),
            0,
            "its mailbox dropped in its unwinding: the tick stopped"
        );
        ui.click("write");
        assert_eq!(ui.text("n"), "n 1 log 1");
    });
}

#[test]
fn the_tick_runs_while_a_mailbox_lives_and_stops_one_tick_after_the_last() {
    testing::run(|| {
        let mut ui = app(0);
        assert_eq!(ticks(&mut ui, TICK * 3), 0, "no mailbox: no tick");
        ui.click("hire");
        for _ in 0..3 {
            assert_eq!(ticks(&mut ui, TICK), 1);
        }
        ui.click("fire");
        join(&ui);
        assert_eq!(ticks(&mut ui, TICK), 1, "the tick that finds no mailbox left");
        assert_eq!(ticks(&mut ui, TICK * 3), 0, "stopped");
        ui.click("hire");
        assert_eq!(ticks(&mut ui, TICK), 1, "a new worker: a new tick");
    });
}

#[test]
fn after_the_apps_end_a_post_is_dropped_and_a_second_app_never_sees_it() {
    testing::run(|| {
        let mut ui = app(1);
        let asks = ui.state().asks.clone().unwrap();
        let acks = ui.state_mut().acks.take().unwrap();
        let queued = Arc::new(AtomicUsize::new(0));
        asks.send(Ask::Counted("queued", queued.clone())).unwrap();
        acks.recv().unwrap();
        drop(ui);
        assert_eq!(
            queued.load(Ordering::SeqCst),
            1,
            "a post queued at the end: dropped with the app"
        );
        let mut second = app(0);
        let late = Arc::new(AtomicUsize::new(0));
        asks.send(Ask::Counted("late", late.clone())).unwrap();
        acks.recv().unwrap();
        assert_eq!(late.load(Ordering::SeqCst), 1, "a post after the end: dropped at once");
        second.advance(TICK);
        assert!(log(&second).is_empty(), "never delivered to the second app");
    });
}

#[test]
fn a_call_into_crymbleui_from_a_worker_is_refused_by_name() {
    testing::run(|| {
        let mut ui = app(0);
        ui.click("hire");
        let (tx, rx) = channel();
        ui.state().ask(Ask::Run(Box::new(move |s| {
            let w = s.spawn(|_| catch_unwind(|| crymbleui::local_time("%H")).map_err(panic_text));
            tx.send(w).unwrap();
        })));
        ui.advance(TICK);
        let worker = rx.try_recv().expect("the post ran at the tick");
        let refused = worker.join().unwrap().unwrap_err();
        assert!(
            refused.contains("`local_time` needs a running app on this thread"),
            "{refused}"
        );
        assert!(refused.contains("off its GUI thread"), "{refused}");
    });
}

// An app type that is Send + Sync: a value of it moved into a worker reaches the commands (`Commands` is the app
// type's), which run only on the app's GUI thread
struct Calm;

impl App for Calm {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Calm", 100, 100).children(|_| {});
    }
}

#[test]
fn a_command_with_a_block_from_a_worker_is_refused_naming_the_thread() {
    testing::run(|| {
        let _ui = Headless::new(Calm).unwrap();
        let worker = |f: fn()| std::thread::spawn(move || catch_unwind(f).map_err(panic_text));
        for (name, f) in [
            ("after", (|| Calm.after(TICK, |_| {})) as fn()),
            ("every", || drop(Calm.every(TICK, |_| {}))),
        ] {
            let refused = worker(f).join().unwrap().unwrap_err();
            assert!(refused.contains("off its GUI thread"), "{name}: {refused}");
        }
    });
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}
