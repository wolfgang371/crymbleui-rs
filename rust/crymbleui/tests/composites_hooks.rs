// Composites beside function arguments and statements, through the real library, headless (public API only): a
// composite whose element places a combo box with `summary:` (asked and shown, every build's own); `on_closed` written
// by a composite's own build - in its children, or in a panel it places - refused by name, as Crystal's container class
// has no `on_closed` (it is the App's), while the app's own `on_closed` beside a composite, and a panel's with a
// composite inside the panel, stay the app's and the panel's; and two apps one after the other, each with hooks, a
// custom widget named by its type and composites: nothing of the first reaches the second.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, BoxConstraints, Composite, CustomWidget, Painter, Placed, Reader, Rect, Size, Slot, Ui, Wire};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

const VEGGIES: [&str; 5] = ["Carrot", "Pea", "Bean", "Kale", "Leek"];

crymbleui::data! {
    // a composite whose one element holds a combo box answering its collapsed text (`summary:`) from the selection
    struct Picker { picked: i32 = 0 }
}

impl Composite for Picker {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        let selected: BTreeSet<i32> = (0..self.picked).collect();
        let picked = self.picked;
        at.vstack().spacing(2.0).children(|ui| {
            ui.text("pick").id("pick");
            ui.combo_box_items(&VEGGIES, &selected)
                .id("veg")
                .width(280.0)
                .summary(move |set| {
                    // the build's own closure: it answers with what its build captured
                    if set.is_empty() {
                        "(none)".into()
                    } else {
                        format!("{} of {} (build of {picked})", set.len(), VEGGIES.len())
                    }
                });
        })
    }
}

// Where a composite's own build writes `on_closed`: nowhere, in its children, in a panel it places
#[derive(Clone, Copy, Default, PartialEq)]
enum Hook {
    #[default]
    None,
    Direct,
    InPanel,
}

// A composite whose build may write `on_closed`: its block would count its runs (a composite's closures see the state
// only as `State<S>`); `Wire` by hand, the counter is no data
struct Guard(Rc<Cell<u32>>, Hook);

impl Wire for Guard {
    const NAME: Option<&'static str> = Some("Guard");
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut Reader<'_>) -> Self {
        unreachable!("a composite's data is not read back")
    }
}

impl Composite for Guard {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        let runs = self.0.clone();
        at.hstack().children(|ui| {
            match self.1 {
                Hook::None => {}
                Hook::Direct => ui.on_closed(move |_| runs.set(runs.get() + 1)),
                Hook::InPanel => {
                    ui.window_panel("G", 10.0, 300.0, 100.0, 60.0).id("g").children(|ui| {
                        ui.on_closed(move |_| runs.set(runs.get() + 1));
                    });
                }
            }
            ui.text("guarded");
        })
    }
}

crymbleui::data! {
    // a custom widget named in the tree by its type
    struct Dot { r: f64 = 4.0 }
}

impl CustomWidget for Dot {
    fn measure(&self, c: BoxConstraints) -> Size {
        c.constrain(Size::new(self.r * 2.0, self.r * 2.0))
    }
    fn paint(&self, _: Rect, _: &mut Painter) {}
}

#[derive(Default)]
struct Mixed {
    picked: i32,
    // the composite `Guard` placed: in the window, or in the panel `tools`; where its own build writes on_closed
    guard_in_panel: bool,
    guard_hook: Hook,
    // the panel's own on_closed, and the app's (beside the composite)
    panel_hook: bool,
    app_hook: bool,
    guard_runs: Rc<Cell<u32>>,
    log: Vec<String>,
    builds: Cell<u32>,
}

impl App for Mixed {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        ui.window("Mixed", 500, 400).children(|ui| {
            ui.compose(Picker { picked: self.picked });
            ui.custom(Dot::default());
            if !self.guard_in_panel {
                ui.compose(Guard(self.guard_runs.clone(), self.guard_hook));
            }
            if self.app_hook {
                ui.on_closed(|s| s.log.push("app".into()));
            }
            ui.window_panel("Tools", 10.0, 200.0, 220.0, 120.0)
                .id("tools")
                .children(|ui| {
                    if self.panel_hook {
                        ui.on_closed(|s| s.log.push("panel".into()));
                    }
                    if self.guard_in_panel {
                        ui.compose(Guard(self.guard_runs.clone(), self.guard_hook));
                    }
                    ui.custom(Dot::default());
                });
        });
    }
}

fn shows<A: App>(ui: &mut Headless<A>, text: &str) -> bool {
    ui.text_log().iter().any(|(t, _)| t.ends_with(text))
}

fn quits<A: App>(ui: &Headless<A>) -> String {
    ui.tree().lines().next().unwrap_or_default().to_string()
}

#[test]
fn a_composite_placing_a_combo_box_with_summary_shows_its_answer_every_builds_own() {
    testing::run(|| {
        let mut ui = Headless::new(Mixed::default()).unwrap();
        assert!(shows(&mut ui, "(none)"), "the first build's answer shown");
        let asked = ui.counters().answers;
        assert!(asked > 0, "the host asked the composite's function");
        ui.state_mut().picked = 2;
        assert!(shows(&mut ui, "2 of 5 (build of 2)"), "the rebuild's answer shown");
        assert!(!shows(&mut ui, "(none)"), "the old build's answer is gone");
        ui.state_mut().picked = 4;
        assert!(shows(&mut ui, "4 of 5 (build of 4)"));
        assert!(ui.counters().answers > asked, "asked again after the rebuilds");
        let tree = ui.tree();
        assert!(tree.contains("\nWindow/Picker/veg\n"), "{tree}");
    });
}

