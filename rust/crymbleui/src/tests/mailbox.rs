// The mailbox's GUI half through the trampolines as the library calls them (a fake table; under Miri, with many seeds
// for the tests that cross threads): posts run at the tick, in order, exactly once, as the tick's own work (a write
// rebuilds, a panic poisons); one tick per app, kept while any mailbox lives and stopped by the tick that finds none
// left - its count read BEFORE the drain, so a post made just before the last mailbox drops is still drained -; the
// app's end closes the queue (queued posts and later ones dropped, never run); another app never sees them.

use super::decode::panic_text;
use crate::app::{CURRENT, Runtime, Space, Timers};
use crate::boundary::fake;
use crate::mailbox::{Mailbox, tick_with};
use crate::{App, State, Timer, Ui};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Default)]
struct S {
    log: Vec<String>,
}

impl App for S {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|_| {});
    }
}

// `Timer::cancel` less its call into the library (the fake table answers none): the block freed when the running app
// started the timer
fn release(t: Timer) {
    if let Some(space) = t.own_space() {
        space.cancel(&t);
    }
}

// The app's mailbox as `State::spawn` opens it, its tick a repeating block of `t` (the fake table starts no timer)
fn open_in(t: &Timers<S>, space: &Rc<dyn Space>) -> Mailbox<S> {
    t.mailbox(|| {
        let slot = t.add_every(Box::new(|s: &mut State<'_, S>, _| tick_with::<S>(s, release)));
        Timer::new(1, slot, space)
    })
}

// From the test's body (no callback runs)
fn open(rt: &Runtime<S>) -> Mailbox<S> {
    open_in(rt.timers(), &rt.space())
}

// From inside a callback of the running app (a post)
fn open_here() -> Mailbox<S> {
    let space = CURRENT.with(|c| c.borrow().clone()).expect("a callback runs");
    let t = space.any().downcast_ref::<Timers<S>>().expect("S's space");
    open_in(t, &space)
}

fn tick_slot(rt: &Runtime<S>) -> u32 {
    rt.timers().tick_slot().expect("a tick runs")
}

// Counts its drops (on any thread): a post that captures one drops it with itself
struct Dropped(Arc<AtomicUsize>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn counter() -> (Arc<AtomicUsize>, Dropped) {
    let c = Arc::new(AtomicUsize::new(0));
    (c.clone(), Dropped(c))
}

#[test]
fn posts_run_at_the_tick_in_order_exactly_once_and_only_a_write_rebuilds() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let slot = tick_slot(&rt);
    mb.post(|s| s.log.push("a".into()));
    mb.post(|s| s.log.push("b".into()));
    assert!(rt.state().log.is_empty(), "a post runs nothing where it is made");
    assert_eq!(fake::event(&rt, slot, &[]), 1, "the posts wrote: a rebuild");
    assert_eq!(rt.state().log, ["a", "b"]);
    assert_eq!(
        fake::event(&rt, slot, &[]),
        2,
        "a tick that drained nothing asks no rebuild and says it ran none of the app's code"
    );
    mb.post(|s| assert_eq!(s.log.len(), 2));
    assert_eq!(fake::event(&rt, slot, &[]), 0, "a post that only read asks none");
    assert_eq!(rt.state().log, ["a", "b"], "each post ran once");
}

#[test]
fn one_tick_per_app_kept_while_a_mailbox_lives_and_stopped_by_the_tick_that_finds_none() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let slot = tick_slot(&rt);
    let again = open(&rt);
    let kept = mb.clone();
    assert_eq!(rt.timers().pending(), 1, "a second open shares the one tick");
    drop(mb);
    drop(again);
    assert_eq!(
        fake::event(&rt, slot, &[]),
        2,
        "nothing queued: none of the app's code ran"
    );
    assert_eq!(
        rt.timers().pending(),
        1,
        "a clone kept (here: by the test, as in GUI state) keeps the tick"
    );
    kept.post(|s| s.log.push("last".into()));
    drop(kept);
    assert_eq!(fake::event(&rt, slot, &[]), 1, "the tick that stops drains first");
    assert_eq!(rt.state().log, ["last"]);
    assert_eq!(rt.timers().pending(), 0, "its block dropped once it returned");
    assert_eq!(rt.timers().tick_slot(), None);
    let _new = open(&rt);
    assert_eq!(rt.timers().pending(), 1, "the next open starts a new tick");
}

#[test]
fn a_post_that_opens_a_mailbox_in_the_tick_that_stops_starts_a_new_tick() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let slot = tick_slot(&rt);
    let (_, guard) = counter();
    mb.post(move |s| {
        let _g = &guard;
        let next = open_here();
        next.post(|s| s.log.push("second".into()));
        s.log.push("first".into());
    });
    drop(mb);
    assert_eq!(fake::event(&rt, slot, &[]), 1);
    assert_eq!(rt.state().log, ["first"], "the second post waits for the new tick");
    assert_eq!(rt.timers().pending(), 1, "the old tick dropped, the new one kept");
    let new = tick_slot(&rt);
    assert_eq!(fake::event(&rt, new, &[]), 1);
    assert_eq!(rt.state().log, ["first", "second"]);
    assert_eq!(rt.timers().pending(), 0, "the new one stopped: no mailbox left");
}

