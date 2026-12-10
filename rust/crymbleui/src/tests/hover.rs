// Hover and user data above the boundary (a fake library, no window; under Miri too): `.user_data(..)` closes its
// element with the handle slot where it is given (never its own slot) and takes the build's next place, once however
// often it is given; `.handle()` after it answers that place; the pairs are kept by place for the build, the last key
// given wins, and a handle answers them while its build is live, in a callback of its app; an app without user data
// keeps no table; a matrix's cell takes neither user data nor `on_hover_change`; `hovered_widget` is the handle call
// 0x8000_0006 with no arguments.

use super::decode::{panic_text, tree};
use crate::app::Runtime;
use crate::boundary::fake;
use crate::widget::{Button, Text};
use crate::{App, Commands, Grid, Handle, Ui};
use std::cell::Cell;

struct F(fn(&mut Ui<F>));
impl App for F {
    fn build(&self, ui: &mut Ui<Self>) {
        (self.0)(ui)
    }
}

#[test]
fn user_data_closes_its_element_with_the_handle_slot_once_and_takes_the_builds_next_place() {
    thread_local!(static PLACES: Cell<[u32; 3]> = const { Cell::new([9; 3]) });
    let (t, bytes, _) = tree(F(|ui| {
        ui.window("W", 200, 100).children(|ui| {
            ui.button("A").user_data(&[("hover_text", "a")]).action(|_| {});
            let b = ui
                .button("B")
                .user_data(&[("k", "1")])
                .user_data(&[(String::from("k"), String::from("2"))])
                .action(|_| {})
                .handle();
            let c = ui.text("C").handle();
            let d = ui.button("D").action(|_| {}).handle();
            PLACES.set([b.index, c.index, d.index]);
            c.set_text("c");
        });
    }));
    assert_eq!(
        PLACES.get(),
        [1, 2, 3],
        "A is place 0; B one place however often given, then C and D"
    );
    assert_eq!(
        t,
        "window#14 \"W\" 200 100\n  button#16 \"A\" &handle &block=@0\n  button#16 \"B\" &handle &block=@1\n  text#15 \"C\" &handle\n  \
         button#16 \"D\" &block=@2 &handle\nwrite #2 Text.text=\"c\"\n"
    );
    assert_eq!(
        bytes.iter().filter(|&&b| b == crate::handle::HANDLE).count(),
        4,
        "one handle slot each: {bytes:?}"
    );
}

// The pairs of the live build, read through its handles in a callback of its app: none in the build that writes them
// (their widget is not made yet), none through an earlier build's handle once a later build is live (an action of
// build 2 reading build 1's); a key given twice answers the last
#[test]
fn a_handle_answers_its_builds_user_data_while_that_build_is_live() {
    thread_local!(static SEEN: std::cell::RefCell<Vec<Option<String>>> = const { std::cell::RefCell::new(Vec::new()) });
    thread_local!(static KEPT: Cell<Option<Handle<Button>>> = const { Cell::new(None) });
    struct U(Cell<u32>);
    impl App for U {
        fn build(&self, ui: &mut Ui<Self>) {
            self.0.set(self.0.get() + 1);
            let g = self.0.get();
            ui.button("B")
                .user_data(&[("k", format!("v{g}").as_str()), ("x", "1"), ("k", "last")])
                .action(|_| {});
            let h = ui.button("H").user_data(&[("k", "h")]).action(|_| {}).handle();
            SEEN.with(|s| s.borrow_mut().push(h.user_data("k")));
            if let Some(old) = KEPT.get() {
                SEEN.with(|s| s.borrow_mut().push(old.user_data("k")));
            }
            let older = KEPT.replace(Some(h));
            if let Some(old) = older {
                // build 1's handle, read in an action of build 2 once build 2 is live
                ui.button("Old")
                    .action(move |_| SEEN.with(|s| s.borrow_mut().push(old.user_data("k"))));
            }
            ui.button("Read").action(move |_| {
                SEEN.with(|s| {
                    let mut s = s.borrow_mut();
                    s.push(h.user_data("k"));
                    s.push(h.user_data("x"));
                    s.push(h.user_data("nope"));
                });
            });
        }
    }
    let rt = Runtime::new(U(Cell::new(0)));
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 2, &[]), 0); // Read's action
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 3, &[]), 0); // Read's action (Old's is 2)
    assert_eq!(fake::event(&rt, 2, &[]), 0); // Old's
    let seen = SEEN.with(|s| s.take());
    let s = |v: &str| Some(v.to_string());
    assert_eq!(
        seen,
        [
            None,   // build 1's own, in build 1
            s("h"), // live: build 1
            None,   // no x on H
            None,   // no such key
            None,   // build 2's own, in build 2
            s("h"), // build 1's handle in build 2: build 1 is still live there
            s("h"), // build 2 live
            None,
            None,
            None, // build 1's handle once build 2 is live: an older build's answers none
        ]
    );
    // outside a callback of its app: none
    assert_eq!(KEPT.get().unwrap().user_data("k"), None);
}

