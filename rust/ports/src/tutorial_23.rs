// Tutorial 23: Theme Switcher
// ===========================
// Demonstrates runtime theme switching, custom app background color, and disabled buttons.
// Ported from crymbleui's `tutorials/tutorial-23.cr`.
//
// Key concepts:
// - `Theme::set(ThemeName::Light)` / `Theme::set(ThemeName::Dark)` for runtime theme switching
// - All widgets pick up `Theme::current()` colors on rebuild
// - Override `app_background_color` for custom window background
// - `.handle().set_enabled(false)` controls clickability with visual feedback
//
// Run with: cargo run -p ports --bin port -- tutorial_23

use crymbleui::{App, Color, Theme, ThemeName, Ui};

pub struct Tutorial23App {
    pub current_theme: ThemeName,
    pub notify: bool,
    pub input_value: String,
    pub bg_mode: &'static str, // "theme", "green", "blue": the original's Symbol, by its text
}

impl Default for Tutorial23App {
    fn default() -> Self {
        Tutorial23App { current_theme: ThemeName::Light, notify: false, input_value: String::new(), bg_mode: "theme" }
    }
}

impl App for Tutorial23App {
    // Custom window background color based on bg_mode
    fn app_background_color(&self) -> Option<Color> {
        match self.bg_mode {
            "green" => Some(Color::new(0, 40, 0)),
            "blue" => Some(Color::new(0, 0, 40)),
            _ => None, // use theme default
        }
    }

    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 23: Theme Switcher", 700, 550).children(|ui| {
            ui.menubar().children(|ui| {
                ui.menu("View").children(|ui| {
                    ui.menu_item("Light Theme").checked(self.current_theme == ThemeName::Light).checkable(true).action(|s| {
                        Theme::set(ThemeName::Light);
                        s.current_theme = ThemeName::Light;
                    });
                    ui.menu_item("Dark Theme").checked(self.current_theme == ThemeName::Dark).checkable(true).action(|s| {
                        Theme::set(ThemeName::Dark);
                        s.current_theme = ThemeName::Dark;
                    });
                    ui.separator();
                    ui.menu_item("Background: Theme Default").checked(self.bg_mode == "theme").checkable(true).action(|s| {
                        s.bg_mode = "theme";
                    });
                    ui.menu_item("Background: Dark Green").checked(self.bg_mode == "green").checkable(true).action(|s| {
                        s.bg_mode = "green";
                    });
                    ui.menu_item("Background: Dark Blue").checked(self.bg_mode == "blue").checkable(true).action(|s| {
                        s.bg_mode = "blue";
                    });
                });
            });

            ui.vstack().padding(15.0).spacing(10.0).background_color(Theme::current().panel_background).children(|ui| {
                ui.text(format!("Current theme: {}, background: {}", self.current_theme, self.bg_mode));

                ui.separator();

                ui.hstack().spacing(10.0).children(|ui| {
                    ui.button("Click Me").action(|_| {});
                    ui.button("Another Button").action(|_| {});
                    let b = ui.button("Disabled").action(|_| {}).handle();
                    b.set_enabled(false);
                });

                ui.separator();

                ui.text_input().value(&self.input_value).placeholder("Type here...").action(|s, v| s.input_value = v);

                ui.separator();

                ui.checkbox("Enable notifications", self.notify).action(|s| s.notify = !s.notify);

                ui.separator();

                ui.combo_box().items(&["Option A", "Option B", "Option C"]).width(200.0);

                ui.separator();

                ui.text("Disabled buttons appear greyed out and don't respond to clicks.");
                ui.text("Custom backgrounds are set via app_background_color override.");
                ui.text("Try View menu to switch theme and background.");
            });

            ui.statusbar().text(format!("Theme: {} | Background: {}", self.current_theme, self.bg_mode));
        });
    }
}