// The race the order guards: workers post and drop their mailboxes while the GUI ticks; each post made before a
// worker's mailbox dropped is drained by the tick that stops at the latest
#[test]
fn posts_from_threads_each_run_once_in_each_threads_order_while_the_gui_ticks() {
    const THREADS: usize = 3;
    const POSTS: usize = if cfg!(miri) { 3 } else { 400 };
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let slot = tick_slot(&rt);
    // the workers start posting once the GUI ticks, so their posts and last drops fall between its ticks
    let go = Arc::new(AtomicBool::new(false));
    let workers: Vec<_> = (0..THREADS)
        .map(|t| {
            let mb = mb.clone();
            let go = go.clone();
            std::thread::spawn(move || {
                while !go.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
                for i in 0..POSTS {
                    mb.post(move |s| s.log.push(format!("{t} {i}")));
                }
            })
        })
        .collect();
    drop(mb);
    go.store(true, Ordering::SeqCst);
    let mut ticks = 0;
    while rt.timers().tick_slot().is_some() {
        assert!(fake::event(&rt, slot, &[]) >= 0);
        ticks += 1;
        std::thread::yield_now();
    }
    for w in workers {
        w.join().unwrap();
    }
    let log = &rt.state().log;
    assert_eq!(log.len(), THREADS * POSTS, "every post ran ({ticks} ticks)");
    for t in 0..THREADS {
        let mine: Vec<String> = log
            .iter()
            .filter(|l| l.starts_with(&format!("{t} ")))
            .cloned()
            .collect();
        let want: Vec<String> = (0..POSTS).map(|i| format!("{t} {i}")).collect();
        assert_eq!(mine, want, "thread {t}: each once, in its order");
    }
    assert_eq!(rt.timers().pending(), 0);
}

// The race the count-before-drain order is for, made to happen (a test hook in `collect`): a worker's last post and the
// drop of its last mailbox fall between the tick's count read and its drain. Counted before, drained after, the post
// runs at this tick; drained first, it would be dropped with the queue by the tick that stops
#[test]
fn a_last_post_and_drop_between_the_count_and_the_drain_still_runs() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let slot = tick_slot(&rt);
    crate::mailbox::between::set(move || {
        mb.post(|s| s.log.push("last".into()));
        drop(mb);
    });
    assert_eq!(fake::event(&rt, slot, &[]), 1, "the last post ran at this tick");
    assert_eq!(rt.state().log, ["last"]);
    assert_eq!(
        fake::event(&rt, slot, &[]),
        2,
        "the next tick finds no mailbox, runs nothing"
    );
    assert_eq!(rt.timers().pending(), 0, "and stops");
}

#[test]
fn a_worker_that_panics_drops_its_mailbox_and_its_posts_before_still_run() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let slot = tick_slot(&rt);
    let w = std::thread::spawn(move || {
        mb.post(|s| s.log.push("before".into()));
        panic!("the worker's own panic");
    });
    let p = w.join().unwrap_err();
    assert_eq!(panic_text(&p), "the worker's own panic", "the panic stays the worker's");
    assert_eq!(fake::event(&rt, slot, &[]), 1);
    assert_eq!(rt.state().log, ["before"]);
    assert_eq!(
        rt.timers().pending(),
        0,
        "its mailbox dropped in its unwinding: the tick stopped"
    );
    assert!(!rt.poisoned());
}

