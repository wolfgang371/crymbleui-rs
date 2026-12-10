// Custom widgets through the real library, headless, as an application's tests use them (public API only): a widget
// written in Rust measured, painted and clicked; its queries back into crymbleui inside its measure and paint (and
// refused outside them, or off the GUI thread); and every failure path - a panic in measure or in paint, data that
// does not read back as its type - coming back to the caller as a panic, the app poisoned, never an abort.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, BoxConstraints, Color, CustomWidget, Painter, Reader, Rect, Size, Ui, Vec2, Wire, measure_text};
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering};

// The probe's measures and paints so far (this file's tests run one at a time on the one GUI thread)
static MEASURED: AtomicU32 = AtomicU32::new(0);
static PAINTED: AtomicU32 = AtomicU32::new(0);

crymbleui::data! {
    // A widget whose behaviour its data says: its label's size (measured by crymbleui) plus `pad`, and a fault to plant -
    // 0 none, 1 its measure panics, 2 its paint panics
    #[derive(Clone, Debug, PartialEq)]
    struct Probe { label: String = "probe".into(), pad: f64 = 4.0, fault: u8 = 0 }
}

impl CustomWidget for Probe {
    fn measure(&self, c: BoxConstraints) -> Size {
        MEASURED.fetch_add(1, Ordering::SeqCst);
        if self.fault == 1 {
            panic!("a measure fails on purpose");
        }
        let t = measure_text(&self.label, 0);
        c.constrain(Size::new(t.width + self.pad, t.height + self.pad))
    }
    fn paint(&self, b: Rect, p: &mut Painter) {
        PAINTED.fetch_add(1, Ordering::SeqCst);
        if self.fault == 2 {
            panic!("a paint fails on purpose");
        }
        p.fill_rect(Rect::new(0, 0, b.width, b.height), Color::new(200, 0, 0));
        p.draw_text(&self.label, Vec2::new(self.pad / 2.0, self.pad / 2.0), Color::WHITE);
    }
}

#[derive(Default)]
struct Probes {
    probe: Probe,
    clicks: u32,
    // the first build fails in the probe's measure
    first_fails: bool,
}

impl App for Probes {
    fn build(&self, ui: &mut Ui<Self>) {
        let probe = if self.first_fails {
            Probe {
                fault: 1,
                ..self.probe.clone()
            }
        } else {
            self.probe.clone()
        };
        ui.window("Probes", 200, 80).children(|ui| {
            ui.vstack().children(|ui| {
                ui.custom(probe).id("p").action(|s| s.clicks += 1);
                ui.text(format!("Clicks: {}", self.clicks)).id("clicks");
            });
        });
    }
}

fn message(p: Box<dyn Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

fn fails(f: impl FnOnce()) -> String {
    message(catch_unwind(AssertUnwindSafe(f)).expect_err("a panic"))
}

#[test]
fn a_custom_widget_is_measured_painted_and_clicked() {
    testing::run(|| {
        let mut ui = Headless::new(Probes::default()).unwrap();
        let c = ui.counters();
        assert!(c.measures > 0 && c.paints > 0, "{c:?}");
        // each measure crosses back twice (measure_text, then constrain), a paint not at all
        assert_eq!(c.calls, 2 * c.measures, "{c:?}");
        ui.click("p");
        assert_eq!(ui.state().clicks, 1);
        assert_eq!(ui.text("clicks"), "Clicks: 1");
        assert_eq!(ui.counters().actions, 1);
    });
}

// THE REBUILD RULE holds for a custom widget's action as for every action: it rebuilds only when it took the state
// mutably
#[derive(Default)]
struct Readers {
    clicks: u32,
    seen: std::cell::Cell<u32>,
}

impl App for Readers {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Readers", 200, 80).children(|ui| {
            ui.vstack().children(|ui| {
                ui.custom(Probe::default())
                    .id("reads")
                    .action(|s| s.seen.set(s.clicks + 1));
                ui.custom(Probe::default()).id("writes").action(|s| s.clicks += 1);
            });
        });
    }
}

#[test]
fn a_custom_widgets_action_rebuilds_only_when_it_took_the_state_mutably() {
    testing::run(|| {
        let mut ui = Headless::new(Readers::default()).unwrap();
        let c0 = ui.counters();
        ui.click("reads");
        let c1 = ui.counters();
        assert_eq!(ui.state().seen.get(), 1, "the action ran");
        assert_eq!(
            (c1.actions, c1.builds),
            (c0.actions + 1, c0.builds),
            "a read: no rebuild"
        );
        ui.click("writes");
        let c2 = ui.counters();
        assert_eq!(ui.state().clicks, 1);
        assert_eq!(
            (c2.actions, c2.builds),
            (c1.actions + 1, c1.builds + 1),
            "a write: one rebuild"
        );
    });
}

