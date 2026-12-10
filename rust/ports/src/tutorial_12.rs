// Tutorial 12: WindowPanel
// =========================
// Floating, draggable, resizable panels.
// Ported from crymbleui's `tutorials/tutorial-12.cr`.
//
// Key concepts:
// - `ui.window_panel(..).children(|ui| ..)`
// - Drag by title bar, resize by edges/corners
// - Double-click title bar to maximize (or Ctrl+M)
// - `.closeable(..)` adds X button
// - `.z_index(..)`: controls stacking order
//
// Run with: cargo run -p ports --bin port -- tutorial_12

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct WindowPanelDemo;

impl App for WindowPanelDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("WindowPanel Demo", 600, 400).children(|ui| {
            ui.window_panel("Panel A", 20.0, 20.0, 200.0, 150.0).children(|ui| {
                ui.vstack().padding(10.0).children(|ui| {
                    ui.text("I'm Panel A");
                    ui.text("Drag my title bar!");
                });
            });

            ui.window_panel("Panel B", 250.0, 50.0, 200.0, 150.0).closeable(true).children(|ui| {
                ui.vstack().padding(10.0).children(|ui| {
                    ui.text("I'm Panel B");
                    ui.text("I have a close button");
                    ui.button("Click me").action(|_| println!("Panel B button!"));
                });
            });

            ui.window_panel("Resizable", 100.0, 200.0, 250.0, 120.0).resizable(true).children(|ui| {
                ui.vstack().padding(10.0).children(|ui| {
                    ui.text("Resize me from edges!");
                });
            });
        });
    }
}
