// Tutorial 08: ComboBox
// ======================
// Dropdown selection lists.
// Ported from crymbleui's `tutorials/tutorial-08.cr`.
//
// Key concepts:
// - `ui.combo_box().items(..).selected(..).action(|s, index, value| ..)` for dropdown
// - `.items(..)`: array of strings to choose from
// - `.selected(..)`: currently selected index (0-based)
// - Action receives selected index and value
//
// Run with: cargo run -p ports --bin port -- tutorial_08

use crymbleui::{App, Ui};

const FRUITS: [&str; 5] = ["Apple", "Banana", "Cherry", "Date", "Elderberry"];

#[derive(Default)]
pub struct ComboBoxDemo {
    pub selected_index: i32,
}

impl App for ComboBoxDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("ComboBox Demo", 400, 400).children(|ui| {
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("Select a fruit:");

                ui.combo_box()
                    .items(&FRUITS)
                    .selected(self.selected_index)
                    .action(|s, index, value| {
                        s.selected_index = index;
                        println!("Selected: {} (index {})", value, index);
                    });

                ui.text(format!("You selected: {}", FRUITS[self.selected_index as usize]));
            });
        });
    }
}
