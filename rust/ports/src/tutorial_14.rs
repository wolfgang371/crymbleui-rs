// Tutorial 14: Popup & Overlays
// ==============================
// Floating popup containers.
// Ported from crymbleui's `tutorials/tutorial-14.cr`.
//
// Key concepts:
// - `ui.popup(..).width(..).height(..).children(|ui| ..)`
// - Popups float above other content (high z-index)
// - Auto-sizing when `.width(..)`/`.height(..)` omitted
// - Click outside to close (with callback)
// - Use for tooltips, dropdowns, context menus
//
// Run with: cargo run -p ports --bin port -- tutorial_14

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct PopupDemo {
    pub show_popup: bool,
}

impl App for PopupDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Popup Demo", 500, 350).children(|ui| {
            ui.vstack().spacing(20.0).padding(20.0).children(|ui| {
                ui.text("Click the button to show a popup:");

                ui.button(if self.show_popup { "Hide Popup" } else { "Show Popup" })
                    .action(|s| s.show_popup = !s.show_popup);

                ui.text("The popup appears as an overlay.");
            });

            if self.show_popup {
                ui.popup(150.0, 120.0).padding(15.0).children(|ui| {
                    ui.vstack().spacing(10.0).children(|ui| {
                        ui.text("I'm a popup!");
                        ui.text("I float above content.");
                        ui.button("Close me").action(|s| s.show_popup = false);
                    });
                });
            }
        });
    }
}
