// The runtime through the real library, from inside the crate: what the public API cannot reach - the heap of
// 10,000 rebuilds (this thread's allocations, counted by the test allocator), and an app dropped inside its own
// action (the library refuses the drop; the callbacks' runtime is leaked, never freed). Not under Miri: they call
// the library.
use crate::boundary;
#[cfg(not(miri))]
use crate::boundary::heap;
use crate::testing::{self, Headless};
use crate::{App, Ui};
use std::cell::Cell;
use std::rc::Rc;

#[derive(Default)]
struct Counter {
    count: i32,
}

impl App for Counter {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Counter", 200, 100).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(format!("Count: {}", self.count)).id("count");
                ui.button("Inc").id("inc").action(|s| s.count += 1);
            });
        });
    }
}

fn rss_bytes() -> i64 {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages: i64 = statm
        .split_whitespace()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(-1);
    pages * 4096
}

// crymbleui's own share, measured without Rust: a Crystal app of this tree in the same Session, warmed by 1,000 and
// measured over 10,000 rebuilds with their frames, live bytes after a full collection: 5,312 to 5,314 per rebuild
// (crymbleui keeps them; not the boundary's). Through the boundary it measured 5,183 to 5,378: the guard allows the
// run-to-run spread over the Crystal app's, so a boundary that kept a few hundred bytes per rebuild would pass it
const CRYSTAL_ALONE_PER_REBUILD: u64 = 5_314;
const SPREAD: u64 = 256;

#[test]
#[cfg(not(miri))]
fn ten_thousand_rebuilds_leave_the_heap_as_it_was() {
    testing::run(|| {
        let mut ui = Headless::new(Counter::default()).unwrap();
        let rebuild = |ui: &mut Headless<Counter>, n: usize| {
            for _ in 0..n {
                ui.state_mut().count += 1;
            }
        };
        rebuild(&mut ui, 1000); // warm: every buffer at its size
        // the text log is kept until it is asked: emptied before each measure, so what it holds is not counted
        drop(ui.text_log());
        let (c0, gc0, rss0) = (ui.counters(), ui.gc_live(), rss_bytes());
        let (rust0, live0) = heap::now();
        rebuild(&mut ui, 10_000);
        let (rust1, live1) = heap::now();
        drop(ui.text_log());
        let (c1, gc1, rss1) = (ui.counters(), ui.gc_live(), rss_bytes());
        assert_eq!(ui.text("count"), "Count: 11000");
        assert_eq!(c1.builds - c0.builds, 10_000, "one build each");
        let per = gc1.saturating_sub(gc0) / 10_000;
        println!(
            "10,000 rebuilds: Rust allocated {} bytes, live {:+}; crymbleui's GC asked {} bytes, live after a \
             collection {gc0} -> {gc1} ({per} per rebuild); RSS {rss0} -> {rss1}",
            rust1 - rust0,
            live1 - live0,
            c1.gc_bytes - c0.gc_bytes,
        );
        assert!(rust1 > rust0, "the counting allocator counts");
        assert_eq!(live1 - live0, 0, "Rust keeps nothing of a rebuild");
        assert!(
            per <= CRYSTAL_ALONE_PER_REBUILD + SPREAD,
            "crymbleui's live heap grew {per} bytes per rebuild ({gc0} -> {gc1}): more than a Crystal app's"
        );
    });
}

thread_local! {
    static HANDLE: Cell<i32> = const { Cell::new(0) };
    static ANSWER: Cell<i32> = const { Cell::new(0) };
}

#[derive(Default)]
struct DropsItself;

impl App for DropsItself {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Drop", 100, 60).children(|ui| {
            ui.button("drop").action(|_| {
                let t = boundary::table().unwrap();
                ANSWER.set(boundary::drop_app(t, HANDLE.get()));
            });
        });
    }
}

#[test]
#[cfg_attr(miri, ignore)]
fn an_app_dropped_inside_its_own_action_is_ended_after_it_and_its_runtime_leaked() {
    testing::run(|| {
        let mut ui = Headless::new(DropsItself).unwrap();
        let (rt, h) = ui.parts();
        let weak = Rc::downgrade(rt);
        HANDLE.set(h);
        ui.click("drop");
        assert_eq!(ANSWER.get(), -1, "refused from a callback");
        let after = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.click("drop")));
        let m = after
            .expect_err("the app ended when the act returned")
            .downcast::<String>()
            .unwrap();
        assert!(m.contains(&format!("no headless app {h}")), "{m}");
        drop(ui);
        assert!(
            weak.upgrade().is_some(),
            "its runtime is leaked: the library could still have called it"
        );
        assert!(Headless::new(DropsItself).is_ok(), "nothing stays live");
    });
}
