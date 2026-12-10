// Statements and function arguments through the real library, headless (public API only): the window's `on_closed`
// runs instead of the quit, set by one build it runs after later builds, set again the newest runs; a panel's
// `on_closed` runs instead of its close while its build is live; `summary:` answers the closed box's text from the
// selection, every build's own; a summary that panics fails the act and poisons the app - each closure counted when
// it drops: none leaked, every replaced one dropped. `on_closed` written before the window (Crystal's `App#build` may
// write it there) is the app's.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, Commands, Ui};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

const VEGGIES: [&str; 5] = ["Carrot", "Pea", "Bean", "Kale", "Leek"];

// Counts its drops: a closure that captures one drops it with itself
struct Dropped(Rc<Cell<u32>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[derive(Default)]
struct Closing {
    // the builds (from 1) that set the window's on_closed; the panel's on_closed set in every build when `panel`
    app_hook_in: Vec<u32>,
    panel: bool,
    builds: Cell<u32>,
    // what the hooks ran, by the build that set them
    log: Vec<String>,
    selected: BTreeSet<i32>,
    boom: bool,
    // the summary asks for a timer (a command with a block)
    schedule: bool,
    hook_drops: Rc<Cell<u32>>,
    summary_drops: Rc<Cell<u32>>,
}

impl App for Closing {
    fn build(&self, ui: &mut Ui<Self>) {
        let g = self.builds.get() + 1;
        self.builds.set(g);
        ui.window("Closing", 500, 400).children(|ui| {
            if self.app_hook_in.contains(&g) {
                let guard = Dropped(self.hook_drops.clone());
                ui.on_closed(move |s| {
                    let _g = &guard;
                    s.log.push(format!("window {g}"));
                });
            }
            ui.window_panel("Tools", 10.0, 40.0, 200.0, 100.0)
                .id("tools")
                .children(|ui| {
                    if self.panel {
                        let guard = Dropped(self.hook_drops.clone());
                        ui.on_closed(move |s| {
                            let _g = &guard;
                            s.log.push(format!("panel {g}"));
                        });
                    }
                    ui.text("t");
                });
            let guard = Dropped(self.summary_drops.clone());
            let (boom, schedule) = (self.boom, self.schedule);
            ui.combo_box_items(&VEGGIES, &self.selected)
                .id("veg")
                .width(280.0)
                .summary(move |set| {
                    let _g = &guard;
                    assert!(!boom, "the summary fails on purpose");
                    if schedule {
                        Closing::default().after(std::time::Duration::from_millis(1), |s| s.log.push("late".into()));
                    }
                    if set.is_empty() {
                        "(none)".into()
                    } else {
                        format!("{} of {}", set.len(), VEGGIES.len())
                    }
                })
                .action(|s, set| s.selected = set);
        });
    }
}

fn shows(ui: &mut Headless<Closing>, text: &str) -> bool {
    ui.text_log().iter().any(|(t, _)| t.ends_with(text))
}

#[test]
fn the_windows_on_closed_runs_instead_of_the_quit_after_later_builds_and_the_newest_one_set_again() {
    testing::run(|| {
        let mut ui = Headless::new(Closing {
            app_hook_in: vec![1],
            ..Closing::default()
        })
        .unwrap();
        ui.click("veg"); // rebuilds (the popup)
        ui.press("Escape");
        let builds = ui.counters().builds;
        assert!(builds > 1, "{builds}");
        ui.close();
        assert!(
            ui.tree().starts_with("window 500x400 \"Closing\" quits 0\n"),
            "{}",
            ui.tree()
        );
        assert_eq!(ui.state().log, ["window 1"]);
        drop(ui);

        let mut ui = Headless::new(Closing {
            app_hook_in: (1..50).collect(),
            ..Closing::default()
        })
        .unwrap();
        for _ in 0..5 {
            ui.state_mut().selected.insert(1);
        }
        let g = ui.state().builds.get();
        ui.close();
        assert_eq!(ui.state().log, [format!("window {g}")], "the newest set");
        // the hook wrote the state: one build more, which replaced it
        assert_eq!(ui.state().builds.get(), g + 1);
        let drops = ui.state().hook_drops.clone();
        assert_eq!(drops.get(), g, "every replaced hook dropped");
        drop(ui);
        assert_eq!(drops.get(), g + 1, "the app ended: its hook dropped");
    });
}

#[test]
fn a_panels_on_closed_runs_instead_of_its_close_while_its_build_is_live() {
    testing::run(|| {
        let mut ui = Headless::new(Closing {
            panel: true,
            ..Closing::default()
        })
        .unwrap();
        let g = ui.state().builds.get();
        ui.close_panel("tools");
        assert_eq!(ui.state().log, [format!("panel {g}")]);
        assert!(ui.present("tools"), "it ran instead of the close");
        let set = ui.state().builds.get(); // the builds so far each set one
        ui.state_mut().panel = false;
        ui.close_panel("tools");
        assert_eq!(
            ui.state().log.len(),
            1,
            "the build that set it replaced: the panel closes itself"
        );
        let drops = ui.state().hook_drops.clone();
        assert_eq!(
            drops.get(),
            set,
            "each build's panel hook dropped once its build was replaced"
        );
        ui.close();
        assert!(
            ui.tree().starts_with("window 500x400 \"Closing\" quits 1\n"),
            "no window hook: it quits"
        );
    });
}

#[test]
fn summary_answers_the_closed_boxs_text_from_the_selection_every_builds_own() {
    testing::run(|| {
        let mut ui = Headless::new(Closing::default()).unwrap();
        assert!(shows(&mut ui, "(none)"));
        ui.state_mut().selected = BTreeSet::from([0, 3]);
        assert!(shows(&mut ui, "2 of 5"));
        let drops = ui.state().summary_drops.clone();
        let builds = ui.state().builds.get();
        assert_eq!(drops.get(), builds - 1, "each replaced build's summary dropped");
        drop(ui);
        assert_eq!(drops.get(), builds);
    });
}

#[test]
fn a_summary_that_panics_fails_the_act_and_poisons_the_app() {
    testing::run(|| {
        let mut ui = Headless::new(Closing::default()).unwrap();
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ui.state_mut().boom = true;
        }));
        let p = failed.expect_err("the summary panicked");
        let text = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        assert!(text.contains("the summary fails on purpose"), "{text}");
    });
}

