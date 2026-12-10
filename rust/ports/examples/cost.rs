// The cost of the todo app through the boundary, in instructions the GUI thread retires (crymbleui's counters, perf
// events on the pinned GUI thread): per rebuild, the build alone (Rust's build, the stream checked and replayed into
// crymbleui's builders) and the rebuild with its frame (the build, the reconcile, layout and paint). The Crystal twin's
// arm is host/spec/bench/replay_cost.cr; run both under `setarch -R` (one address layout), interleaved.
//
//   cargo run -p ports --example cost [--release] [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use ports::todo::Todo;

fn stats(mut xs: Vec<u64>) -> String {
    xs.sort_unstable();
    format!("min {}  median {}  max {}", xs[0], xs[xs.len() / 2], xs[xs.len() - 1])
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(15);
    testing::run(move || {
        let mut ui = Headless::new(Todo::default()).expect("the todo app starts");
        let all = |c: Counters| c.instructions.expect("no perf counters here");
        let in_builds = |c: Counters| c.build_instructions.expect("no perf counters here");
        let (mut builds, mut frames, mut reads) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..n + 2 {
            // what two reads of the counters cost between them (subtracted from the frame)
            let a = ui.counters();
            let b = ui.counters();
            let read = all(b) - all(a);
            let a = ui.counters();
            drop(ui.state_mut()); // a rebuild and its frame, as after an action
            let b = ui.counters();
            assert_eq!(b.builds - a.builds, 1);
            if i >= 2 {
                reads.push(read);
                builds.push(in_builds(b) - in_builds(a));
                frames.push(all(b) - all(a) - read);
            }
        }
        println!("todo through the boundary: {n} samples");
        println!("  build (Rust + check + replay)   instructions {}", stats(builds));
        println!("  rebuild+frame                   instructions {}", stats(frames));
        println!("  two counter reads (subtracted)  instructions {}", stats(reads));
    });
}
