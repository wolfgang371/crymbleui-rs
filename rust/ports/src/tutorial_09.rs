// Tutorial 09: Expanded & Spacer
// ===============================
// Filling remaining space in layouts.
// Ported from crymbleui's `tutorials/tutorial-09.cr`.
//
// Key concepts:
// - `ui.expanded().children(|ui| ..)` makes widget fill remaining space
// - `ui.expanded().flex(N)` for proportional sizing (2x flex = 2x space)
// - `ui.spacer()` creates empty expanded space (pushes widgets apart)
//
// Run with: cargo run -p ports --bin port -- tutorial_09

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct ExpandedDemo;

impl App for ExpandedDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Expanded Demo", 500, 300).children(|ui| {
            ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
                ui.text("Spacer pushes button to bottom:");

                // Takes all remaining vertical space
                ui.spacer();

                ui.button("I'm at the bottom!").action(|_| {});

                ui.text("---");
                ui.text("Flex ratios (1:2:1):");

                ui.hstack().spacing(5.0).children(|ui| {
                    ui.expanded().flex(1).children(|ui| {
                        ui.button("1x").action(|_| {});
                    });
                    ui.expanded().flex(2).children(|ui| {
                        ui.button("2x (double width)").action(|_| {});
                    });
                    ui.expanded().flex(1).children(|ui| {
                        ui.button("1x").action(|_| {});
                    });
                });
            });
        });
    }
}
