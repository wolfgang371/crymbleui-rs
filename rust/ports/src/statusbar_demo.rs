// StatusBar Demo - Hover over buttons!
// Ported from crymbleui's `examples/statusbar_demo.cr`.
//
// Each button carries a hover text in its user data; the app's `on_hover_change` reads the hovered widget's and shows
// it in the status bar (or "Ready" when the pointer is over nothing that has one).
//
// Run with: cargo run -p ports --bin port -- statusbar_demo

use crymbleui::{App, Commands, Ui};

#[derive(Default)]
pub struct StatusBarApp {
    pub clicks: i32,
}

impl App for StatusBarApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("StatusBar Demo - Hover over buttons!", 600, 400).children(|ui| {
            // Main content area
            ui.vstack().spacing(15.0).padding(10.0).children(|ui| {
                ui.cpu_monitor();
                ui.text("StatusBar Demo").font_scale(5);
                ui.text("Hover over buttons to see messages in the status bar").font_scale(0);
                ui.text(format!("Clicks: {}", self.clicks)).font_scale(2);

                // Set user_data on buttons for statusbar to read
                ui.button("Increment Counter")
                    .user_data(&[("hover_text", "Click to increment the counter")])
                    .action(|s| s.clicks += 1);

                ui.button("Decrement Counter")
                    .user_data(&[("hover_text", "Click to decrement the counter")])
                    .action(|s| s.clicks -= 1);

                ui.button("Reset Counter")
                    .user_data(&[("hover_text", "Click to reset the counter to zero")])
                    .action(|s| s.clicks = 0);
            });

            // StatusBar as direct child of window (positioned at bottom automatically)
            let status = ui.statusbar().text("Ready").font_scale(5).handle();

            // Wire up hover changes to update statusbar
            ui.on_hover_change(move |s| {
                let text = s.hovered_widget().and_then(|w| w.user_data("hover_text"));
                status.set_text(text.as_deref().unwrap_or("Ready"));
            });
        });
    }
}
