// Tutorial 04: HStack Layout
// ===========================
// Horizontal stacking of widgets.
// Ported from crymbleui's `tutorials/tutorial-04.cr`.
//
// Key concepts:
// - `hstack` arranges children left-to-right
// - `.spacing(..)`: gap between children (in pixels)
// - `.padding(..)`: space around all children
// - Combine with `vstack` for complex layouts
//
// Run with: cargo run -p ports --bin port -- tutorial_04

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct HStackDemo;

impl App for HStackDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("HStack Demo", 500, 200).children(|ui| {
            ui.vstack().spacing(20.0).padding(20.0).children(|ui| {
                ui.text("Buttons in a row:");

                ui.hstack().spacing(10.0).children(|ui| {
                    ui.button("Left").action(|_| println!("Left clicked"));
                    ui.button("Middle").action(|_| println!("Middle clicked"));
                    ui.button("Right").action(|_| println!("Right clicked"));
                });
            });
        });
    }
}
