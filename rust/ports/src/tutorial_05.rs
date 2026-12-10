// Tutorial 05: State Management
// ==============================
// Reactive state with automatic UI updates.
// Ported from crymbleui's `tutorials/tutorial-05.cr`.
//
// Key concepts:
// - The app's fields are its state
// - Changing state triggers rebuild (UI updates automatically)
// - An action sets the state through `s` (`s.count += 1`)
// - State is preserved across rebuilds
//
// Run with: cargo run -p ports --bin port -- tutorial_05

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct CounterApp {
    // Reactive state - UI rebuilds when this changes
    pub count: i32,
}

impl App for CounterApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Counter", 400, 200).children(|ui| {
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text(format!("Count: {}", self.count)).font_scale(3);

                ui.hstack().spacing(10.0).children(|ui| {
                    ui.button("- Decrement").action(|s| s.count -= 1);
                    ui.button("+ Increment").action(|s| s.count += 1);
                    ui.button("Reset").action(|s| s.count = 0);
                });
            });
        });
    }
}
