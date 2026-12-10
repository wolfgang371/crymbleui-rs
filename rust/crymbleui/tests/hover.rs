// Hover through the real library, headless (public API only): `on_hover_change` runs whenever crymbleui derives the
// hover - the pointer onto a widget, from one to another, a rebuild under a still pointer (once, with the new build's
// widget), not on an advance -, `hovered_widget` answers the handle the build gave an element with user data, and its
// `user_data` reads the pairs (a key given twice: the last); set by one build only it keeps running, set again the
// newest runs and the replaced ones drop (each closure counted when it drops: none leaked); two apps one after the
// other each read their own; a hover target that does not resolve panics with the reason.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::widget::Button;
use crymbleui::{App, Commands, Handle, Ui};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// Counts its drops: a closure that captures one drops it with itself
struct Dropped(Rc<Cell<u32>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[derive(Default)]
struct Hovering {
    // the builds (from 1) that set on_hover_change; empty: every build
    hook_in: Vec<u32>,
    clicks: i32,
    show_b: bool,
    builds: Cell<u32>,
    // what each hook saw: the build that set it, the hovered widget's hover_text ("-": none, "nil": nothing hovered)
    log: RefCell<Vec<String>>,
    drops: Rc<Cell<u32>>,
    // the handle `.user_data(..).handle()` gave X, and whether hovered_widget answered the same place for it
    x: Cell<Option<Handle<Button>>>,
}

impl App for Hovering {
    fn build(&self, ui: &mut Ui<Self>) {
        let g = self.builds.get() + 1;
        self.builds.set(g);
        ui.window("Hover", 600, 400).children(|ui| {
            ui.vstack().spacing(10.0).padding(10.0).children(|ui| {
                ui.text(format!("Clicks: {}", self.clicks)).id("clicks");
                ui.button("Increment Counter")
                    .id("inc")
                    .user_data(&[("hover_text", "Click to increment the counter")])
                    .action(|s| s.clicks += 1);
                if self.show_b {
                    ui.button("B")
                        .id("b")
                        .user_data(&[("hover_text", "first"), ("other", "o"), ("hover_text", "b")])
                        .action(|_| {});
                }
                ui.button("C").id("c").action(|_| {});
                let x = ui
                    .button("X")
                    .id("x")
                    .user_data(&[("hover_text", "x")])
                    .action(|_| {})
                    .handle();
                self.x.set(Some(x));
            });
            let status = ui.statusbar().text("Ready").id("status").handle();
            if self.hook_in.is_empty() || self.hook_in.contains(&g) {
                let guard = Dropped(self.drops.clone());
                ui.on_hover_change(move |s| {
                    let _g = &guard;
                    let w = s.hovered_widget();
                    let text = w.and_then(|w| w.user_data("hover_text"));
                    let seen = match (w, &text) {
                        (None, _) => "nil".to_string(),
                        (Some(_), None) => "-".to_string(),
                        (Some(_), Some(t)) => t.clone(),
                    };
                    s.log.borrow_mut().push(format!("{g}:{seen}"));
                    status.set_text(text.as_deref().unwrap_or("Ready"));
                });
            }
        });
    }
}

fn take(ui: &Headless<Hovering>) -> Vec<String> {
    std::mem::take(&mut *ui.state().log.borrow_mut())
}

#[test]
fn on_hover_change_runs_as_crymbleui_derives_the_hover_and_reads_the_hovered_widgets_user_data() {
    testing::run(|| {
        let mut ui = Headless::new(Hovering {
            show_b: true,
            ..Hovering::default()
        })
        .unwrap();
        assert_eq!(take(&ui), Vec::<String>::new(), "no pointer yet");
        assert_eq!(
            ui.counters().builds,
            2,
            "the start builds twice, as a Crystal app's does"
        );
        assert_eq!(ui.text("status"), "Ready");
        ui.hover("inc");
        assert_eq!(take(&ui), ["2:Click to increment the counter"]);
        assert_eq!(ui.text("status"), "Click to increment the counter");
        ui.hover("b");
        assert_eq!(take(&ui), ["2:b"], "a key given twice: the last");
        ui.hover("c");
        assert_eq!(take(&ui), ["2:-"], "no user data");
        assert_eq!(ui.text("status"), "Ready");
        ui.hover("inc");
        take(&ui);
        ui.click("inc"); // no move: its rebuild fires it once, under the still pointer, with the new build's widget
        assert_eq!(take(&ui), ["3:Click to increment the counter"]);
        assert_eq!(ui.text("clicks"), "Clicks: 1");
        assert_eq!(ui.text("status"), "Click to increment the counter");
        ui.advance(std::time::Duration::from_millis(500));
        assert_eq!(take(&ui), Vec::<String>::new(), "nothing moved under the pointer");
        // the hovered widget removed by a rebuild: once, with what now lies under the pointer
        ui.hover("b");
        take(&ui);
        ui.state_mut().show_b = false;
        assert_eq!(take(&ui), ["4:-"], "C moved up under the pointer");
        assert_eq!(ui.counters().builds, 4);
    });
}

#[test]
fn hovered_widget_answers_the_handle_the_build_gave_an_element_with_user_data() {
    #[derive(Default)]
    struct Same {
        inner: Hovering,
        same: RefCell<Vec<bool>>,
    }
    impl App for Same {
        fn build(&self, ui: &mut Ui<Self>) {
            ui.window("Same", 300, 200).children(|ui| {
                let x = ui.button("X").id("x").user_data(&[("k", "v")]).action(|_| {}).handle();
                ui.button("Y").id("y").action(|_| {});
                ui.on_hover_change(move |s| {
                    let h = s.hovered_widget();
                    let same = h.map(|h| format!("{h:?}")) == Some(format!("{x:?}").replace("Button", "Widget"));
                    s.same.borrow_mut().push(same);
                    assert_eq!(
                        x.user_data("k").as_deref(),
                        Some("v"),
                        "read through `.handle()`'s handle"
                    );
                });
            });
            let _ = &self.inner;
        }
    }
    testing::run(|| {
        let mut ui = Headless::new(Same::default()).unwrap();
        ui.hover("x");
        ui.hover("y");
        assert_eq!(*ui.state().same.borrow(), [true, false]);
    });
}

#[test]
fn set_by_one_build_only_it_keeps_running_set_again_the_replaced_drop_and_none_leaks() {
    testing::run(|| {
        let drops = Rc::new(Cell::new(0));
        let mut ui = Headless::new(Hovering {
            hook_in: vec![1],
            drops: drops.clone(),
            ..Hovering::default()
        })
        .unwrap();
        for _ in 0..3 {
            ui.state_mut().clicks += 1;
        }
        ui.hover("inc");
        assert_eq!(
            take(&ui),
            ["1:Click to increment the counter"],
            "build 1's hook, build 5's widget"
        );
        assert_eq!(drops.get(), 0, "never replaced: kept");
        drop(ui);
        assert_eq!(drops.get(), 1, "the app's end drops it");

        let drops = Rc::new(Cell::new(0));
        let mut ui = Headless::new(Hovering {
            drops: drops.clone(),
            ..Hovering::default()
        })
        .unwrap();
        for _ in 0..10 {
            ui.state_mut().clicks += 1;
        }
        assert_eq!(drops.get(), 11, "each build after the first replaced the last's");
        ui.hover("inc");
        assert_eq!(take(&ui), ["12:Click to increment the counter"], "the newest runs");
        drop(ui);
        assert_eq!(drops.get(), 12);
    });
}

#[test]
fn two_apps_one_after_the_other_each_read_their_own() {
    testing::run(|| {
        for round in 0..2 {
            let mut ui = Headless::new(Hovering {
                show_b: round == 1,
                ..Hovering::default()
            })
            .unwrap();
            ui.hover(if round == 1 { "b" } else { "inc" });
            let want = if round == 1 {
                "2:b"
            } else {
                "2:Click to increment the counter"
            };
            assert_eq!(take(&ui), [want], "round {round}");
            // a handle read outside a callback of its app: none
            let x = ui.state().x.get().unwrap();
            assert_eq!(x.user_data("hover_text"), None, "outside a callback");
        }
    });
}

#[test]
fn a_hover_target_that_does_not_resolve_panics_with_the_reason() {
    testing::run(|| {
        let mut ui = Headless::new(Hovering::default()).unwrap();
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.hover("nope"))).unwrap_err();
        let msg = p
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| p.downcast_ref::<&str>().copied())
            .unwrap_or_default();
        assert!(msg.contains("\"nope\""), "{msg}");
    });
}
