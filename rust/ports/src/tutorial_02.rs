// Tutorial 02: Button
// ====================
// Buttons with click events.
// Ported from crymbleui's `tutorials/tutorial-02.cr`.
//
// Key concepts:
// - `ui.button(label).action(|s| ..)` creates a clickable button
// - The action is executed when clicked
// - Buttons respond to mouse clicks and keyboard (Enter/Space when focused)
//
// Run with: cargo run -p ports --bin port -- tutorial_02

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct ButtonDemo;

impl App for ButtonDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Button Demo", 400, 200).children(|ui| {
            ui.button("Click me!").action(|_| {
                println!("Button was clicked!");
            });
        });
    }
}
