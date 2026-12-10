// The cost of a custom widget written in Rust, through the boundary (the Crystal twin's arm is
// host/spec/bench/custom_cost.cr): instructions on the pinned GUI thread (crymbleui's counters) in one measure and one
// paint of the todo app's gauge and of the badge, as crymbleui calls them on a rebuild that changes them - the crossing,
// Rust's measure or paint with the queries it makes, and for a paint the list replayed into crymbleui's primitives -
// and the crossings each makes; then what ONE query crossing costs: a widget whose measure asks `measure_text` (or
// `constrain`) K times, against the same widget asking nothing. Run both arms under `setarch -R`, debug and release.
//
//   cargo run -p ports --example custom_cost [--release] [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{App, BoxConstraints, Color, CustomWidget, Painter, Rect, Size, Ui, measure_text};
use ports::{badges::Badges, todo::Todo};

fn stats(mut xs: Vec<u64>) -> String {
    xs.sort_unstable();
    format!("min {}  median {}  max {}", xs[0], xs[xs.len() / 2], xs[xs.len() - 1])
}

// Per rebuild after two warm-ups: instructions per measure and per paint, crossings back per measure and paint
fn per_call<A: App>(ui: &mut Headless<A>, n: usize, change: impl Fn(&mut A, usize)) -> (Vec<u64>, Vec<u64>, Vec<u64>) {
    let (mut m, mut p, mut calls) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen = None;
    let ins = |c: &Counters| {
        (
            c.measure_instructions.expect("no perf counters"),
            c.paint_instructions.unwrap(),
        )
    };
    for i in 0..n + 2 {
        let a = ui.counters();
        change(&mut ui.state_mut(), i);
        let b = ui.counters();
        if i < 2 {
            continue;
        }
        let ((am, ap), (bm, bp)) = (ins(&a), ins(&b));
        m.push((bm - am) / (b.measures - a.measures));
        p.push((bp - ap) / (b.paints - a.paints));
        calls.push(b.calls - a.calls);
        let counts = (b.measures - a.measures, b.paints - a.paints);
        assert!(
            seen.is_none_or(|s| s == counts),
            "every rebuild measures and paints alike"
        );
        seen = Some(counts);
    }
    let (ms, ps) = seen.unwrap();
    println!("  ({} rebuilds: {ms} measures, {ps} paints each)", n);
    (m, p, calls)
}

crymbleui::data! {
    // A widget whose measure asks crymbleui `k` times: `measure_text` (`what` 0) or `constrain` (1)
    #[derive(Clone, Copy)]
    struct Asks { k: i32 = 0, what: u8 = 0, generation: i32 = 0 }
}

impl CustomWidget for Asks {
    fn measure(&self, c: BoxConstraints) -> Size {
        let mut s = Size::new(10, 10);
        for _ in 0..self.k {
            s = if self.what == 0 {
                measure_text("12 unread", 0)
            } else {
                c.constrain(s)
            };
        }
        Size::new(10.0 + f64::from(self.generation % 2), s.height.min(10.0))
    }
    fn paint(&self, b: Rect, p: &mut Painter) {
        p.fill_rect(Rect::new(0, 0, b.width, b.height), Color::new(9, 9, 9));
    }
}

struct Asking(Asks);

impl App for Asking {
    fn build(&self, ui: &mut Ui<Self>) {
        let a = self.0;
        ui.window("Asking", 100, 40).children(|ui| {
            ui.custom(a);
        });
    }
}

// Instructions per measure of an `Asks` asking `k` times
fn asking(k: i32, what: u8, n: usize) -> Vec<u64> {
    let mut ui = Headless::new(Asking(Asks { k, what, generation: 0 })).unwrap();
    per_call(&mut ui, n, |s, i| s.0.generation = i as i32).0
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(15);
    testing::run(move || {
        let mut todo = Headless::new(Todo::default()).expect("the todo app starts");
        let (gm, gp, gc) = per_call(&mut todo, n, |s, i| s.level = 0.1 + 0.05 * (i % 10) as f64);
        drop(todo);
        let mut badges = Headless::new(Badges::default()).unwrap();
        let (bm, bp, bc) = per_call(&mut badges, n, |s, i| s.unread = 3 + i as i32);
        drop(badges);
        const K: i32 = 100;
        let base = asking(0, 0, n);
        let text = asking(K, 0, n);
        let constrain = asking(K, 1, n);
        let per = |xs: &[u64]| -> Vec<u64> {
            let b = base.iter().min().copied().unwrap();
            xs.iter().map(|x| (x - b) / K as u64).collect()
        };
        let mode = if cfg!(debug_assertions) { "debug" } else { "release" };
        println!("the Rust widgets through the boundary ({mode}), {n} rebuilds each, instructions per call:");
        println!("  gauge measure                 {}", stats(gm));
        println!("  gauge paint                   {}", stats(gp));
        println!("  badge measure                 {}", stats(bm));
        println!("  badge paint                   {}", stats(bp));
        println!("  calls back in a todo rebuild   {}", stats(gc));
        println!("  calls back in a badges rebuild {}", stats(bc));
        println!("  a measure asking nothing      {}", stats(base.clone()));
        println!("  one measure_text crossing     {}", stats(per(&text)));
        println!("  one constrain crossing        {}", stats(per(&constrain)));
    });
}
