// Tutorial 20: Layers and Alignment
// ==================================
// Floating overlays with automatic positioning.
// Ported from crymbleui's `tutorials/tutorial-20.cr`.
//
// Key concepts:
// - `ui.layer().x(..).y(..)` creates floating overlay at explicit position
// - `ui.aligned_layer(..)` uses 9-point grid: TopLeft, Center, BottomRight, etc.
// - Layers auto-size to content, or use `.width(..)`/`.height(..)` for explicit size
// - `.z_index(..)` controls layer stacking order (higher = on top)
// - Transparent layers allow click-through to content below
//
// Run with: cargo run -p ports --bin port -- tutorial_20

use crymbleui::{Alignment, App, Color, Ui};

#[derive(Default)]
pub struct LayersDemo {
    pub click_count: i32,
}

impl App for LayersDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Layers Demo", 600, 400).children(|ui| {
            // Main content (z_index 0 by default)
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("Main Content Area").font_scale(3);
                ui.text("Click the button below - overlays don't block it!");

                ui.button(format!("Click me! ({})", self.click_count)).action(|s| {
                    s.click_count += 1;
                });

                ui.text("Layers render on top but transparent areas allow click-through.");
            });

            // =================================================================
            // Example 1: `aligned_layer` with TopRight (common pattern for HUDs)
            // =================================================================
            ui.aligned_layer(Alignment::TopRight).margin(10.0).z_index(100).children(|ui| {
                ui.hstack().padding(8.0).background_color(Color { r: 50, g: 50, b: 50, a: 200 }).children(|ui| {
                    ui.text("TopRight").font_scale(-1).color(Color { r: 255, g: 255, b: 255, a: 255 });
                });
            });

            // =================================================================
            // Example 2: `aligned_layer` with BottomLeft
            // =================================================================
            ui.aligned_layer(Alignment::BottomLeft).margin(10.0).z_index(100).children(|ui| {
                ui.hstack().padding(8.0).background_color(Color { r: 100, g: 50, b: 50, a: 200 }).children(|ui| {
                    ui.text("BottomLeft").font_scale(-1).color(Color { r: 255, g: 255, b: 255, a: 255 });
                });
            });

            // =================================================================
            // Example 3: Center-aligned layer (auto-sized to content)
            // =================================================================
            ui.aligned_layer(Alignment::BottomCenter).margin(10.0).z_index(50).children(|ui| {
                ui.hstack().padding(10.0).background_color(Color { r: 50, g: 80, b: 120, a: 220 }).children(|ui| {
                    ui.text("BottomCenter").font_scale(-1).color(Color { r: 255, g: 255, b: 255, a: 255 });
                });
            });

            // =================================================================
            // Example 4: Basic `ui.layer()` with explicit position
            // =================================================================
            ui.layer().x(10.0).y(10.0).z_index(200).children(|ui| {
                ui.hstack().padding(8.0).background_color(Color { r: 50, g: 100, b: 50, a: 200 }).children(|ui| {
                    ui.text("Explicit x=10, y=10").font_scale(-1).color(Color { r: 255, g: 255, b: 255, a: 255 });
                });
            });
        });
    }
}
