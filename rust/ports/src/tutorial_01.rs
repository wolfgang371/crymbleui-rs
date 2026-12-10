// Tutorial 01: Hello World
// =========================
// The simplest CrymbleUI application.
// Ported from crymbleui's `tutorials/tutorial-01.cr`.
//
// Key concepts:
// - Every app implements `crymbleui::App`
// - `build` writes the widget tree (its root must be a window)
// - `crymbleui::run(HelloWorld::default)` starts the event loop
//
// Run with: cargo run -p ports --bin port -- tutorial_01

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct HelloWorld;

impl App for HelloWorld {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Hello World", 400, 200).children(|ui| {
            ui.text("Hello, CrymbleUI!");
        });
    }
}
