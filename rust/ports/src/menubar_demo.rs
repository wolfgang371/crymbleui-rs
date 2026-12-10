// Demo application showcasing menu bar features
// Ported from crymbleui's `examples/menubar_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- menubar_demo

use crymbleui::{App, Commands, Theme, ThemeName, Ui};

pub struct MenuBarDemo {
    // State for checkable menu items
    pub dark_mode: bool,
    pub show_toolbar: bool,
    pub show_statusbar: bool,

    // Counter for testing menu actions
    pub action_count: i32,
}

impl Default for MenuBarDemo {
    fn default() -> Self {
        MenuBarDemo { dark_mode: false, show_toolbar: true, show_statusbar: true, action_count: 0 }
    }
}

impl App for MenuBarDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("MenuBar Demo", 800, 600).children(|ui| {
            // Handle close request (X button, Alt+F4, etc.)
            ui.on_closed(|s| {
                // Can save data, show dialogs, etc.
                println!("Close requested! Action count: {}", s.action_count);
                // Call quit() to actually close
                s.quit();
            });

            // Window menubar at top
            ui.menubar().children(|ui| {
                ui.menu("File").children(|ui| {
                    ui.menu_item("New").shortcut("^N").action(|s| {
                        s.action_count += 1;
                    });
                    ui.menu_item("Open").shortcut("^O").action(|s| {
                        s.action_count += 1;
                    });
                    ui.menu_item("Save").shortcut("^S").action(|s| {
                        s.action_count += 1;
                    });
                    ui.separator();
                    ui.menu_item("Exit").shortcut("Alt+F4").action(|s| {
                        // Quit the application
                        s.quit();
                    });
                });

                ui.menu("Edit").children(|ui| {
                    ui.menu_item("Cut").shortcut("^X").action(|s| {
                        s.action_count += 1;
                    });
                    ui.menu_item("Copy").shortcut("^C").action(|s| {
                        s.action_count += 1;
                    });
                    ui.menu_item("Paste").shortcut("^V").action(|s| {
                        s.action_count += 1;
                    });
                });

                ui.menu("View").children(|ui| {
                    ui.menu_item("Dark Mode").checked(self.dark_mode).action(|s| {
                        s.dark_mode = !s.dark_mode;
                        Theme::set(if s.dark_mode { ThemeName::Dark } else { ThemeName::Light });
                    });
                    ui.menu_item("Show Toolbar").checked(self.show_toolbar).action(|s| {
                        s.show_toolbar = !s.show_toolbar;
                    });
                    ui.menu_item("Show Statusbar").checked(self.show_statusbar).action(|s| {
                        s.show_statusbar = !s.show_statusbar;
                    });
                });

                ui.menu("Help").children(|ui| {
                    ui.menu_item("Documentation").action(|s| {
                        s.action_count += 1;
                    });
                    ui.menu_item("About").action(|s| {
                        s.action_count += 1;
                    });
                });
            });

            // Main content
            ui.vstack().spacing(20.0).children(|ui| {
                ui.cpu_monitor();

                ui.text("MenuBar Demo").font_scale(5);
                ui.text(format!("Menu action count: {}", self.action_count)).font_scale(1);

                ui.text("View Options:").font_scale(2);
                ui.text(format!("Dark Mode: {}", self.dark_mode)).font_scale(0);
                ui.text(format!("Show Toolbar: {}", self.show_toolbar)).font_scale(0);
                ui.text(format!("Show Statusbar: {}", self.show_statusbar)).font_scale(0);

                ui.button("Reset Counter").shortcut("^R").action(|s| {
                    s.action_count = 0;
                });
            });

            // Floating panel with its own menubar
            ui.window_panel("Tools", 50.0, 100.0, 300.0, 250.0).children(|ui| {
                ui.menubar().children(|ui| {
                    ui.menu("Options").children(|ui| {
                        ui.menu_item("Settings").action(|s| {
                            s.action_count += 1;
                        });
                        ui.menu_item("Preferences").action(|s| {
                            s.action_count += 1;
                        });
                    });

                    ui.menu("Tools").children(|ui| {
                        ui.menu_item("Export").action(|s| {
                            s.action_count += 1;
                        });
                        ui.menu_item("Import").action(|s| {
                            s.action_count += 1;
                        });
                    });
                });

                ui.vstack().children(|ui| {
                    ui.text("Panel with MenuBar").font_scale(1);
                    ui.text("Notice the menubar is").font_scale(-1);
                    ui.text("below the panel title").font_scale(-1);
                });
            });
        });
    }
}
