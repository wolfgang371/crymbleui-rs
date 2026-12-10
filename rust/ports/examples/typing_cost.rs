// THE TYPING COST (two-way binding): one keystroke into a text input of a form of 40 rows, in
// instructions the GUI thread retires (crymbleui's counters): the input BOUND (`ui.bind`, the field written at once,
// no rebuild) against the same app whose input's `.action` writes the field (a rebuild and its frame per keystroke).
// A keystroke is measured as `type_text` (a click, then the character) less a click alone, each sample its own pair.
// The Crystal twin's arms (a Source; a block that writes the state) are host/spec/bench/typing_cost.cr. Run each arm
// in its own process under `setarch -R`, pinned, interleaved (bound, action, bound, action).
//
//   cargo run -p ports --example typing_cost [--release] -- bound|action [<samples>]
use crymbleui::testing::{self, Headless};
use crymbleui::{App, Ui};

#[derive(Default)]
struct Typing {
    bound: bool,
    name: String,
}

impl App for Typing {
    fn build(&self, ui: &mut Ui<Self>) {
        let name = ui.bind(|s| &mut s.name);
        ui.window("Typing", 420, 900).children(|ui| {
            ui.vstack().id("main").spacing(2).children(|ui| {
                if self.bound {
                    ui.text_input().bind(name).id("name").width(300);
                } else {
                    ui.text_input()
                        .value(&self.name)
                        .id("name")
                        .width(300)
                        .action(|s, v: String| s.name = v);
                }
                for i in 0..40 {
                    ui.hstack().id(format!("row_{i}")).children(|ui| {
                        ui.text(format!("Row {i}"));
                        ui.button("x").action(|_| {});
                    });
                }
            });
        });
    }
}

fn stats(mut xs: Vec<i64>) -> String {
    xs.sort_unstable();
    format!("min {}  median {}  max {}", xs[0], xs[xs.len() / 2], xs[xs.len() - 1])
}

fn main() {
    let arm = std::env::args().nth(1).unwrap_or_else(|| "bound".into());
    let n: usize = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(101);
    testing::run(move || {
        let bound = arm == "bound";
        let mut ui = Headless::new(Typing {
            bound,
            ..Typing::default()
        })
        .expect("the typing app starts");
        let all = |ui: &Headless<Typing>| ui.counters().instructions.expect("no perf counters here") as i64;
        let (mut keys, mut builds) = (Vec::new(), Vec::new());
        for i in 0..n + 2 {
            let a = all(&ui);
            ui.click("name");
            let b = all(&ui);
            let b0 = ui.counters().builds;
            let c = all(&ui);
            ui.type_text("name", "x");
            let d = all(&ui);
            let built = ui.counters().builds - b0;
            if i >= 2 {
                keys.push((d - c) - (b - a));
                builds.push(built as i64);
            }
        }
        assert_eq!(ui.state().name.len(), n + 2, "every keystroke wrote the field");
        println!("typing ({arm}): {n} samples");
        println!("  one keystroke    instructions {}", stats(keys));
        println!("  builds per key   {}", stats(builds));
    });
}
