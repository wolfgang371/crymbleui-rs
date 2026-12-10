// Tutorial 03: VStack Layout
// ===========================
// Vertical stacking of widgets.
// Ported from crymbleui's `tutorials/tutorial-03.cr`.
//
// Key concepts:
// - `vstack` arranges children top-to-bottom
// - `.spacing(..)`: gap between children (in pixels)
// - `.padding(..)`: space around all children
// - Children are laid out in order
//
// Run with: cargo run -p ports --bin port -- tutorial_03

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct VStackDemo;

impl App for VStackDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("VStack Demo", 400, 300).children(|ui| {
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("First item (top)");
                ui.text("Second item");
                ui.text("Third item");
                ui.text("Fourth item (bottom)");
            });
        });
    }
}
