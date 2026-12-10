// What a composite costs per rebuild against its plain container, in instructions the GUI thread retires and in bytes
// the GC is asked for (crymbleui's counters, perf events on the pinned GUI thread): a column of `n` cards, each a
// `vstack` with one text, written as a composite (`ui.compose(Card { .. })`: the name crosses, crymbleui builds a
// `ComposedVStack`) and as the plain `vstack` the composite writes (the same element without a name). Run under
// `setarch -R` (one address layout).
//
//   cargo run -p ports --example composite_cost [--release] [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{App, Composite, Placed, Slot, Ui};

const CARDS: usize = 8;

crymbleui::data! {
    struct Card { title: String = String::new() }
}

impl Composite for Card {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack().spacing(5.0).padding(10.0).children(|ui| {
            ui.text(&self.title);
        })
    }
}

// `n` cards beside one text, composites or plain, rebuilt as after an action
struct Column {
    n: usize,
    composed: bool,
}

impl App for Column {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Cards", 600, 400).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text("cards");
                for i in 0..self.n {
                    let title = format!("card {i}");
                    if self.composed {
                        ui.compose(Card { title });
                    } else {
                        ui.vstack().spacing(5.0).padding(10.0).children(|ui| {
                            ui.text(&title);
                        });
                    }
                }
            });
        });
    }
}

fn stats(mut xs: Vec<u64>) -> (u64, String) {
    xs.sort_unstable();
    let m = xs[xs.len() / 2];
    (m, format!("min {}  median {m}  max {}", xs[0], xs[xs.len() - 1]))
}

// The median instructions per build, per rebuild+frame, and GC bytes per rebuild+frame of `app`
fn arm(app: Column, n: usize) -> (u64, u64, u64) {
    let mut ui = Headless::new(app).expect("the column starts");
    let all = |c: Counters| c.instructions.expect("no perf counters here");
    let in_builds = |c: Counters| c.build_instructions.expect("no perf counters here");
    let (mut builds, mut frames, mut gc) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n + 2 {
        let a = ui.counters();
        drop(ui.state_mut());
        let b = ui.counters();
        assert_eq!(b.builds - a.builds, 1);
        if i >= 2 {
            builds.push(in_builds(b) - in_builds(a));
            frames.push(all(b) - all(a));
            gc.push(b.gc_bytes - a.gc_bytes);
        }
    }
    let (b, bs) = stats(builds);
    let (f, fs) = stats(frames);
    let (g, gs) = stats(gc);
    println!("    build {bs}\n    rebuild+frame {fs}\n    GC bytes {gs}");
    (b, f, g)
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(15);
    testing::run(move || {
        println!("{CARDS} cards, {n} samples");
        println!("  plain vstacks:");
        let p = arm(
            Column {
                n: CARDS,
                composed: false,
            },
            n,
        );
        println!("  composites:");
        let c = arm(
            Column {
                n: CARDS,
                composed: true,
            },
            n,
        );
        let per = |a: u64, b: u64| (b as i64 - a as i64) / CARDS as i64;
        println!(
            "  a composite against its plain container, per card: build {:+}, rebuild+frame {:+} instructions, GC {:+} bytes",
            per(p.0, c.0),
            per(p.1, c.1),
            per(p.2, c.2)
        );
    });
}
