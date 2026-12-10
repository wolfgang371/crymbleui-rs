// Tutorial 24: Image Widget
// =========================
// Displaying images with tinting and sizing options.
// Ported from crymbleui's `tutorials/tutorial-24.cr`.
//
// Key concepts:
// - `include_bytes!(..)` bakes a PNG/JPG into the binary at compile time, so the
//   standalone build needs no external files; `ui.image(..).width(..).height(..)` shows it.
//   (Pass a plain String path to `ui.image(..)` instead to load from disk at runtime.)
// - `.tint(..)`: applies a color tint (multiply blend)
// - Images auto-size to parent constraints if no explicit size given
//
// Run with: cargo run -p ports --bin port -- tutorial_24

use crymbleui::{App, Color, ImageSource, Ui};

// the bytes of the original's `embed_image("tutorials/crystal_logo.png")` (the original's file, under its path)
const LOGO_PNG: &[u8] = include_bytes!("assets/tutorials/crystal_logo.png");

#[derive(Default)]
pub struct Tutorial24App;

impl App for Tutorial24App {
    fn build(&self, ui: &mut Ui<Self>) {
        // the original's `LOGO = embed_image(..)`: named once, shown by reference
        let logo = ImageSource::new("tutorials/crystal_logo.png", Some(LOGO_PNG));
        ui.window("Tutorial 24: Image Widget", 600, 400).children(|ui| {
            ui.vstack().padding(15.0).spacing(15.0).children(|ui| {
                ui.text("Image Widget Examples").font_scale(1);

                ui.hstack().spacing(20.0).children(|ui| {
                    ui.vstack().spacing(5.0).children(|ui| {
                        ui.text("Original (128×128)").font_scale(-1);
                        ui.image(&logo).width(128.0).height(128.0);
                    });

                    ui.vstack().spacing(5.0).children(|ui| {
                        ui.text("Red tint").font_scale(-1);
                        ui.image(&logo)
                            .width(128.0)
                            .height(128.0)
                            .tint(Color { r: 255, g: 100, b: 100, a: 255 });
                    });

                    ui.vstack().spacing(5.0).children(|ui| {
                        ui.text("Blue tint").font_scale(-1);
                        ui.image(&logo)
                            .width(128.0)
                            .height(128.0)
                            .tint(Color { r: 100, g: 100, b: 255, a: 255 });
                    });

                    ui.vstack().spacing(5.0).children(|ui| {
                        ui.text("Semi-transparent").font_scale(-1);
                        ui.image(&logo)
                            .width(128.0)
                            .height(128.0)
                            .tint(Color { r: 255, g: 255, b: 255, a: 128 });
                    });
                });

                ui.separator();

                ui.text("Small (48×48):").font_scale(-1);
                ui.hstack().spacing(10.0).children(|ui| {
                    ui.image(&logo).width(48.0).height(48.0);
                    ui.image(&logo)
                        .width(48.0)
                        .height(48.0)
                        .tint(Color { r: 100, g: 255, b: 100, a: 255 });
                    ui.image(&logo)
                        .width(48.0)
                        .height(48.0)
                        .tint(Color { r: 255, g: 200, b: 50, a: 255 });
                });
            });
        });
    }
}
