// The prices table fetched by a worker (`ports::fetch`), headless and deterministic: the worker is joined, then
// crymbleui's clock passes one tick (10 ms) - no sleep, no wall clock. The rows arrive in one tick and one rebuild, the
// matrix shows them as the prices port does, the ticks stop with the worker, and a second load while one runs starts
// none.
use crymbleui::testing::{self, Headless};
use ports::fetch::Fetch;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(10);

fn join(ui: &Headless<Fetch>) {
    let w = ui.state().worker.take().expect("a worker was started");
    w.join().unwrap();
}

#[test]
fn the_rows_a_worker_fetched_arrive_in_one_tick_and_one_rebuild() {
    testing::run(|| {
        let mut ui = Headless::new(Fetch::default()).unwrap();
        assert_eq!(ui.text("rows"), "0 rows");
        ui.click("load");
        assert_eq!(ui.text("rows"), "loading");
        ui.click("load"); // a second load while one runs: none started
        join(&ui);
        assert!(ui.state().worker.take().is_none(), "one worker");
        let before = ui.counters();
        ui.advance(TICK);
        let after = ui.counters();
        assert_eq!(ui.text("rows"), "10000 rows");
        assert_eq!(after.builds - before.builds, 1, "the post's write: one rebuild");
        assert!(after.cells > before.cells, "the matrix made the cells it shows");
        let drawn: Vec<String> = ui.text_log().into_iter().map(|(t, _)| t).collect();
        let first = format!("{:.2}", ports::fetch::fetch(1)[0][0]);
        assert!(drawn.contains(&first), "the first cell drawn ({first})");
        let a = ui.counters().actions;
        ui.advance(TICK * 3);
        assert_eq!(ui.counters().actions, a, "the worker ended: no tick runs");
    });
}
