// The cost of one hover change through the boundary, in instructions the GUI thread retires (crymbleui's counters):
// statusbar_demo's pointer moved from one button to the other - crymbleui's derivation, the app's `on_hover_change`
// fired across the boundary, `hovered_widget` (a call), the button's user data (read in Rust) and the status bar's text
// written through its handle (a call), the frame that shows it - against the same app without the hook (crymbleui's
// derivation and the frame alone: the act's own cost), and against a hook that reads the same and writes nothing (the
// crossings and the read without the status bar's relayout and repaint). Run under `setarch -R`, pinned (`taskset`).
//
//   cargo run -p ports --example hover_cost [--release] [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{App, Commands, Ui};

fn stats(mut xs: Vec<u64>) -> (String, u64) {
    xs.sort_unstable();
    let median = xs[xs.len() / 2];
    (
        format!("min {}  median {median}  max {}", xs[0], xs[xs.len() - 1]),
        median,
    )
}

// statusbar_demo's shape: no hook (0), a hook that reads only (1), statusbar_demo's hook (2)
struct Bar {
    hook: u8,
}

impl App for Bar {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Hover cost", 600, 400).children(|ui| {
            ui.vstack().spacing(15.0).padding(10.0).children(|ui| {
                ui.button("Increment Counter")
                    .id("inc")
                    .user_data(&[("hover_text", "Click to increment the counter")])
                    .action(|_| {});
                ui.button("Decrement Counter")
                    .id("dec")
                    .user_data(&[("hover_text", "Click to decrement the counter")])
                    .action(|_| {});
            });
            let status = ui.statusbar().text("Ready").font_scale(5).handle();
            let writes = self.hook == 2;
            if self.hook > 0 {
                ui.on_hover_change(move |s| {
                    let text = s.hovered_widget().and_then(|w| w.user_data("hover_text"));
                    if writes {
                        status.set_text(text.as_deref().unwrap_or("Ready"));
                    } else {
                        std::hint::black_box(text);
                    }
                });
            }
        });
    }
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(15);
    testing::run(move || {
        let all = |c: Counters| c.instructions.expect("no perf counters here");
        let mut medians = Vec::new();
        for hook in [0, 1, 2] {
            let mut ui = Headless::new(Bar { hook }).expect("the app starts");
            let (mut hovers, mut reads) = (Vec::new(), Vec::new());
            for i in 0..n + 2 {
                let a = ui.counters();
                let b = ui.counters();
                let read = all(b) - all(a);
                let a = ui.counters();
                ui.hover(if i % 2 == 0 { "inc" } else { "dec" });
                let b = ui.counters();
                assert_eq!(b.builds, a.builds, "a hover rebuilds nothing");
                if i >= 2 {
                    reads.push(read);
                    hovers.push(all(b) - all(a) - read);
                }
            }
            let (h, m) = stats(hovers);
            println!(
                "hover change, {}: {n} samples",
                ["no hook", "a hook that reads", "statusbar_demo's hook"][hook as usize]
            );
            println!("  hover+frame                     instructions {h}");
            println!("  two counter reads (subtracted)  instructions {}", stats(reads).0);
            medians.push(m);
        }
        let d = |i: usize| medians[i] as i64 - medians[0] as i64;
        println!(
            "per hover change against no hook (medians): reading {}, statusbar_demo's {}",
            d(1),
            d(2)
        );
    });
}
