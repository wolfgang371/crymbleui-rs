// Window Panels Demo (V2)
// Ported from crymbleui's `examples/panels_demo.cr`.
//
// Demonstrates:
// - Multiple floating panels within a window
// - Draggable panels (drag title bar to move)
// - Resizable panels (drag edges/corners to resize)
// - Closeable panels (X button in title bar)
// - Z-ordering (click panel to bring to front)
// - Panel content layout adapts to resize
//
// The original prints seven lines at the top level before it starts ("Starting Window Panels Demo (V2)...", ...): they
// belong to its `main`, and a port has none of its own (`--bin port` is its main), so they are not here.
//
// Run with: cargo run -p ports --bin port -- panels_demo

use crymbleui::widget::WindowPanel;
use crymbleui::{Alignment, App, Color, Commands, Ui};

#[derive(Default)]
pub struct PanelsDemo {
    pub click_count: i32,
}

impl App for PanelsDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("CrymbleUI - Window Panels Demo", 800, 600).children(|ui| {
            // CPU monitor overlay in top-right corner (high z_index to stay on top of panels)
            ui.aligned_layer(Alignment::TopRight).margin(10.0).z_index(100).children(|ui| {
                ui.cpu_monitor();
            });

            // Main content area
            ui.vstack().id("main_content").spacing(10.0).children(|ui| {
                ui.text("Window Panels Demo (V2)")
                    .id("title")
                    .font_scale(5)
                    .color(Color::new(0, 100, 180));

                ui.text("Try the interactive features:").id("subtitle").font_scale(1);

                ui.text("• Drag title bar to move panels").font_scale(-1);

                ui.text("• Drag edges/corners to resize panels").font_scale(-1);

                ui.text("• Click X button to close panels").font_scale(-1);

                ui.text("• Click any panel to bring it to front").font_scale(-1);

                ui.text(format!("Click count: {}", self.click_count)).id("counter").font_scale(1);
            });

            // Floating panel 1 - Tools
            ui.window_panel("Tools", 50.0, 100.0, 200.0, 150.0).id("tools_panel").children(|ui| {
                ui.vstack().spacing(5.0).children(|ui| {
                    ui.text("Tool Panel").font_scale(-1);

                    ui.button("Increment").font_scale(-1).padding(5.0).action(|s| {
                        s.click_count += 1;
                    });

                    ui.button("Decrement").font_scale(-1).padding(5.0).action(|s| {
                        s.click_count -= 1;
                    });

                    ui.button("Reset")
                        .font_scale(-1)
                        .padding(5.0)
                        .background_color(Color::new(180, 0, 0))
                        .border_color(Color::new(140, 0, 0))
                        .action(|s| {
                            s.click_count = 0;
                        });
                });
            });

            // Floating panel 2 - Inspector
            ui.window_panel("Inspector", 550.0, 100.0, 220.0, 200.0).id("inspector_panel").children(|ui| {
                ui.vstack().spacing(5.0).children(|ui| {
                    ui.text("Inspector Panel").font_scale(-1);

                    ui.text(format!("Count: {}", self.click_count)).font_scale(-2);
                    ui.text(format!("Even: {}", self.click_count % 2 == 0)).font_scale(-2);
                    ui.text(format!("Odd: {}", self.click_count % 2 != 0)).font_scale(-2);
                    ui.text(format!("Positive: {}", self.click_count > 0)).font_scale(-2);
                    ui.text(format!("Negative: {}", self.click_count < 0)).font_scale(-2);
                });
            });

            // Floating panel 3 - Info
            ui.window_panel("Info", 300.0, 350.0, 200.0, 120.0).id("info_panel").children(|ui| {
                ui.vstack().spacing(5.0).children(|ui| {
                    ui.text("Info Panel").font_scale(-1);
                    ui.text("Version: 1.0").font_scale(-2);
                    ui.text(format!("Open Panels: {}", self.open_panel_count())).font_scale(-2);
                    ui.text("Framework: CrymbleUI").font_scale(-2);
                });
            });
        });
    }
}

// The original's def: the count of the open panels, read off the tree shown
impl PanelsDemo {
    // Count open (non-closed) panels in current widget tree
    fn open_panel_count(&self) -> usize {
        // Default to 3 if no root yet (initial build)
        let Some(r) = self.root() else { return 3 };
        r.find_all::<WindowPanel>().iter().filter(|p| p.closed() == Some(false)).count()
    }
}