#[test]
fn a_post_that_panics_fails_its_tick_and_poisons_the_app() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let slot = tick_slot(&rt);
    let (later, guard) = counter();
    mb.post(|_| panic!("the post's own panic"));
    mb.post(move |s| {
        let _g = &guard;
        s.log.push("never".into());
    });
    assert_eq!(fake::event(&rt, slot, &[]), -1);
    assert_eq!(panic_text(&rt.take_failure().unwrap()), "the post's own panic");
    assert!(rt.poisoned());
    assert_eq!(fake::event(&rt, slot, &[]), -1, "a poisoned app runs nothing more");
    assert!(rt.state().log.is_empty());
    drop(rt);
    assert_eq!(
        later.load(Ordering::SeqCst),
        1,
        "the post after it dropped, at the latest with the app"
    );
}

#[test]
fn the_apps_end_closes_the_mailbox_queued_and_later_posts_dropped_never_run() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let (queued, guard) = counter();
    mb.post(move |s| {
        let _g = &guard;
        s.log.push("queued".into());
    });
    drop(rt);
    assert_eq!(queued.load(Ordering::SeqCst), 1, "the queued post dropped with the app");
    let (late, guard) = counter();
    let seen = late.clone();
    let w = std::thread::spawn(move || {
        mb.post(move |s| {
            let _g = &guard;
            s.log.push("late".into());
        });
        // the post dropped before the worker's mailbox is
        assert_eq!(seen.load(Ordering::SeqCst), 1, "a post after the end: dropped at once");
        mb
    });
    let mb = w.join().unwrap();
    assert_eq!(late.load(Ordering::SeqCst), 1);
    drop(mb);
}

// A post's capture whose Drop posts again (it holds a mailbox): dropped outside the queue's lock, its post is dropped
// at once (the queue is closed) - under the lock it would deadlock. It notes whether the lock was held, and posts only
// when it was not, so a destructor run under the lock fails the test instead of hanging it
struct Reposts {
    mb: Mailbox<S>,
    held: Arc<AtomicBool>,
    dropped: Arc<AtomicUsize>,
}

impl Drop for Reposts {
    fn drop(&mut self) {
        let held = self.mb.held();
        self.held.store(held, Ordering::SeqCst);
        if !held {
            self.mb.post(|s| s.log.push("from a drop".into()));
        }
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

fn reposts(mb: &Mailbox<S>) -> (Reposts, Arc<AtomicBool>, Arc<AtomicUsize>) {
    let (held, dropped) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
    let r = Reposts {
        mb: mb.clone(),
        held: held.clone(),
        dropped: dropped.clone(),
    };
    (r, held, dropped)
}

#[test]
fn a_post_queued_at_the_apps_end_is_dropped_outside_the_lock() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    let (r, held, dropped) = reposts(&mb);
    mb.post(move |_| drop(r));
    drop(rt);
    assert_eq!(dropped.load(Ordering::SeqCst), 1, "dropped with the app");
    assert!(!held.load(Ordering::SeqCst), "its destructor ran outside the lock");
}

#[test]
fn a_post_made_after_the_apps_end_is_dropped_outside_the_lock() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let mb = open(&rt);
    drop(rt);
    let (r, held, dropped) = reposts(&mb);
    mb.post(move |_| drop(r));
    assert_eq!(dropped.load(Ordering::SeqCst), 1, "dropped at once");
    assert!(!held.load(Ordering::SeqCst), "its destructor ran outside the lock");
}

#[test]
fn an_ended_apps_mailbox_never_reaches_a_second_app() {
    let first = Runtime::new(S::default());
    assert_eq!(fake::build(&first), 0);
    let old = open(&first);
    drop(first);
    let second = Runtime::new(S::default());
    assert_eq!(fake::build(&second), 0);
    let mb = open(&second);
    let slot = tick_slot(&second);
    old.post(|s| s.log.push("wrong app".into()));
    mb.post(|s| s.log.push("right".into()));
    assert_eq!(fake::event(&second, slot, &[]), 1);
    assert_eq!(second.state().log, ["right"]);
}

#[test]
fn a_mailbox_is_send_and_clone_whatever_the_state() {
    fn sendable<T: Send + Sync + Clone + 'static>() {}
    struct NotSend(#[allow(dead_code)] Rc<()>);
    impl App for NotSend {
        fn build(&self, _: &mut Ui<Self>) {}
    }
    sendable::<Mailbox<S>>();
    sendable::<Mailbox<NotSend>>();
}
