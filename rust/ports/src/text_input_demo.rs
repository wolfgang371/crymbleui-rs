// TextInputDemo
// Ported from crymbleui's `examples/text_input_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- text_input_demo

use crymbleui::{App, Color, TextInputMode, Ui};

// Demo application showcasing TextInput widget
pub struct TextInputDemo {
    // Form fields
    pub username: String,
    pub email: String,
    pub message: String,

    // Track submissions
    pub submitted: bool,
}

impl Default for TextInputDemo {
    fn default() -> Self {
        TextInputDemo {
            username: String::new(),
            email: String::new(),
            message: "Hello, World!".to_string(),
            submitted: false,
        }
    }
}

impl App for TextInputDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("TextInput Demo", 500, 600).children(|ui| {
            ui.vstack().spacing(15.0).children(|ui| {
                ui.cpu_monitor();
                ui.text("TextInput Widget Demo").font_scale(5);

                // Username field (QuickEntry mode for grid-like navigation)
                ui.text("Username:").font_scale(0);
                ui.text_input()
                    .value(&self.username)
                    .placeholder("Enter username...")
                    .width(300.0)
                    .mode(TextInputMode::QuickEntry)
                    .action(|s, v| s.username = v);

                // Email field
                ui.text("Email:").font_scale(0);
                ui.text_input()
                    .value(&self.email)
                    .placeholder("your@email.com")
                    .width(300.0)
                    .mode(TextInputMode::QuickEntry)
                    .action(|s, v| s.email = v);

                // Pre-filled field
                ui.text("Message:").font_scale(0);
                ui.text_input()
                    .value(&self.message)
                    .width(300.0)
                    .mode(TextInputMode::QuickEntry)
                    .action(|s, v| s.message = v);

                // Submit button
                ui.button("Submit").action(|s| {
                    s.submitted = true;
                });

                // Show current values
                ui.text("Current Values:").font_scale(2);
                ui.text(format!("Username: '{}'", self.username)).font_scale(-1);
                ui.text(format!("Email: '{}'", self.email)).font_scale(-1);
                ui.text(format!("Message: '{}'", self.message)).font_scale(-1);

                if self.submitted {
                    ui.text("Form submitted!").font_scale(0).color(Color { r: 0, g: 150, b: 0, a: 255 });
                }

                // Reset button
                ui.button("Reset").action(|s| {
                    s.username = String::new();
                    s.email = String::new();
                    s.message = "Hello, World!".to_string();
                    s.submitted = false;
                });
            });
        });
    }
}
