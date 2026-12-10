// Tutorial 16: Keyboard Focus
// ============================
// Tab navigation between focusable widgets.
// Ported from crymbleui's `tutorials/tutorial-16.cr`.
//
// Key concepts:
// - Tab/Shift+Tab cycles through focusable widgets
// - Buttons, TextInputs, Checkboxes are focusable by default
// - Focused widget shows highlight border
// - Enter/Space activates focused buttons
// - Arrow keys navigate within some widgets
//
// Run with: cargo run -p ports --bin port -- tutorial_16

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct FocusDemo {
    pub value1: String,
    pub value2: String,
    pub checked: bool,
}

impl App for FocusDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Focus Demo", 450, 300).children(|ui| {
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("Press Tab to move between widgets:");
                ui.text("(Focus is shown with a highlight border)");

                ui.text_input().value(&self.value1).placeholder("First input").action(|s, val| {
                    s.value1 = val;
                });

                ui.text_input().value(&self.value2).placeholder("Second input").action(|s, val| {
                    s.value2 = val;
                });

                ui.checkbox("A checkbox", self.checked).action(|s| {
                    s.checked = !s.checked;
                });

                ui.hstack().spacing(10.0).children(|ui| {
                    ui.button("Button A").action(|_| println!("A pressed"));
                    ui.button("Button B").action(|_| println!("B pressed"));
                    ui.button("Button C").action(|_| println!("C pressed"));
                });
            });
        });
    }
}
