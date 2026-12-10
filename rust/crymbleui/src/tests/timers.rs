// The command space's repeating blocks, through the trampolines as the library calls them (a fake table; under Miri):
// a block kept until its timer is cancelled, never dropped while it runs, dropped once - at the cancel, after its last
// run, or at the next callback that is no command block - and a timer of another app freeing nothing there

use super::decode::panic_text;
use crate::app::{CURRENT, Runtime};
use crate::boundary::fake;
use crate::{App, State, Timer, Ui};
use std::cell::Cell;
use std::rc::Rc;

#[derive(Default)]
struct S {
    log: Vec<String>,
    // what the action cancels
    stop: Option<Timer>,
}

impl App for S {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            ui.button("stop").action(|s| {
                if let Some(t) = s.stop.take() {
                    release(t);
                }
            });
        });
    }
}

// `Timer::cancel` less its call into the library (the fake table answers none): the block freed when the running app
// started the timer
fn release(t: Timer) {
    if let Some(space) = t.own_space() {
        space.cancel(&t);
    }
}

// The timer `id` of the block in `slot`, of the app whose callback runs
fn mine(id: u32, slot: u32) -> Timer {
    let space = CURRENT.with(|c| c.borrow().clone()).expect("a callback runs");
    Timer::new(id, slot, &space)
}

// Counts its drops: a block that captures one drops it with itself
struct Dropped(Rc<Cell<u32>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

fn counter() -> (Rc<Cell<u32>>, Dropped) {
    let c = Rc::new(Cell::new(0));
    (c.clone(), Dropped(c))
}

// A repeating block named `name` that logs its runs and runs `then`
fn every(
    rt: &Runtime<S>,
    name: &'static str,
    mut then: impl FnMut(&mut State<'_, S>) + 'static,
) -> (u32, Rc<Cell<u32>>) {
    let (drops, guard) = counter();
    let slot = rt.timers().add_every(Box::new(move |s: &mut State<'_, S>, _| {
        let _g = &guard;
        s.log.push(name.into());
        then(s);
    }));
    (slot, drops)
}

#[test]
fn a_repeating_block_runs_at_every_fire_and_is_kept_across_builds() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let (slot, drops) = every(&rt, "a", |_| {});
    for _ in 0..3 {
        assert_eq!(fake::event(&rt, slot, &[]), 1);
        assert_eq!(fake::build(&rt), 0);
    }
    assert_eq!(rt.state().log, ["a", "a", "a"]);
    assert_eq!((rt.timers().pending(), drops.get()), (1, 0));
}

#[test]
fn a_cancel_outside_a_command_block_drops_the_block_at_once() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let (slot, drops) = every(&rt, "a", |_| {});
    rt.state_mut().stop = Some(Timer::new(7, slot, &rt.space()));
    assert_eq!(fake::event(&rt, 0, &[]), 1, "the action cancels it");
    assert_eq!((rt.timers().pending(), drops.get()), (0, 1));
    assert_eq!(fake::event(&rt, slot, &[]), -1);
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "crymbleui: command block 0 fired, but it is not pending (it fired before)"
    );
}

#[test]
fn a_block_that_cancels_its_own_timer_is_dropped_after_it_returns() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let me = Rc::new(Cell::new(0));
    let seen = Rc::new(Cell::new(u32::MAX));
    let (m, s2) = (me.clone(), seen.clone());
    let watch: Rc<Cell<Option<Rc<Cell<u32>>>>> = Rc::new(Cell::new(None));
    let w = watch.clone();
    let (slot, drops) = every(&rt, "self", move |_| {
        release(mine(9, m.get()));
        let d = w.take().unwrap();
        s2.set(d.get()); // its own drops, after the cancel, while it runs
        w.set(Some(d));
    });
    me.set(slot);
    watch.set(Some(drops.clone()));
    assert_eq!(fake::event(&rt, slot, &[]), 1);
    assert_eq!(seen.get(), 0, "not dropped while it ran");
    assert_eq!((rt.timers().pending(), drops.get()), (0, 1), "dropped once it returned");
}

#[test]
fn a_timer_cancelled_by_another_block_runs_if_crymbleui_runs_it_in_that_pass_then_drops() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let b = Rc::new(Cell::new(0));
    let bb = b.clone();
    let (a_slot, a_drops) = every(&rt, "a", move |_| release(mine(2, bb.get())));
    let (b_slot, b_drops) = every(&rt, "b", |_| {});
    b.set(b_slot);
    // one pass: a, then b (due in it, so crymbleui runs it though a cancelled it)
    assert_eq!(fake::event(&rt, a_slot, &[]), 1);
    assert_eq!(b_drops.get(), 0, "kept: crymbleui may still run it in this pass");
    assert_eq!(fake::event(&rt, b_slot, &[]), 1);
    assert_eq!(rt.state().log, ["a", "b"]);
    assert_eq!((b_drops.get(), a_drops.get()), (1, 0), "dropped after its last run");
    assert_eq!(fake::build(&rt), 0);
    assert_eq!((rt.timers().pending(), b_drops.get()), (1, 1), "once");
}

