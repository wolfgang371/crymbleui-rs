// DragDropDemo
// Ported from crymbleui's `examples/drag_drop_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- drag_drop_demo

use crymbleui::{App, Color, Composite, Drag, DragData, Placed, Slot, Ui};

crymbleui::data! {
    // Custom drag data for files (app-specific, not part of core)
    pub struct FileDragData { pub path: String }
}

impl Drag for FileDragData {
    const DATA_TYPE: &'static str = "file";
    fn display_text(&self) -> Option<&str> {
        Some(&self.path)
    }
}

#[derive(Default)]
pub struct DragDropDemo;

impl App for DragDropDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Drag & Drop Demo", 550, 280).children(|ui| {
            ui.vstack().spacing(15.0).children(|ui| {
                ui.text("Drag items - zones only accept matching types").font_scale(2);

                // Use nested custom widget classes
                ui.compose(DraggablesRow {});
                ui.compose(DropZonesRow {});
            });
        });
    }
}

crymbleui::data! {
    // Custom widget class for the draggable items row
    // Tests that DSL works inside nested custom widget classes
    pub struct DraggablesRow {}
}

impl Composite for DraggablesRow {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.hstack().id("draggables").spacing(10.0).children(|ui| {
        // Task cards (text type)
        ui.draggable(Some(DragData::text("Task A"))).children(|ui| {
            ui.hstack()
                .padding(8.0)
                .background_color(Color { r: 100, g: 150, b: 200, a: 255 })
                .children(|ui| {
                    ui.text("Task A").color(Color { r: 255, g: 255, b: 255, a: 255 });
                });
        });

        ui.draggable(Some(DragData::text("Task B"))).children(|ui| {
            ui.hstack()
                .padding(8.0)
                .background_color(Color { r: 100, g: 150, b: 200, a: 255 })
                .children(|ui| {
                    ui.text("Task B").color(Color { r: 255, g: 255, b: 255, a: 255 });
                });
        });

        // File icons (file type)
        ui.draggable(Some(DragData::new(FileDragData { path: "doc.txt".to_string() }))).children(|ui| {
            ui.hstack()
                .padding(8.0)
                .background_color(Color { r: 200, g: 170, b: 100, a: 255 })
                .children(|ui| {
                    ui.text("doc.txt").color(Color { r: 50, g: 50, b: 50, a: 255 });
                });
        });

        ui.draggable(Some(DragData::new(FileDragData { path: "img.png".to_string() }))).children(|ui| {
            ui.hstack()
                .padding(8.0)
                .background_color(Color { r: 200, g: 170, b: 100, a: 255 })
                .children(|ui| {
                    ui.text("img.png").color(Color { r: 50, g: 50, b: 50, a: 255 });
                });
        });
    })
    }
}

crymbleui::data! {
    // Custom widget class for the drop zones row
    // Tests that DSL works inside nested custom widget classes
    pub struct DropZonesRow {}
}

impl Composite for DropZonesRow {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.hstack().id("dropzones").spacing(10.0).children(|ui| {
        // Task list - accepts text
        ui.drop_zone(&["text"])
            .on_drop(|_, data, _pos| {
                println!("Task List received: {}", data.display_text().unwrap_or_default());
            })
            .children(|ui| {
                ui.vstack().padding(8.0).children(|ui| {
                    ui.text("Task List");
                    ui.text("(text)").font_scale(-1).color(Color { r: 120, g: 120, b: 120, a: 255 });
                });
            });

        // Folder - accepts file
        ui.drop_zone(&["file"])
            .on_drop(|_, data, _pos| {
                println!("Folder received: {}", data.display_text().unwrap_or_default());
            })
            .children(|ui| {
                ui.vstack().padding(8.0).children(|ui| {
                    ui.text("Folder");
                    ui.text("(file)").font_scale(-1).color(Color { r: 120, g: 120, b: 120, a: 255 });
                });
            });

        // Archive - accepts file
        ui.drop_zone(&["file"])
            .on_drop(|_, data, _pos| {
                println!("Archive received: {}", data.display_text().unwrap_or_default());
            })
            .children(|ui| {
                ui.vstack().padding(8.0).children(|ui| {
                    ui.text("Archive");
                    ui.text("(file)").font_scale(-1).color(Color { r: 120, g: 120, b: 120, a: 255 });
                });
            });
    })
    }
}
