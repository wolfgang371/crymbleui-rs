// Tutorial 19: Drag and Drop
// ===========================
// Type-safe drag and drop with accept_types filtering.
// Ported from crymbleui's `tutorials/tutorial-19.cr`.
//
// Key concepts:
// - `ui.draggable(..).children(|ui| ..)` for draggable items
// - `ui.drop_zone(..).on_drop(|s, data, pos| ..).children(|ui| ..)` for drop targets
// - `ui.drop_zone(&[..])`: the accept types, an array of type strings that the zone accepts
// - Built-in types: `DragData::text(..)` ("text"), `DragData::widget(..)` ("widget")
// - Zones only highlight/accept matching types!
//
// Run with: cargo run -p ports --bin port -- tutorial_19

use crymbleui::{App, Color, DragData, Ui};

pub struct DragDropDemo {
    pub last_drop: String,
}

impl Default for DragDropDemo {
    fn default() -> Self {
        DragDropDemo {
            last_drop: "(none)".to_string(),
        }
    }
}

impl App for DragDropDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Drag & Drop Demo", 550, 300).children(|ui| {
            ui.vstack().spacing(20.0).padding(20.0).children(|ui| {
                ui.text("Drag items to matching drop zones:");

                ui.text("Draggable items:");
                ui.hstack().spacing(15.0).children(|ui| {
                    // Text items (type: "text")
                    ui.draggable(Some(DragData::text("Note A"))).children(|ui| {
                        ui.hstack()
                            .padding(8.0)
                            .background_color(Color { r: 100, g: 150, b: 200, a: 255 })
                            .children(|ui| {
                                ui.text("Note A").color(Color { r: 255, g: 255, b: 255, a: 255 });
                            });
                    });

                    ui.draggable(Some(DragData::text("Note B"))).children(|ui| {
                        ui.hstack()
                            .padding(8.0)
                            .background_color(Color { r: 100, g: 150, b: 200, a: 255 })
                            .children(|ui| {
                                ui.text("Note B").color(Color { r: 255, g: 255, b: 255, a: 255 });
                            });
                    });

                    // Widget items (type: "widget") - using a button as the widget reference
                    let item = ui.unplaced(|ui| ui.button("Item").action(|_| {}).handle());
                    ui.draggable(Some(DragData::widget(item))).children(|ui| {
                        ui.hstack()
                            .padding(8.0)
                            .background_color(Color { r: 200, g: 150, b: 100, a: 255 })
                            .children(|ui| {
                                ui.text("Widget").color(Color { r: 50, g: 50, b: 50, a: 255 });
                            });
                    });
                });

                ui.text("Drop zones (only accept matching types):");
                ui.hstack().spacing(15.0).children(|ui| {
                    // Only accepts "text" type
                    ui.drop_zone(&["text"])
                        .on_drop(|s, data, _pos| {
                            s.last_drop = format!("Text zone: {}", data.display_text().unwrap_or_default());
                        })
                        .children(|ui| {
                            ui.vstack().padding(10.0).children(|ui| {
                                ui.text("Text Zone");
                                ui.text("(accepts: text)").font_scale(-1);
                            });
                        });

                    // Only accepts "widget" type
                    ui.drop_zone(&["widget"])
                        .on_drop(|s, data, _pos| {
                            s.last_drop = format!("Widget zone: {}", data.display_text().unwrap_or_default());
                        })
                        .children(|ui| {
                            ui.vstack().padding(10.0).children(|ui| {
                                ui.text("Widget Zone");
                                ui.text("(accepts: widget)").font_scale(-1);
                            });
                        });
                });

                ui.text(format!("Last drop: {}", self.last_drop));
            });
        });
    }
}
