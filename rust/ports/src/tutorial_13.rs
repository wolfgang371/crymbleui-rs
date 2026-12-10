// Tutorial 13: MenuBar
// =====================
// Application menus with dropdown items.
// Ported from crymbleui's `tutorials/tutorial-13.cr`.
//
// Key concepts:
// - `ui.menubar().children(|ui| ..)` creates the menu bar at window top
// - `ui.menu(..).children(|ui| ..)` creates a dropdown menu
// - `ui.menu_item(..).action(|s| ..)` for clickable items
// - `ui.separator()` for visual dividers between items
// - Menus open on click, close on click-outside
//
// Note: For keyboard shortcuts, see tutorial-17.
//
// Run with: cargo run -p ports --bin port -- tutorial_13

use crymbleui::{App, Commands, Ui};

pub struct MenuBarDemo {
    pub status: String,
}

impl Default for MenuBarDemo {
    fn default() -> Self {
        MenuBarDemo { status: "Ready".to_string() }
    }
}

impl App for MenuBarDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("MenuBar Demo", 500, 300).children(|ui| {
            ui.menubar().children(|ui| {
                ui.menu("File").children(|ui| {
                    ui.menu_item("New").action(|s| s.status = "New file".to_string());
                    ui.menu_item("Open").action(|s| s.status = "Open file".to_string());
                    ui.menu_item("Save").action(|s| s.status = "Save file".to_string());
                    ui.separator();
                    ui.menu_item("Quit").action(|s| s.quit());
                });

                ui.menu("Edit").children(|ui| {
                    ui.menu_item("Undo").action(|s| s.status = "Undo".to_string());
                    ui.menu_item("Redo").action(|s| s.status = "Redo".to_string());
                    ui.separator();
                    ui.menu_item("Cut").action(|s| s.status = "Cut".to_string());
                    ui.menu_item("Copy").action(|s| s.status = "Copy".to_string());
                    ui.menu_item("Paste").action(|s| s.status = "Paste".to_string());
                });

                ui.menu("Help").children(|ui| {
                    ui.menu_item("About").action(|s| s.status = "About CrymbleUI".to_string());
                });
            });

            ui.vstack().padding(20.0).children(|ui| {
                ui.text(format!("Status: {}", self.status));
                ui.text("Click the menus above!");
            });
        });
    }
}