#[test]
fn a_key_given_twice_answers_the_last_as_a_crystal_hash_literal() {
    thread_local!(static GOT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) });
    struct U;
    impl App for U {
        fn build(&self, ui: &mut Ui<Self>) {
            let h = ui
                .button("B")
                .user_data(&[("k", "first"), ("k", "last")])
                .action(|_| {})
                .handle();
            ui.button("Read").action(move |_| GOT.set(h.user_data("k")));
        }
    }
    let rt = Runtime::new(U);
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 1, &[]), 0); // Read's action
    assert_eq!(GOT.take().as_deref(), Some("last"));
}

// An app without user data keeps no table: each build pays one flag test; a build after one with user data clears it
#[test]
fn an_app_without_user_data_keeps_no_table_and_a_later_build_without_clears_it() {
    struct U(Cell<u32>);
    impl App for U {
        fn build(&self, ui: &mut Ui<Self>) {
            self.0.set(self.0.get() + 1);
            if self.0.get() == 2 {
                ui.button("B").user_data(&[("k", "v")]).action(|_| {});
            } else {
                ui.button("B").action(|_| {});
            }
        }
    }
    let rt = Runtime::new(U(Cell::new(0)));
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(rt.user_data_kept(), (0, 0), "no table");
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(rt.user_data_kept(), (2, 1), "build 2's, one element");
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(rt.user_data_kept(), (3, 0), "build 3 has none: cleared");
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(rt.user_data_kept(), (3, 0), "nothing to replace: untouched");
}

// `hovered_widget()`: the handle call 0x8000_0006 with no arguments; outside a callback of an app none, no call
#[test]
fn hovered_widget_is_a_handle_call_without_arguments() {
    struct T;
    impl App for T {
        fn build(&self, ui: &mut Ui<Self>) {
            ui.text("t");
            self.hovered_widget();
        }
    }
    let rt = Runtime::new(T);
    fake::LAST_CALL.with(|c| c.borrow_mut().take());
    assert_eq!(fake::build(&rt), -1, "the fake library refuses the call");
    assert_eq!(
        fake::LAST_CALL.with(|c| c.borrow_mut().take()),
        Some((0x8000_0006, vec![]))
    );
    assert_eq!(T.hovered_widget(), None);
    assert_eq!(fake::LAST_CALL.with(|c| c.borrow_mut().take()), None);
}

// A matrix's cell is written outside every build: user data (its element a handle of the build) and `on_hover_change`
// (a statement) are named panics there
struct Cells(&'static str);
impl Grid<Celled> for Cells {
    fn row_count(&self) -> usize {
        1
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _: usize, _: usize, ui: &mut Ui<Celled>) {
        if self.0 == "user data" {
            ui.button("c").user_data(&[("k", "v")]).action(|_| {});
        } else {
            ui.hstack().children(|ui| {
                ui.on_hover_change(|_| {});
                ui.text("c");
            });
        }
    }
}
struct Celled(Cells);
impl App for Celled {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.virtual_matrix(|s| &s.0);
    }
}

