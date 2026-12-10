// Tutorial 11: Styling Widgets
// =============================
// Customizing colors and fonts.
// Ported from crymbleui's `tutorials/tutorial-11.cr`.
//
// Key concepts:
// - `ui.text(..).color(..).font_scale(..)` for styled text
// - `ui.button(..).background_color(..).text_color(..).border_color(..)`
// - `.font_scale(..)`: -2 to +5 (0 = base size, each step ~1.2x)
// - `Color { r, g, b, a }` or predefined colors
//
// Run with: cargo run -p ports --bin port -- tutorial_11

use crymbleui::{App, Color, Ui};

#[derive(Default)]
pub struct StylingDemo;

impl App for StylingDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Styling Demo", 450, 300).children(|ui| {
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("Small text").font_scale(-1);
                ui.text("Normal text").font_scale(0);
                ui.text("Large text").font_scale(2);
                ui.text("Huge text").font_scale(4);

                ui.text("Colored text").color(Color { r: 255, g: 100, b: 100, a: 255 });

                ui.hstack().spacing(10.0).children(|ui| {
                    ui.button("Red")
                        .background_color(Color { r: 200, g: 50, b: 50, a: 255 })
                        .text_color(Color { r: 255, g: 255, b: 255, a: 255 })
                        .action(|_| {});

                    ui.button("Green")
                        .background_color(Color { r: 50, g: 200, b: 50, a: 255 })
                        .text_color(Color { r: 255, g: 255, b: 255, a: 255 })
                        .action(|_| {});

                    ui.button("Blue")
                        .background_color(Color { r: 50, g: 50, b: 200, a: 255 })
                        .text_color(Color { r: 255, g: 255, b: 255, a: 255 })
                        .action(|_| {});
                });
            });
        });
    }
}
