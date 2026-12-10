// Statements' hooks and function arguments through the trampolines as the library calls them (a fake table; under
// Miri): a hook kept across builds until the host tells it left (HOOKS_LEFT), never dropped while it runs, freed when
// its app ends; a function answered with its arguments from the live build's table, which the next build replaces; a
// function or a statement in a matrix's cell refused

use super::decode::panic_text;
use crate::app::{HOOK, HOOKS_LEFT, Runtime, hook_slot};
use crate::boundary::fake;
use crate::{App, Grid, Ui};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

// Counts its drops: a closure that captures one drops it with itself
struct Dropped(Rc<Cell<u32>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[derive(Default)]
struct H {
    log: Vec<String>,
    // the builds that set the hook (by their number, from 1)
    hook_in: Vec<u32>,
    builds: Cell<u32>,
    summary: bool,
    // the drops of the hooks and of the summaries made
    hook_drops: Rc<Cell<u32>>,
    summary_drops: Rc<Cell<u32>>,
    // what a hook does besides logging: tell the hooks of these slots left (the host's HOOKS_LEFT, inside it)
    left_inside: Option<Vec<u32>>,
    // whether a hook fires itself again while it runs (`fire_inside`)
    fire_inside: bool,
    boom: bool,
    in_cell: &'static str,
}

impl App for H {
    fn build(&self, ui: &mut Ui<Self>) {
        let g = self.builds.get() + 1;
        self.builds.set(g);
        ui.vstack().children(|ui| {
            if self.hook_in.contains(&g) {
                let guard = Dropped(self.hook_drops.clone());
                ui.on_closed(move |s| {
                    let _g = &guard;
                    s.log.push(format!("hook{g}"));
                    assert!(!s.boom, "the hook fails on purpose");
                    if let Some(slots) = s.left_inside.take() {
                        s.log.push(format!("left inside, {} kept", tell_left(&slots)));
                    }
                    if s.fire_inside {
                        fire_inside();
                    }
                });
            }
            if self.summary {
                let guard = Dropped(self.summary_drops.clone());
                ui.combo_box_items(&["a", "b", "c"], &BTreeSet::from([0, 2]))
                    .summary(move |set| {
                        let _g = &guard;
                        format!("{} of 3 (build {g})", set.len())
                    });
            }
            if !self.in_cell.is_empty() {
                ui.virtual_matrix(|s: &H| s as &dyn Grid<H>);
            }
        });
    }
}

// One cell, writing what `in_cell` names
impl Grid<H> for H {
    fn row_count(&self) -> usize {
        1
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _row: usize, _col: usize, ui: &mut Ui<H>) {
        match self.in_cell {
            "summary" => {
                ui.combo_box_items(&["a"], &BTreeSet::new()).summary(|_| String::new());
            }
            _ => ui.on_closed(|_| {}),
        }
    }
}

thread_local! {
    // the runtime a hook tells HOOKS_LEFT to from inside (the host would, at a build inside it)
    static RT: std::cell::RefCell<Option<std::rc::Weak<crate::app::Timers<H>>>> = const { std::cell::RefCell::new(None) };
}

// The hooks of `slots` told left, from inside a running hook: the hooks still kept
fn tell_left(slots: &[u32]) -> usize {
    let t = RT
        .with(|r| r.borrow().as_ref().and_then(std::rc::Weak::upgrade))
        .expect("a runtime");
    t.hooks_left(&mut crate::Reader::new(&left(slots)));
    t.hooks()
}

// The first hook fired again from inside a running hook, straight into the hook space (through the `event` callback a
// nested event would stop at the state's borrow first)
fn fire_inside() {
    let t = RT
        .with(|r| r.borrow().as_ref().and_then(std::rc::Weak::upgrade))
        .expect("a runtime");
    t.fire_hook_on(HOOK, &mut H::default());
}

// HOOKS_LEFT's payload: the count, each slot
fn left(slots: &[u32]) -> Vec<u8> {
    let mut p = (slots.len() as u32).to_le_bytes().to_vec();
    slots.iter().for_each(|s| p.extend(s.to_le_bytes()));
    p
}

fn failure(rt: &Runtime<H>) -> String {
    rt.take_failure().map(|p| panic_text(&p)).unwrap_or_default()
}

#[test]
fn a_hook_set_by_one_build_runs_after_later_builds_until_the_host_tells_it_left() {
    let rt = Runtime::new(H {
        hook_in: vec![1],
        ..H::default()
    });
    for _ in 0..3 {
        assert_eq!(fake::build(&rt), 0);
    }
    assert_eq!(rt.timers().hooks(), 1);
    assert_eq!(
        fake::event(&rt, HOOK, &[]),
        1,
        "a hook that writes the state: a rebuild"
    );
    assert_eq!(fake::event(&rt, HOOK, &[]), 1);
    assert_eq!(rt.state().log, ["hook1", "hook1"]);
    let drops = rt.state().hook_drops.clone();
    assert_eq!(drops.get(), 0);
    assert_eq!(fake::event(&rt, HOOKS_LEFT, &left(&[HOOK])), 0);
    assert_eq!((rt.timers().hooks(), drops.get()), (0, 1), "told left: dropped at once");
    // one fired after it left is a failure (the host fires only what crymbleui holds)
    assert_eq!(fake::event(&rt, HOOK, &[]), -1);
    assert!(failure(&rt).contains("hook 0 fired, but it is not kept (it left before)"));
}

#[test]
fn each_build_that_sets_it_adds_a_hook_and_the_one_told_left_alone_is_freed() {
    let rt = Runtime::new(H {
        hook_in: vec![1, 2, 3, 4],
        ..H::default()
    });
    for _ in 0..3 {
        assert_eq!(fake::build(&rt), 0);
    }
    let drops = rt.state().hook_drops.clone();
    assert_eq!(rt.timers().hooks(), 3);
    assert_eq!(fake::event(&rt, HOOKS_LEFT, &left(&[HOOK, HOOK | 1])), 0);
    assert_eq!((rt.timers().hooks(), drops.get()), (1, 2));
    assert_eq!(fake::event(&rt, HOOK | 2, &[]), 1);
    assert_eq!(rt.state().log, ["hook3"]);
    // the freed slots are reused (the hook space stays small)
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(rt.timers().hooks(), 2);
    drop(rt);
    assert_eq!(drops.get(), 4, "the app ended: every hook dropped with it");
}

#[test]
fn a_hook_told_left_while_it_runs_is_dropped_once_it_returns() {
    let rt = Runtime::new(H {
        hook_in: vec![1],
        left_inside: Some(vec![HOOK]),
        ..H::default()
    });
    assert_eq!(fake::build(&rt), 0);
    RT.with(|r| *r.borrow_mut() = Some(Rc::downgrade(&rt.timers_rc())));
    let drops = rt.state().hook_drops.clone();
    assert_eq!(fake::event(&rt, HOOK, &[]), 1);
    assert_eq!(
        rt.state().log,
        ["hook1", "left inside, 1 kept"],
        "its place held while it runs"
    );
    assert_eq!(
        (rt.timers().hooks(), drops.get()),
        (0, 1),
        "dropped after it returned, its place free"
    );
    RT.with(|r| *r.borrow_mut() = None);
}

#[test]
fn a_hook_that_panics_poisons_the_app_and_is_freed() {
    let rt = Runtime::new(H {
        hook_in: vec![1],
        boom: true,
        ..H::default()
    });
    assert_eq!(fake::build(&rt), 0);
    let drops = rt.state().hook_drops.clone();
    assert_eq!(fake::event(&rt, HOOK, &[]), -1);
    assert!(failure(&rt).contains("the hook fails on purpose"));
    assert_eq!((rt.timers().hooks(), drops.get()), (0, 1));
    assert_eq!(fake::event(&rt, HOOK, &[]), -1, "poisoned: nothing runs");
}

#[test]
fn a_function_answers_its_arguments_from_the_live_builds_table_which_the_next_build_replaces() {
    let rt = Runtime::new(H {
        summary: true,
        ..H::default()
    });
    assert_eq!(fake::build(&rt), 0);
    let drops = rt.state().summary_drops.clone();
    let set = [2, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0]; // {0, 2}
    let (rc, a) = fake::answer(&rt, 0, &set);
    assert_eq!(rc, 0);
    assert_eq!(a, [&[16u8, 0, 0, 0][..], b"2 of 3 (build 1)"].concat());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(drops.get(), 1, "the build replaced: its function dropped");
    assert_eq!(
        fake::answer(&rt, 0, &[0, 0, 0, 0]).1,
        [&[16u8, 0, 0, 0][..], b"0 of 3 (build 2)"].concat()
    );
    assert_eq!(fake::answer(&rt, 1, &set).0, -1);
    assert!(failure(&rt).contains("function 1 is not of the current build (it has 1)"));
    drop(rt);
    assert_eq!(drops.get(), 2);
}

#[test]
fn a_matrixs_cell_takes_neither_a_function_nor_a_statement() {
    for (what, why) in [
        (
            "summary",
            "cell (0, 0) placed a function argument (`summary:`): a cell keeps actions only",
        ),
        (
            "hook",
            "a statement (`on_closed`) is written in `build` only, not in a matrix's cell",
        ),
    ] {
        let rt = Runtime::new(H {
            in_cell: what,
            ..H::default()
        });
        assert_eq!(fake::build(&rt), 0);
        assert_eq!(fake::grid(&rt, 0, 0, 0).0, -1, "{what}");
        assert!(failure(&rt).contains(why), "{what}");
    }
}

#[test]
fn hooks_left_naming_no_hooks_slot_or_a_hook_not_kept_fail_the_app() {
    for (slots, why) in [
        (vec![5], "crymbleui: 0x5 left, which is no hook's slot"),
        (vec![HOOK | 7], "crymbleui: hook 7 left, but it is not kept"),
    ] {
        let rt = Runtime::new(H {
            hook_in: vec![1],
            ..H::default()
        });
        assert_eq!(fake::build(&rt), 0);
        assert_eq!(fake::event(&rt, HOOKS_LEFT, &left(&slots)), -1, "{why}");
        assert!(failure(&rt).contains(why), "{why}");
        assert_eq!(rt.timers().hooks(), 1, "the kept hook untouched: {why}");
    }
}

#[test]
fn a_hook_fired_while_it_runs_fails_the_app_and_is_freed() {
    let rt = Runtime::new(H {
        hook_in: vec![1],
        fire_inside: true,
        ..H::default()
    });
    assert_eq!(fake::build(&rt), 0);
    RT.with(|r| *r.borrow_mut() = Some(Rc::downgrade(&rt.timers_rc())));
    let drops = rt.state().hook_drops.clone();
    assert_eq!(fake::event(&rt, HOOK, &[]), -1);
    assert!(failure(&rt).contains("crymbleui: hook 0 fired while it runs"));
    assert_eq!((rt.timers().hooks(), drops.get()), (0, 1));
    RT.with(|r| *r.borrow_mut() = None);
}

#[test]
fn the_hook_space_ends_below_the_apps_start() {
    assert_eq!(hook_slot(0), HOOK);
    assert_eq!(hook_slot((1 << 30) - 2), 0xFFFF_FFFE);
    for i in [(1 << 30) - 1, 1 << 30] {
        let p = std::panic::catch_unwind(|| hook_slot(i)).expect_err("no hook's slot");
        assert!(panic_text(&p).contains("crymbleui: 2^30 hooks"), "{i}");
    }
}

// A composite whose build panics, the panic caught by the app around `ui.compose` (Crystal's `rescue`): the build fails
// naming the element the panic left open, and the app's own `on_closed` after it is the app's, not one inside a
// composite (the count of the composites being built is back)
crate::data! { struct Boom { n: i32 = 0 } }

impl crate::Composite for Boom {
    fn build<S: 'static>(self, at: crate::Slot<'_, S>) -> crate::Placed<'_> {
        at.vstack().children(|_| panic!("the composite fails on purpose"))
    }
}

struct Rescues;

impl App for Rescues {
    fn build(&self, ui: &mut Ui<Self>) {
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.compose(Boom::default())));
        assert!(caught.is_err(), "the composite's build panics");
        ui.on_closed(|_| {});
        ui.vstack().children(|_| {});
    }
}

#[test]
fn after_a_composites_build_panicked_and_the_app_caught_it_its_own_on_closed_is_the_apps() {
    let rt = Runtime::new(Rescues);
    let rc = fake::build(&rt);
    let text = rt.take_failure().map(|p| panic_text(&p)).unwrap_or_default();
    assert_eq!(rc, -1);
    assert!(
        text.starts_with("crymbleui: a panic left an element open: `vstack`, in the composite `Boom`;"),
        "{text}"
    );
    assert_eq!(rt.timers().hooks(), 1, "the app's hook registered");
}
