// Tutorial 15: StatusBar
// ========================
// Information display at window bottom.
// Ported from crymbleui's `tutorials/tutorial-15.cr`.
//
// Key concepts:
// - `ui.statusbar().text(..)` displays status at bottom
// - Commonly shows: current state, hints, coordinates
// - Can be updated dynamically via state
//
// Run with: cargo run -p ports --bin port -- tutorial_15

use crymbleui::{App, Ui};

pub struct StatusBarDemo {
    pub click_count: i32,
    pub last_action: String,
}

impl Default for StatusBarDemo {
    fn default() -> Self {
        StatusBarDemo { click_count: 0, last_action: "Ready".to_string() }
    }
}

impl App for StatusBarDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("StatusBar Demo", 500, 300).children(|ui| {
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("Click buttons to update the status bar:");

                ui.hstack().spacing(10.0).children(|ui| {
                    ui.button("Action A").action(|s| {
                        s.click_count += 1;
                        s.last_action = "Action A".to_string();
                    });

                    ui.button("Action B").action(|s| {
                        s.click_count += 1;
                        s.last_action = "Action B".to_string();
                    });

                    ui.button("Reset").action(|s| {
                        s.click_count = 0;
                        s.last_action = "Reset".to_string();
                    });
                });

                ui.spacer();
            });

            ui.statusbar().text(format!("Clicks: {} | Last: {}", self.click_count, self.last_action));
        });
    }
}
