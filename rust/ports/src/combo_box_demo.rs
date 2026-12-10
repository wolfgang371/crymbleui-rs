// Demo application showcasing ComboBox widget (new architecture)
// Ported from crymbleui's `examples/combo_box_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- combo_box_demo

use crymbleui::{App, Color, Ui};

pub struct ComboBoxDemo {
    // Fruits selection
    pub selected_fruit: String,
    pub fruit_index: i32,

    // Priority selection
    pub selected_priority: String,
    pub priority_index: i32,

    // Countries selection
    pub selected_country: String,
    pub country_index: i32,
}

impl Default for ComboBoxDemo {
    fn default() -> Self {
        ComboBoxDemo {
            selected_fruit: String::new(),
            fruit_index: 0,
            selected_priority: String::new(),
            // Default to "Normal"
            priority_index: 1,
            selected_country: String::new(),
            country_index: 0,
        }
    }
}

impl App for ComboBoxDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("ComboBox Demo", 600, 600).children(|ui| {
            ui.vstack().spacing(15.0).children(|ui| {
                ui.cpu_monitor();
                ui.text("ComboBox Widget Demo").font_scale(5);

                // Basic fruits list with per-item background colors
                ui.text("Select a Fruit:").font_scale(0);
                ui.combo_box()
                    .items(&["Apple", "Banana", "Cherry", "Date", "Elderberry", "Fig", "Grape"])
                    .selected(self.fruit_index)
                    .width(250.0)
                    .id("fruits")
                    .text_background_colors(&[
                        // Apple - light red
                        Color::new(255, 200, 200),
                        // Banana - light yellow
                        Color::new(255, 255, 180),
                        // Cherry - pink
                        Color::new(255, 180, 180),
                        // Date - tan
                        Color::new(220, 180, 140),
                        // Elderberry - light purple
                        Color::new(200, 180, 220),
                        // Fig - light green
                        Color::new(180, 220, 180),
                        // Grape - light purple
                        Color::new(200, 180, 220),
                    ])
                    .action(|s, idx, val| {
                        s.fruit_index = idx;
                        s.selected_fruit = val;
                    });

                // Priority list with single text background color
                ui.text("Priority Level:").font_scale(0);
                ui.combo_box()
                    .items(&["Critical", "Normal", "Low"])
                    .selected(self.priority_index)
                    .width(200.0)
                    .id("priority")
                    // Light orange for all
                    .text_background_color(Color::new(255, 240, 200))
                    .action(|s, idx, val| {
                        s.priority_index = idx;
                        s.selected_priority = val;
                    });

                // Countries list
                ui.text("Select a Country:").font_scale(0);
                ui.combo_box()
                    .items(&[
                        "Argentina",
                        "Australia",
                        "Austria",
                        "Belgium",
                        "Brazil",
                        "Canada",
                        "Chile",
                        "China",
                        "Colombia",
                        "Denmark",
                        "France",
                        "Germany",
                        "India",
                        "Japan",
                        "Mexico",
                    ])
                    .selected(self.country_index)
                    .width(300.0)
                    .id("countries")
                    .action(|s, idx, val| {
                        s.country_index = idx;
                        s.selected_country = val;
                    });

                // Show current selections
                ui.text("Current Selections:").font_scale(2);
                ui.text(format!(
                    "Fruit: {}",
                    if self.selected_fruit.is_empty() { "(none)" } else { &self.selected_fruit }
                ))
                .font_scale(-1);
                ui.text(format!(
                    "Priority: {}",
                    if self.selected_priority.is_empty() { "(none)" } else { &self.selected_priority }
                ))
                .font_scale(-1);
                ui.text(format!(
                    "Country: {}",
                    if self.selected_country.is_empty() { "(none)" } else { &self.selected_country }
                ))
                .font_scale(-1);

                // Instructions
                ui.text("Instructions:").font_scale(1);
                ui.text("- Click a ComboBox to open dropdown").font_scale(-2);
                ui.text("- Type to filter items").font_scale(-2);
                ui.text("- Use Ctrl++/- to zoom").font_scale(-2);
            });
        });
    }
}