#[test]
fn a_timer_cancelled_by_another_block_and_not_run_drops_at_the_next_callback_that_is_no_command_block() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let b = Rc::new(Cell::new(0));
    let bb = b.clone();
    let (a_slot, _) = every(&rt, "a", move |_| release(mine(2, bb.get())));
    let (b_slot, b_drops) = every(&rt, "b", |_| {});
    b.set(b_slot);
    assert_eq!(fake::event(&rt, a_slot, &[]), 1);
    assert_eq!(fake::event(&rt, a_slot, &[]), 1, "another command block: still kept");
    assert_eq!(b_drops.get(), 0);
    assert_eq!(fake::build(&rt), 0, "a build: no pass of crymbleui runs now");
    assert_eq!((rt.timers().pending(), b_drops.get()), (1, 1));
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(b_drops.get(), 1, "once");
}

#[test]
fn a_timer_of_another_app_frees_nothing_there() {
    let rt = Runtime::new(S::default());
    let other = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::build(&other), 0);
    let (slot, drops) = every(&rt, "a", |_| {});
    let (other_slot, other_drops) = every(&other, "b", |_| {});
    assert_eq!(slot, other_slot, "the same slot and id in both");
    rt.state_mut().stop = Some(Timer::new(7, other_slot, &other.space()));
    assert_eq!(fake::event(&rt, 0, &[]), 1, "the action cancels the other app's timer");
    assert_eq!((rt.timers().pending(), drops.get()), (1, 0), "this app's block kept");
    assert_eq!(fake::event(&rt, slot, &[]), 1, "and it still runs");
    let ended = Timer::new(7, other_slot, &other.space());
    drop(other);
    assert_eq!(other_drops.get(), 1);
    rt.state_mut().stop = Some(ended);
    assert_eq!(fake::event(&rt, 0, &[]), 1, "an ended app's timer: nothing either");
    assert_eq!((rt.timers().pending(), drops.get()), (1, 0));
    rt.state_mut().stop = Some(Timer::new(7, slot, &rt.space()));
    assert_eq!(fake::event(&rt, 0, &[]), 1);
    assert_eq!((rt.timers().pending(), drops.get()), (0, 1), "its own timer frees it");
}

#[test]
fn the_runtime_dropped_drops_every_kept_block_once() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let (a, a_drops) = every(&rt, "a", |_| {});
    let (_, b_drops) = every(&rt, "b", |_| {});
    assert_eq!(fake::event(&rt, a, &[]), 1);
    drop(rt);
    assert_eq!((a_drops.get(), b_drops.get()), (1, 1));
}

// A Timer in a guard that cancels it when it drops
struct Cancels(Option<Timer>);

impl Drop for Cancels {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() {
            t.cancel();
        }
    }
}

#[derive(Default)]
struct Holds {
    guard: Option<Cancels>,
}

impl App for Holds {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack();
    }
}

// The app's end: its command space goes before its state (`Runtime`'s field order), so a Timer the state cancels when
// it drops - or a block does - finds its app ended and stops nothing; no panic, each block dropped once
#[test]
fn a_state_and_a_block_that_cancel_their_timers_when_they_drop_end_with_their_app() {
    let rt = Runtime::new(Holds::default());
    assert_eq!(fake::build(&rt), 0);
    let block = |guard: Dropped| -> crate::app::Action<Holds> {
        Box::new(move |_: &mut State<'_, Holds>, _| {
            let _g = &guard;
        })
    };
    let (a_drops, a) = counter();
    let a = rt.timers().add_every(block(a));
    let (b_drops, b) = counter();
    let b = rt.timers().add_every(block(b));
    // the state's guard cancels a's timer, a third block's guard b's
    rt.state_mut().guard = Some(Cancels(Some(Timer::new(1, a, &rt.space()))));
    let cancels_b = Cancels(Some(Timer::new(2, b, &rt.space())));
    rt.timers().add_every(Box::new(move |_: &mut State<'_, Holds>, _| {
        let _g = &cancels_b;
    }));
    drop(rt);
    assert_eq!((a_drops.get(), b_drops.get()), (1, 1));
}
