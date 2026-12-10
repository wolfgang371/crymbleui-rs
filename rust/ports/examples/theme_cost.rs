// What a theme switch costs, in instructions the GUI thread retires (crymbleui's counters, perf events on the pinned
// GUI thread), on the todo app: `Theme::set` alone (its crossing and crymbleui's switch), `Theme::current()` (its
// crossing and the 58 fields read), and the rebuild with its frame after a switch, against one without. Run under
// `setarch -R` (one address layout), as `cost`.
//
//   cargo run -p ports --example theme_cost [--release] [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{Theme, ThemeName};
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
        let (mut sets, mut reads, mut switched, mut plain, mut counter) = (vec![], vec![], vec![], vec![], vec![]);
        for i in 0..n + 2 {
            let a = ui.counters();
            let b = ui.counters();
            let read = all(b) - all(a);
            let to = if i % 2 == 0 { ThemeName::Dark } else { ThemeName::Light };
            let a = ui.counters();
            Theme::set(to);
            let b = ui.counters();
            let t = Theme::current();
            let c = ui.counters();
            drop(ui.state_mut()); // the rebuild and its frame after the switch
            let d = ui.counters();
            drop(ui.state_mut()); // one without
            let e = ui.counters();
            assert_eq!(t.name, if i % 2 == 0 { "Dark" } else { "Light" });
            if i >= 2 {
                counter.push(read);
                sets.push(all(b) - all(a) - read);
                reads.push(all(c) - all(b) - read);
                switched.push(all(d) - all(c) - read);
                plain.push(all(e) - all(d) - read);
            }
        }
        println!("theme switch on the todo app: {n} samples");
        println!("  Theme::set                      instructions {}", stats(sets));
        println!("  Theme::current                  instructions {}", stats(reads));
        println!("  rebuild+frame after a switch    instructions {}", stats(switched));
        println!("  rebuild+frame, no switch        instructions {}", stats(plain));
        println!("  two counter reads (subtracted)  instructions {}", stats(counter));
    });
}
