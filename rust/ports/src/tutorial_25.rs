// Tutorial 25: TreeNode
// =====================
// Collapsible tree sections for hierarchical content.
// Ported from crymbleui's `tutorials/tutorial-25.cr`.
//
// Key concepts:
// - `ui.tree_node(header).expanded(..).children(|ui| ..)` creates a collapsible section
// - Tree nodes can be nested to arbitrary depth
// - `.font_scale(..)` and `.text_color(..)` customize the header appearance
//
// Run with: cargo run -p ports --bin port -- tutorial_25

use crymbleui::{App, CRYMBLEUI_VERSION, Color, ScrollDirection, Ui};

#[derive(Default)]
pub struct Tutorial25App {
    pub click_count: i32,
}

impl App for Tutorial25App {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 25: TreeNode", 500, 500).children(|ui| {
            ui.vstack().padding(15.0).spacing(10.0).children(|ui| {
                ui.text("Collapsible Tree Sections").font_scale(1);

                ui.expanded().children(|ui| ui.scroll_view().direction(ScrollDirection::Vertical).children(|ui| {
                    ui.vstack().spacing(4.0).children(|ui| {
                        ui.tree_node("Getting Started").expanded(true).font_scale(1).children(|ui| {
                            ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                                ui.text("CrymbleUI is a declarative GUI framework for Crystal.");
                                ui.text("It uses a reactive state model for automatic UI updates.");
                            });
                        });

                        ui.tree_node("Widgets").expanded(true).children(|ui| {
                            ui.vstack().padding(10.0).spacing(4.0).children(|ui| {
                                ui.tree_node("Basic Widgets").expanded(true).children(|ui| {
                                    ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                                        ui.text("- Button: clickable actions");
                                        ui.text("- Text: display labels");
                                        ui.text("- TextInput: text entry");
                                        ui.text("- Checkbox: boolean toggles");
                                        ui.text("- ComboBox: dropdown selection");
                                    });
                                });

                                ui.tree_node("Layout Widgets").children(|ui| {
                                    ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                                        ui.text("- VStack: vertical arrangement");
                                        ui.text("- HStack: horizontal arrangement");
                                        ui.text("- Expanded: fill remaining space");
                                        ui.text("- ScrollView: scrollable content");
                                        ui.text("- RecursiveGrid: auto-spanning grids");
                                    });
                                });

                                ui.tree_node("Advanced Widgets").children(|ui| {
                                    ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                                        ui.text("- VirtualMatrix: large scrollable tables");
                                        ui.text("- WindowPanel: floating panels");
                                        ui.text("- TreeNode: collapsible sections (this!)");
                                        ui.text("- Image: display images");
                                    });
                                });
                            });
                        });

                        ui.tree_node("Interactive Example").children(|ui| {
                            ui.vstack().padding(10.0).spacing(8.0).children(|ui| {
                                ui.text("Buttons work inside tree nodes:");
                                ui.hstack().spacing(10.0).children(|ui| {
                                    ui.button("Click me").action(|s| s.click_count += 1);
                                    ui.text(format!("Clicked: {} times", self.click_count));
                                });
                            });
                        });

                        ui.tree_node("About").text_color(Color::new(150, 150, 150)).children(|ui| {
                            ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                                ui.text(format!("CrymbleUI v{CRYMBLEUI_VERSION}")).font_scale(-1).color(Color::new(150, 150, 150));
                            });
                        });
                    });
                }));
            });
        });
    }
}
