// Tutorial 17: Keyboard Shortcuts
// =================================
// Explicit shortcuts on widgets and built-in framework shortcuts.
// Ported from crymbleui's `tutorials/tutorial-17.cr`.
//
// Key concepts:
// EXPLICIT (user-defined on widgets):
// - `ui.button(..).shortcut(..).action(|s| ..)` for Ctrl+S
// - `ui.menu_item(..).shortcut(..).action(|s| ..)` in menus
// - Format: "^X" = Ctrl+X (Cmd+X on Mac)
//
// BUILT-IN (always available):
// - Ctrl++/- or Ctrl+MouseWheel: zoom in/out
// - Ctrl+0: reset zoom to 100%
// - Ctrl+M: toggle maximize on focused panel
//
// Run with: cargo run -p ports --bin port -- tutorial_17

use crymbleui::{App, Commands, Ui};

pub struct ShortcutsDemo {
    pub message: String,
}

impl Default for ShortcutsDemo {
    fn default() -> Self {
        ShortcutsDemo { message: "Try the shortcuts!".to_string() }
    }
}

impl App for ShortcutsDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Shortcuts Demo", 550, 500).children(|ui| {
            ui.menubar().children(|ui| {
                ui.menu("File").children(|ui| {
                    ui.menu_item("New").shortcut("^N").action(|s| s.message = "New (Ctrl+N)".to_string());
                    ui.menu_item("Save").shortcut("^S").action(|s| s.message = "Save (Ctrl+S)".to_string());
                    ui.separator();
                    ui.menu_item("Quit").shortcut("^Q").action(|s| s.quit());
                });
            });

            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("Shortcuts on menu items (see File menu)");

                ui.text("---");
                ui.text("Shortcuts on buttons:");

                ui.hstack().spacing(10.0).children(|ui| {
                    ui.button("Open").shortcut("^O").action(|s| {
                        s.message = "Open (Ctrl+O)".to_string();
                    });

                    ui.button("Print").shortcut("^P").action(|s| {
                        s.message = "Print (Ctrl+P)".to_string();
                    });
                });

                ui.text("---");
                ui.text("Built-in shortcuts (always available):");
                ui.text("  Ctrl++/-  : Zoom in/out");
                ui.text("  Ctrl+0    : Reset zoom to 100%");
                ui.text("  Ctrl+M    : Maximize panel (see tutorial-12)");
                ui.text("  Ctrl+MouseWheel : Zoom");

                ui.spacer();

                ui.text(&self.message).font_scale(2);
            });
        });
    }
}