#[test]
fn a_summary_that_asks_for_a_timer_fails_the_act_naming_why() {
    testing::run(|| {
        let mut ui = Headless::new(Closing::default()).unwrap();
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ui.state_mut().schedule = true;
        }));
        let p = failed.expect_err("the summary asked for a timer");
        let text = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        assert!(
            text.contains(
                "crymbleui: a command with a block (`after`, `every`) inside a function argument (`summary:`)"
            ),
            "{text}"
        );
    });
}

// `on_closed` before the window, the build's root: the app's, as in Crystal's `App#build` (an empty container stack)
#[derive(Default)]
struct Early {
    log: Vec<String>,
}

impl App for Early {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.on_closed(|s| s.log.push("early".into()));
        ui.window("Early", 200, 100).children(|ui| {
            ui.text("e");
        });
    }
}

#[test]
fn on_closed_before_the_window_is_the_apps_as_in_crystal() {
    testing::run(|| {
        let mut ui = Headless::new(Early::default()).expect("a statement before the root starts");
        let tree = ui.tree();
        assert!(tree.starts_with("window 200x100 \"Early\" quits 0\n"), "{tree}");
        ui.state_mut().log.clear(); // a rebuild: the newest build's hook is the app's
        ui.close();
        assert_eq!(ui.state().log, ["early"], "it ran instead of the quit");
        assert!(ui.tree().starts_with("window 200x100 \"Early\" quits 0\n"));
    });
}

// `on_closed` after the window, the build's root (Crystal's `root = window ..; on_closed {..}; root`): the app's, as
// before it; the last written wins, as in Crystal; a write through a handle of the build and a second statement after it
#[derive(Default)]
struct Late {
    log: Vec<String>,
    handle: bool,
}

impl App for Late {
    fn build(&self, ui: &mut Ui<Self>) {
        let mut b = None;
        ui.window("Late", 200, 100).children(|ui| {
            ui.on_closed(|s| s.log.push("inside".into()));
            let h = ui.button("b").id("b").action(|_| {});
            if self.handle {
                b = Some(h.handle());
            }
        });
        ui.on_closed(|s| s.log.push("late".into()));
        if let Some(b) = b {
            b.set_text("by its handle");
            ui.on_closed(|s| s.log.push("later".into()));
        }
    }
}