#[test]
fn its_queries_answer_inside_measure_and_paint_and_size_it_to_its_text() {
    testing::run(|| {
        let mut ui = Headless::new(Probes::default()).unwrap();
        let px = |ui: &Headless<Probes>| ui.pixels().chunks(4).filter(|p| p == &[200, 0, 0, 255]).count();
        let short = px(&ui);
        ui.state_mut().probe.label = "a much longer label".into();
        let long = px(&ui);
        assert!(
            long > short * 2,
            "the box grew with its text: {short} -> {long} red pixels"
        );
        let log = ui.text_log();
        assert!(log.iter().any(|(t, _)| t == "a much longer label"), "{log:?}");
    });
}

#[test]
fn a_panic_in_measure_comes_back_from_the_act_and_poisons_the_app() {
    testing::run(|| {
        let mut ui = Headless::new(Probes::default()).unwrap();
        let r = fails(|| ui.state_mut().probe.fault = 1);
        assert_eq!(r, "a measure fails on purpose");
        let (m, p) = (MEASURED.load(Ordering::SeqCst), PAINTED.load(Ordering::SeqCst));
        let r = fails(|| ui.click("clicks"));
        assert!(r.contains("the app failed before"), "{r}");
        assert_eq!(
            (MEASURED.load(Ordering::SeqCst), PAINTED.load(Ordering::SeqCst)),
            (m, p),
            "poisoned: no measure or paint runs again"
        );
    });
}

#[test]
fn a_panic_in_paint_comes_back_from_the_act_and_poisons_the_app() {
    testing::run(|| {
        let mut ui = Headless::new(Probes::default()).unwrap();
        let r = fails(|| ui.state_mut().probe.fault = 2);
        assert_eq!(r, "a paint fails on purpose");
        let p = PAINTED.load(Ordering::SeqCst);
        let r = fails(|| ui.click("p"));
        assert!(r.contains("the app failed before"), "{r}");
        assert_eq!(PAINTED.load(Ordering::SeqCst), p);
        assert_eq!(ui.state().clicks, 0, "the click ran nothing");
    });
}

#[test]
fn a_panic_in_the_first_measure_comes_back_from_new() {
    testing::run(|| {
        let r = fails(|| {
            let _ = Headless::new(Probes {
                first_fails: true,
                ..Probes::default()
            });
        });
        assert_eq!(r, "a measure fails on purpose");
        assert!(Headless::new(Probes::default()).is_ok(), "nothing stays live");
    });
}

// A hand `Wire` whose `get` reads other than its `put` wrote: `short` reads one field less, `long` one more
#[derive(Clone, Copy)]
struct Skewed {
    long: bool,
}

impl Wire for Skewed {
    fn put(&self, o: &mut Vec<u8>) {
        self.long.put(o);
        2.5f64.put(o);
    }
    fn get(r: &mut Reader<'_>) -> Self {
        let long = bool::get(r);
        if long {
            let _ = (f64::get(r), f64::get(r));
        }
        Skewed { long }
    }
}

impl CustomWidget for Skewed {
    fn measure(&self, _: BoxConstraints) -> Size {
        Size::new(10, 10)
    }
    fn paint(&self, _: Rect, _: &mut Painter) {}
}

struct Skews(bool);

impl App for Skews {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Skews", 100, 40).children(|ui| {
            ui.custom(Skewed { long: self.0 });
        });
    }
}

#[test]
fn data_that_does_not_read_back_as_its_type_is_a_panic_naming_it() {
    testing::run(|| {
        let r = fails(|| {
            let _ = Headless::new(Skews(false));
        });
        assert!(
            r.contains(
                "the data of a `custom::Skewed` has 9 bytes, its `Wire::get` read 1: its `get` and `put` disagree"
            ),
            "{r}"
        );
        let r = fails(|| {
            let _ = Headless::new(Skews(true));
        });
        assert!(r.contains("the bytes do not match their type"), "{r}");
    });
}

#[test]
fn off_the_gui_thread_its_queries_are_a_clean_panic() {
    std::thread::spawn(|| {
        let r = fails(|| {
            Probe::default().measure(BoxConstraints::default());
        });
        assert!(
            r.contains("needs a running app on this thread, and none runs here"),
            "{r}"
        );
    })
    .join()
    .unwrap();
}
