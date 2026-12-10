// What a write and a read through a handle cost, in instructions the GUI thread retires (crymbleui's counters, perf
// events on the pinned GUI thread): a click whose action writes a found text `n` times, less the same click writing
// nothing, per write; likewise for reads, for `find`, for `root()`, and for `find_all` over a tree of 10 and of 1,000
// widgets (every widget answered, and one). No state is written: no click rebuilds. Run under `setarch -R` (one
// address layout), as `cost`.
//
//   cargo run -p ports --example handle_cost [--release] [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::widget::{Button, Text, Widget};
use crymbleui::{App, Commands, Ui};
use std::cell::Cell;

const N: u32 = 100;

#[derive(Default)]
struct Bench {
    // what the next click does: 0 nothing, 1 N writes, 2 N reads, 3 N finds, 4 N roots, 5 N find_alls of every widget,
    // 6 N find_alls of the one button
    what: Cell<u8>,
    // the texts below the first, for a tree of that many widgets more
    more: usize,
}

impl App for Bench {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Handle cost", 200, 120).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text("t").id("t");
                ui.button("go").id("go").action(|s| {
                    let t = s.find::<Text>("t").expect("the text");
                    let r = s.root().expect("the tree");
                    for i in 0..N {
                        match s.what.get() {
                            1 => assert!(t.set_text(if i % 2 == 0 { "a" } else { "b" })),
                            2 => assert!(t.text().is_some()),
                            3 => assert!(s.find::<Text>("t").is_some()),
                            4 => assert!(s.root().is_some()),
                            5 => assert_eq!(r.find_all::<Widget>().len(), s.more + 4),
                            6 => assert_eq!(r.find_all::<Button>().len(), 1),
                            _ => {}
                        }
                    }
                });
                for _ in 0..self.more {
                    ui.text("x");
                }
            });
        });
    }
}

fn median(mut xs: Vec<i64>) -> i64 {
    xs.sort_unstable();
    xs[xs.len() / 2]
}

// The medians of `n` samples per call of each kind in `whats`, on a tree of `more` + 4 widgets
fn measure(n: usize, more: usize, whats: &[u8]) -> Vec<i64> {
    let mut ui = Headless::new(Bench {
        more,
        ..Bench::default()
    })
    .expect("the bench starts");
    let all = |c: Counters| c.instructions.expect("no perf counters here") as i64;
    let mut click = |what: u8| {
        ui.state().what.set(what);
        let a = ui.counters();
        ui.click("go");
        let b = ui.counters();
        assert_eq!(b.builds, a.builds, "no rebuild");
        all(b) - all(a)
    };
    let mut samples = vec![Vec::new(); whats.len()];
    for i in 0..n + 2 {
        let base = click(0);
        for (k, &w) in whats.iter().enumerate() {
            let c = click(w);
            if i >= 2 {
                samples[k].push((c - base) / i64::from(N));
            }
        }
    }
    samples.into_iter().map(median).collect()
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(15);
    testing::run(move || {
        let m = measure(n, 6, &[1, 2, 3, 4, 5, 6]);
        println!("a handle's calls, per call, median of {n} (instructions, the click without them subtracted)");
        println!("  set_text (a found Text)  {}", m[0]);
        println!("  text()                   {}", m[1]);
        println!("  find::<Text>(id)         {}", m[2]);
        println!("  root()                   {}", m[3]);
        println!(
            "  find_all, a tree of 10 widgets: ::<Widget>() (10 answered) {}, ::<Button>() (1) {}",
            m[4], m[5]
        );
        let m = measure(n, 996, &[5, 6]);
        println!(
            "  find_all, a tree of 1,000 widgets: ::<Widget>() (1,000 answered) {}, ::<Button>() (1) {}",
            m[0], m[1]
        );
    });
}