#[test]
fn a_matrixs_cell_takes_neither_user_data_nor_on_hover_change() {
    for (what, why) in [
        (
            "user data",
            "`.user_data` is given in `build`: its element becomes a handle of the build, and a matrix's cell is written \
             when crymbleui asks, outside the build",
        ),
        (
            "hook",
            "a statement (`on_hover_change`) is written in `build` only, not in a matrix's cell",
        ),
    ] {
        let rt = Runtime::new(Celled(Cells(what)));
        assert_eq!(fake::build(&rt), 0);
        assert_eq!(fake::grid(&rt, 0, 0, 0).0, -1, "{what}");
        let m = panic_text(&rt.take_failure().unwrap());
        assert!(m.contains(why), "{what}: {m}");
    }
}

// user_data on a Text: crymbleui's text takes none, so the builder has no such method (a compile error, not a refusal)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn only_the_builders_crymbleui_gives_user_data_have_it() {
    let code = crate::generator::generate(super::decode::VOCAB).unwrap();
    let n = code
        .matches("pub fn user_data(mut self, v: &[(impl AsRef<str>, impl AsRef<str>)]) -> Self")
        .count();
    assert_eq!(n, 2, "button and text_input (one builder for both overloads)");
    let _: Option<Handle<Text>> = None;
}

// A composite's own build writes `on_hover_change`: refused by name, as every statement there (crymbleui's container
// class has none)
struct Hovered;
impl crate::Wire for Hovered {
    const NAME: Option<&'static str> = Some("Hovered");
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut crate::Reader<'_>) -> Self {
        unreachable!("a composite's data is not read back")
    }
}
impl crate::Composite for Hovered {
    fn build<S: 'static>(self, at: crate::Slot<S>) -> crate::Placed {
        at.hstack().children(|ui| {
            ui.on_hover_change(|_| {});
            ui.text("h");
        })
    }
}

#[test]
fn on_hover_change_inside_a_composites_build_is_refused_by_name() {
    let rt = Runtime::new(F(|ui| ui.window("W", 100, 100).children(|ui| ui.compose(Hovered))));
    assert_eq!(fake::build(&rt), -1);
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "crymbleui: a statement (on_hover_change) inside a composite: crymbleui's composite (a container class's \
         `build`) has no on_hover_change; write it in the app's build"
    );
}

// The same statement refused inside a composite and caught around itself alone: it leaves nothing open (its block is
// registered - and refused - before its op is written, as `on_closed`'s), so the composite goes on and places what
// follows, and no hook is kept
struct CaughtHover;
impl crate::Wire for CaughtHover {
    const NAME: Option<&'static str> = Some("CaughtHover");
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut crate::Reader<'_>) -> Self {
        unreachable!("a composite's data is not read back")
    }
}
impl crate::Composite for CaughtHover {
    fn build<S: 'static>(self, at: crate::Slot<S>) -> crate::Placed {
        at.hstack().children(|ui| {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.on_hover_change(|_| {})));
            assert!(r.is_err(), "refused inside a composite");
            ui.text("h");
        })
    }
}

#[test]
fn on_hover_change_refused_and_caught_inside_a_composite_leaves_nothing_open() {
    let rt = Runtime::new(F(|ui| ui.window("W", 100, 100).children(|ui| ui.compose(CaughtHover))));
    assert_eq!(fake::build(&rt), 0, "the build goes on");
    assert_eq!(rt.timers().hooks(), 0, "no hook kept");
    let (t, _, _) = tree(F(|ui| ui.window("W", 100, 100).children(|ui| ui.compose(CaughtHover))));
    assert_eq!(
        t,
        "window#14 \"W\" 100 100\n  hstack#52 \"CaughtHover\"\n    text#15 \"h\"\n"
    );
}