const REFUSED: &str = "crymbleui: a statement (on_closed) inside a composite: crymbleui's composite (a container class's `build`) has no on_closed; write it in the app's build";

#[test]
fn on_closed_written_by_a_composites_own_build_is_refused_by_name_as_crystals_container_class_has_none() {
    testing::run(|| {
        for (hook, in_panel) in [(Hook::Direct, false), (Hook::InPanel, false), (Hook::Direct, true)] {
            let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                Headless::new(Mixed {
                    guard_hook: hook,
                    guard_in_panel: in_panel,
                    ..Mixed::default()
                })
            }));
            let p = failed.err().expect("the composite's build panicked");
            let msg = p
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| p.downcast_ref::<&str>().copied())
                .unwrap_or_default();
            assert_eq!(msg, REFUSED, "in panel {in_panel}");
        }
    });
}

#[test]
fn the_apps_on_closed_beside_a_composite_and_a_panels_with_a_composite_inside_stay_the_apps_and_the_panels() {
    testing::run(|| {
        let mut ui = Headless::new(Mixed {
            app_hook: true,
            ..Mixed::default()
        })
        .unwrap();
        ui.state_mut().picked = 1; // a rebuild: the newest build's hook is the app's
        ui.close();
        assert_eq!(ui.state().log, ["app"], "the app's on_closed ran instead of the quit");
        assert!(quits(&ui).ends_with(" quits 0"), "{}", quits(&ui));
        assert!(ui.tree().contains("\nWindow/Guard/guarded\n"), "{}", ui.tree());
        drop(ui);

        let mut ui = Headless::new(Mixed {
            guard_in_panel: true,
            panel_hook: true,
            ..Mixed::default()
        })
        .unwrap();
        ui.close_panel("tools");
        assert_eq!(ui.state().log, ["panel"], "the panel's on_closed ran");
        assert!(ui.present("tools"), "instead of its close");
        assert!(
            ui.tree().contains("\nWindow/tools/tools_content/Guard/guarded\n"),
            "{}",
            ui.tree()
        );
        // without the panel's own hook the panel closes itself: nothing runs
        ui.state_mut().panel_hook = false;
        ui.close_panel("tools");
        assert_eq!(ui.state().log, ["panel"]);
    });
}

// Counts its drops: a closure that captures one drops it with itself
struct Dropped(Rc<Cell<u32>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

struct Second {
    title: &'static str,
    picked: i32,
    log: Vec<String>,
    hook_drops: Rc<Cell<u32>>,
    guard_runs: Rc<Cell<u32>>,
}

impl Second {
    fn new(title: &'static str, picked: i32) -> Self {
        Second {
            title,
            picked,
            log: Vec::new(),
            hook_drops: Rc::default(),
            guard_runs: Rc::default(),
        }
    }
}

impl App for Second {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window(self.title, 400, 300).children(|ui| {
            let guard = Dropped(self.hook_drops.clone());
            let title = self.title;
            ui.window_panel("P", 10.0, 150.0, 200.0, 100.0).id("p").children(|ui| {
                ui.on_closed(move |s| {
                    let _g = &guard;
                    s.log.push(format!("panel of {title}"));
                });
                ui.custom(Dot::default());
            });
            ui.compose(Picker { picked: self.picked });
            ui.compose(Guard(self.guard_runs.clone(), Hook::None));
            let runs = self.guard_runs.clone();
            ui.on_closed(move |_| runs.set(runs.get() + 1));
            ui.custom(Dot::default());
        });
    }
}

#[test]
fn two_apps_one_after_the_other_each_with_hooks_names_and_composites_share_nothing() {
    testing::run(|| {
        let mut first = Headless::new(Second::new("First", 1)).unwrap();
        let first_runs = first.state().guard_runs.clone();
        let first_drops = first.state().hook_drops.clone();
        assert!(shows(&mut first, "1 of 5 (build of 1)"));
        first.close_panel("p");
        assert_eq!(first.state().log, ["panel of First"]);
        first.state_mut().picked = 3;
        assert!(shows(&mut first, "3 of 5 (build of 3)"));
        let first_tree = first.tree();
        drop(first);
        assert_eq!(first_runs.get(), 0);
        let made = first_drops.get();
        assert!(
            made >= 2,
            "every build's panel hook dropped, the last at the end: {made}"
        );

        let mut second = Headless::new(Second::new("Second", 2)).unwrap();
        let tree = second.tree();
        assert!(tree.starts_with("window 400x300 \"Second\" quits 0\n"), "{tree}");
        // the same names as the first app's tree: a type's name crossed again for this app
        assert_eq!(
            tree.lines().skip(1).collect::<Vec<_>>(),
            first_tree.lines().skip(1).collect::<Vec<_>>()
        );
        assert!(
            ["Window/Dot", "Window/p/p_content/Dot"]
                .iter()
                .all(|p| tree.lines().any(|l| l == *p)),
            "{tree}"
        );
        assert!(shows(&mut second, "2 of 5 (build of 2)"), "its own function answers");
        assert!(!shows(&mut second, "of 3)"));
        second.close_panel("p");
        assert_eq!(second.state().log, ["panel of Second"], "its own panel hook alone");
        second.close();
        assert_eq!(second.state().guard_runs.get(), 1, "its own on_closed");
        assert_eq!(first_runs.get(), 0, "nothing of the first app ran");
        assert_eq!(
            first_drops.get(),
            made,
            "nothing of the first app was kept or dropped again"
        );
    });
}
