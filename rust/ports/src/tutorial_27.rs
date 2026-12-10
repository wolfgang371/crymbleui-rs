// Tutorial 27: MultiComboBox
// ==========================
// A multi-select dropdown: checkable items with a tristate "(select all)" header.
// Click a checkbox to toggle (the list stays open); click a row body to pick one
// and close.
// Ported from crymbleui's `tutorials/tutorial-27.cr`.
//
// Key concepts:
// - `ui.combo_box_items(..).action(|s, new_set| ..)` builds a MultiComboBox
// - the action is handed the COMPLETE new selection on every change; the app stores it
//
// Run with: cargo run -p ports --bin port -- tutorial_27

use std::collections::BTreeSet;

use crymbleui::{App, Ui};

const FRUITS: [&str; 5] = ["Apple", "Banana", "Cherry", "Date", "Elderberry"];

pub struct Tutorial27App {
    pub selected: BTreeSet<i32>,
}

impl Default for Tutorial27App {
    fn default() -> Self {
        Tutorial27App {
            selected: BTreeSet::from([0]),
        }
    }
}

impl App for Tutorial27App {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 27: MultiComboBox", 420, 420).children(|ui| {
            ui.vstack().padding(20.0).spacing(12.0).children(|ui| {
                ui.text("Pick some fruits:");

                // No custom `summary:` — the default labels the cell nicely: one pick shows the
                // name, several show "N of M (Apple, Ban…)" filling the width.
                ui.combo_box_items(&FRUITS, &self.selected)
                    .width(240.0)
                    .action(|s, new_set| {
                        s.selected = new_set;
                    });

                ui.text(format!(
                    "Selected: {}",
                    self.selected
                        .iter()
                        .map(|&i| FRUITS[i as usize])
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .font_scale(-1);
            });
        });
    }
}