#[test]
fn on_closed_after_the_window_is_the_apps_as_in_crystal_the_last_written_runs() {
    testing::run(|| {
        for (handle, ran) in [(false, "late"), (true, "later")] {
            let mut ui = Headless::new(Late {
                handle,
                ..Late::default()
            })
            .expect("a statement after the root starts");
            assert!(
                ui.tree().starts_with("window 200x100 \"Late\" quits 0\n"),
                "{}",
                ui.tree()
            );
            if handle {
                assert_eq!(ui.text("b"), "by its handle", "the write after the statements applied");
            }
            ui.close();
            assert_eq!(ui.state().log, [ran], "it ran instead of the quit, and only it");
            assert!(ui.tree().starts_with("window 200x100 \"Late\" quits 0\n"));
        }
    });
}

// One root: a second element after it is refused, naming its builder (Crystal keeps the window its build answers and
// drops the other; a Rust build answers none), a statement after it is not
struct TwoRoots;

impl App for TwoRoots {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("One", 200, 100).children(|ui| {
            ui.text("a");
        });
        ui.on_closed(|_| {});
        ui.window("Two", 200, 100).children(|ui| {
            ui.text("b");
        });
    }
}

#[test]
fn a_second_root_after_the_first_is_refused_naming_it() {
    testing::run(|| {
        let e = Headless::new(TwoRoots).err().expect("refused");
        let e = format!("{e:?}");
        assert!(
            e.contains(
                "a second root element (window) after the build's root: a build has one root, statements may follow it"
            ),
            "{e}"
        );
    });
}

// AN UNPLACED ELEMENT AT THE BUILD'S OWN LEVEL, among statements around the root: Crystal's `App#build` may write
// `item = Button.new("Item")` before or after its window - nothing places it, the window stays the root - and a drag
// inside the window carries it. So here: `unplaced` before the window, then statements, the window, statements, a second
// `unplaced` after it (written through its handle): it is neither a second root nor refused, and the window is the root
#[derive(Default)]
struct Around {
    log: Vec<String>,
    // whether the second unplaced item, after the root, is written
    after: bool,
    // a theme switch written in the build after the root, between statements
    theme: bool,
    dropped: Vec<bool>,
}

impl App for Around {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.on_closed(|s| s.log.push("early".into()));
        let item = ui.unplaced(|ui| ui.button("Item").id("item").action(|_| {}).handle());
        ui.window("Around", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.draggable(Some(crymbleui::DragData::widget(item)))
                    .id("src")
                    .children(|ui| {
                        ui.text("Widget");
                    });
                ui.drop_zone(&["widget"])
                    .id("zone")
                    .on_drop(move |s, data, _| {
                        s.dropped
                            .push(data.widget_as::<crymbleui::widget::Button>() == Some(item))
                    })
                    .children(|ui| {
                        ui.text("Zone");
                    });
            });
        });
        ui.on_closed(|s| s.log.push("late".into()));
        if self.theme {
            crymbleui::Theme::set(crymbleui::ThemeName::Dark);
        }
        if self.after {
            let other = ui.unplaced(|ui| ui.text("other").id("other").handle());
            other.set_text("written");
            ui.on_closed(|s| s.log.push("last".into()));
        }
    }
}

#[test]
fn an_unplaced_element_around_the_root_places_nothing_and_the_window_stays_the_root_as_in_crystal() {
    testing::run(|| {
        for after in [false, true] {
            let mut ui = Headless::new(Around {
                after,
                ..Around::default()
            })
            .unwrap_or_else(|e| panic!("after {after}: {e}"));
            let tree = ui.tree();
            assert!(tree.starts_with("window 300x200 \"Around\" quits 0\n"), "{tree}");
            assert!(!ui.present("item") && !ui.present("other"), "placed nowhere: {tree}");
            ui.drag("src", "zone");
            assert_eq!(
                ui.state().dropped,
                [true],
                "the drop names the item made before the root"
            );
            ui.close();
            assert_eq!(
                ui.state().log,
                [if after { "last" } else { "late" }],
                "the last statement written runs"
            );
        }
    });
}

// `Theme::set` written in the build among the statements after the root is refused by name, as anywhere in a build;
// the theme stays
#[test]
fn a_theme_switch_among_the_statements_after_the_root_is_refused_by_name() {
    testing::run(|| {
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Headless::new(Around {
                theme: true,
                after: true,
                ..Around::default()
            })
            .map(|_| ())
        }))
        .expect_err("the build fails");
        let msg = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        assert!(
            msg.starts_with("crymbleui: Theme::set belongs in a callback or in start, not in build: "),
            "{msg}"
        );
        assert_eq!(crymbleui::Theme::current().name, "Light");
    });
}
