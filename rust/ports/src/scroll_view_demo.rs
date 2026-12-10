// ScrollViewDemoApp
// Ported from crymbleui's `examples/scroll_view_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- scroll_view_demo

use crymbleui::{Alignment, App, Color, ScrollDirection, Ui};

#[derive(Default)]
pub struct ScrollViewDemoApp;

impl App for ScrollViewDemoApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("ScrollView Demo", 1000, 600).children(|ui| {
            // CPU monitor overlay in top-right corner
            ui.aligned_layer(Alignment::TopRight).margin(10.0).z_index(100).children(|ui| {
                ui.cpu_monitor();
            });

            ui.vstack().padding(10.0).spacing(10.0).children(|ui| {
                ui.text("ScrollView Demo - Three Scroll Directions")
                    .color(Color { r: 0, g: 0, b: 0, a: 255 })
                    .font_scale(2);

                // Three scroll views horizontally
                ui.expanded().children(|ui| {
                    ui.hstack().spacing(10.0).children(|ui| {
                        // 1. Vertical scrolling (left)
                        ui.expanded().children(|ui| {
                            ui.vstack().spacing(5.0).children(|ui| {
                                ui.text("Vertical").color(Color { r: 0, g: 100, b: 180, a: 255 }).font_scale(1);
                                ui.expanded().children(|ui| {
                                    ui.scroll_view()
                                        .direction(ScrollDirection::Vertical)
                                        .spacing(5.0)
                                        .padding(5.0)
                                        .id("vertical_scroll")
                                        .children(|ui| {
                                            for i in 0..32 {
                                                ui.button(format!("V-Button {}", i + 1)).action(move |_| {
                                                    println!("Clicked V-Button {}", i + 1);
                                                });
                                            }
                                        });
                                });
                            });
                        });

                        // 2. Horizontal scrolling (center)
                        ui.expanded().children(|ui| {
                            ui.vstack().spacing(5.0).children(|ui| {
                                ui.text("Horizontal").color(Color { r: 0, g: 100, b: 180, a: 255 }).font_scale(1);
                                ui.expanded().children(|ui| {
                                    ui.scroll_view()
                                        .direction(ScrollDirection::Horizontal)
                                        .spacing(5.0)
                                        .padding(5.0)
                                        .id("horizontal_scroll")
                                        .children(|ui| {
                                            for i in 0..32 {
                                                ui.button(format!("H-{}", i + 1)).action(move |_| {
                                                    println!("Clicked H-Button {}", i + 1);
                                                });
                                            }
                                        });
                                });
                            });
                        });

                        // 3. Both directions (right)
                        ui.expanded().children(|ui| {
                            ui.vstack().spacing(5.0).children(|ui| {
                                ui.text("Both").color(Color { r: 0, g: 100, b: 180, a: 255 }).font_scale(1);
                                ui.expanded().children(|ui| {
                                    ui.scroll_view()
                                        .direction(ScrollDirection::Both)
                                        .padding(5.0)
                                        .id("both_scroll")
                                        .children(|ui| {
                                            // Grid of buttons (wide and tall content)
                                            ui.vstack().spacing(5.0).children(|ui| {
                                                for row in 0..32 {
                                                    ui.hstack().spacing(5.0).children(|ui| {
                                                        for col in 0..32 {
                                                            ui.button(format!("{},{}", row, col)).action(move |_| {
                                                                println!("Clicked ({}, {})", row, col);
                                                            });
                                                        }
                                                    });
                                                }
                                            });
                                        });
                                });
                            });
                        });
                    });
                });
            });
        });
    }
}
