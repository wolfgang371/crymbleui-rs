// The ports' custom widgets through the real boundary: the gauge's counters around a value change, an equal value and
// a size change on the rebuild path (the live path, a write of the widget's data without a build, has no application
// API; the host's specs count it, host/spec/boundary_spec.cr), its click; and the crossings each measure and paint of
// the badge - a widget that measures its text - makes. The badges app against its Crystal twin (pixels and the text
// drawn at every `snap`) is the port sweep's (tests/sweep.rs, steps/badges.steps).

use crymbleui::App;
use crymbleui::testing::{self, Counters, Headless};
use ports::badges::{self, Badges};
use ports::todo::{Todo, ids};

// The counters a step changes: measures, paints, layouts, primitives drawn
fn step<A: App>(ui: &mut Headless<A>, f: impl FnOnce(&mut A)) -> [u64; 4] {
    let a = ui.counters();
    f(&mut ui.state_mut());
    let b = ui.counters();
    let d = |f: fn(&Counters) -> u64| f(&b) - f(&a);
    [
        d(|c| c.measures),
        d(|c| c.paints),
        d(|c| c.layouts),
        d(|c| c.primitives),
    ]
}

#[test]
fn the_gauge_on_a_rebuild_repaints_on_a_value_change_draws_nothing_on_an_equal_one() {
    testing::run(|| {
        let mut ui = Headless::new(Todo::default()).unwrap();
        let _ = ui.text_log();
        // the text drawn by a step: what it repainted (the gauge draws its percentage)
        let drawn = |ui: &mut Headless<Todo>| -> Vec<String> { ui.text_log().into_iter().map(|t| t.0).collect() };
        let value = step(&mut ui, |s| s.level = 0.5);
        let value_text = drawn(&mut ui);
        let equal = step(&mut ui, |s| s.level = 0.5);
        let equal_text = drawn(&mut ui);
        let size = step(&mut ui, |s| s.gauge_size = 1.5);
        let size_text = drawn(&mut ui);
        let count = step(&mut ui, |s| s.count = 1);
        let count_text = drawn(&mut ui);
        println!(
            "[counters] rebuild (measures, paints, layouts, primitives): value 0.25 -> 0.5 {value:?} {value_text:?}"
        );
        println!("[counters]                                               value 0.5 -> 0.5 {equal:?} {equal_text:?}");
        println!("[counters]                                               size 1.0 -> 1.5 {size:?} {size_text:?}");
        println!("[counters]                                               the count changed {count:?} {count_text:?}");
        // crymbleui makes every widget of a rebuild afresh: it measures, lays out and paints the gauge each time (its
        // Crystal twin alike, host/spec/boundary_spec.cr: 2 measures, 1 paint, the whole tree laid out); what it DRAWS
        // is what changed
        let [m, p, l, prim] = value;
        assert_eq!((m, p), (2, 1));
        assert!(prim > 0);
        assert_eq!(value_text, ["50%"], "a value change: the gauge alone repainted");
        assert_eq!(equal, [2, 1, l, 0], "an equal value: nothing drawn");
        assert!(equal_text.is_empty(), "{equal_text:?}");
        assert_eq!(
            size,
            [2, 1, l, prim],
            "a size change: the gauge drawn again, at its new size"
        );
        assert_eq!(size_text, ["50%"]);
        assert_eq!(
            count_text,
            ["Count: 1"],
            "another widget's change: that widget repainted, not the gauge"
        );
        assert_eq!(
            count[..2],
            [2, 1],
            "the gauge measured and painted all the same (a fresh widget)"
        );
    });
}

#[test]
fn a_click_on_the_gauge_runs_its_action_with_the_level_of_its_build() {
    testing::run(|| {
        let mut ui = Headless::new(Todo::default()).unwrap();
        ui.click(ids::G);
        ui.state_mut().level = 0.75;
        ui.click(ids::G);
        assert_eq!(ui.state().clicks, [0.25, 0.75]);
    });
}

#[test]
fn the_badge_crosses_back_twice_a_measure_and_once_a_paint() {
    testing::run(|| {
        let mut ui = Headless::new(Badges::default()).unwrap();
        let a = ui.counters();
        ui.click(badges::ids::MORE); // the unread badge grows: every badge of the rebuild measured and painted again
        let b = ui.counters();
        let (m, p, calls) = (b.measures - a.measures, b.paints - a.paints, b.calls - a.calls);
        println!("[crossings] a rebuild of 3 badges: {m} measures, {p} paints, {calls} calls back");
        assert!(m > 0 && p > 0);
        assert_eq!(
            calls,
            2 * m + p,
            "measure: measure_text + constrain; paint: measure_text"
        );
        // the instructions in custom widgets' measures and paints: they move when one is measured or painted, and
        // not without (where the machine has the counters; None otherwise, both)
        let c = ui.counters();
        let spent = |a: &Counters, b: &Counters| match (a.measure_instructions, b.measure_instructions) {
            (Some(ma), Some(mb)) => Some((mb - ma, b.paint_instructions.unwrap() - a.paint_instructions.unwrap())),
            (None, None) => None,
            other => panic!("the counters open, then not: {other:?}"),
        };
        match (spent(&a, &b), spent(&b, &c)) {
            (Some((mi, pi)), Some(still)) => {
                println!("[instructions] that rebuild: {mi} in measures, {pi} in paints");
                assert!(mi > 0 && pi > 0, "measured and painted: {mi}, {pi}");
                assert_eq!(still, (0, 0), "nothing measured or painted since");
            }
            (None, None) => println!("[instructions] no perf counters here: not checked"),
            other => panic!("the counters open, then not: {other:?}"),
        }
    });
}
