// OverlayDemo
// Ported from crymbleui's `examples/overlay_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- overlay_demo

use crymbleui::{App, Ui};

// Simple Overlay Demo - Two Layers
// Root Layer (z=0): Window auto-stacks content
// Overlay Layer (z=1): Full-window semi-transparent overlay
#[derive(Default)]
pub struct OverlayDemo;

impl App for OverlayDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Overlay Demo", 400, 300).children(|ui| {
            // Root layer: auto-stacks vertically (no explicit vstack needed!)
            ui.button("Button 1").action(|_| println!("Button 1!"));
            ui.hstack().children(|ui| {
                ui.button("Button 2").action(|_| println!("Button 2!"));
                ui.button("Button 3").action(|_| println!("Button 3!"));
            });

            // Overlay layer: zero-config full-window overlay with bright text
            ui.layer().children(|ui| {
                ui.text("=== OVERLAY LAYER ===").font_scale(5);
                ui.cpu_monitor().font_scale(3);
                ui.button("Button 4").action(|_| println!("Button 4!"));
            });
        });
    }
}
