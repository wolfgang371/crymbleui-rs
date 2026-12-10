// Demo for the MultiComboBox (multi-select dropdown via `selected : Set(Int32)`).
// Validates the checkbox gutter (✓/☐), the tristate "(select all)" header (▣ when
// partial), the collapsed summary, and that the checked state survives the rebuild
// triggered when the app updates its reactive `state` on each toggle (the path
// embrace's request_rebuild also exercises).
//
// NB: an open dropdown overlays DOWNWARD, so each live readout is placed ABOVE its
// combo box — otherwise the dropdown hides the very feedback you're checking.
// Ported from crymbleui's `examples/multi_combo_box_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- multi_combo_box_demo

use std::collections::BTreeSet;

use crymbleui::{App, Ui};

const FRUITS: [&str; 6] = ["Apple", "Banana", "Cherry", "Date", "Elderberry", "Fig"];
const VEGGIES: [&str; 5] = ["Carrot", "Pea", "Bean", "Kale", "Leek"];

pub struct MultiComboBoxDemo {
    pub fruits: BTreeSet<i32>,
    pub veggies: BTreeSet<i32>,
}

impl Default for MultiComboBoxDemo {
    fn default() -> Self {
        MultiComboBoxDemo {
            fruits: BTreeSet::new(),
            veggies: BTreeSet::from([1, 3]),
        }
    }
}

impl App for MultiComboBoxDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("MultiComboBox Demo", 640, 600).children(|ui| {
            ui.vstack().spacing(15.0).children(|ui| {
                ui.cpu_monitor();
                ui.text("MultiComboBox (multi-select) Demo").font_scale(5);

                ui.text("What to check:").font_scale(1);
                ui.text("- Open the dropdown: preselected items show ✓, others ☐").font_scale(-2);
                ui.text("- Click a ✓ gutter: that row's check flips, popup STAYS open").font_scale(-2);
                ui.text("- Header '(select all)': ✓ all / ☐ none / ▣ partial (tristate)").font_scale(-2);
                ui.text("- Click a row body: select-only-that and close").font_scale(-2);

                // Readout ABOVE the combo so the open dropdown doesn't hide it.
                // Fruits passes NO `summary:`, so the collapsed cell shows the framework DEFAULT label.
                ui.text("Fruits — DEFAULT label (no `summary:`): 1 pick shows the name,").font_scale(0);
                ui.text("  more show \"N of M (Apple, Ban...)\".  `summary:` is opt-in — see Veggies.")
                    .font_scale(-2);
                ui.text(format!(
                    "  fruits = {:?}",
                    self.fruits.iter().map(|&i| FRUITS[i as usize]).collect::<Vec<_>>()
                ))
                .font_scale(-1);
                ui.combo_box_items(&FRUITS, &self.fruits)
                    .width(280.0)
                    .id("fruits")
                    .action(|s, new_set| {
                        s.fruits = new_set;
                    });

                // Second combo OPTS IN to a custom `summary:` (always "N of M"), overriding the default.
                ui.text("Veggies — OPT-IN custom `summary:` (always \"N of M\"); preselected {Pea, Kale}:")
                    .font_scale(0);
                ui.text(format!(
                    "  veggies = {:?}",
                    self.veggies.iter().map(|&i| VEGGIES[i as usize]).collect::<Vec<_>>()
                ))
                .font_scale(-1);
                ui.combo_box_items(&VEGGIES, &self.veggies)
                    .width(280.0)
                    .id("veggies")
                    .summary(|s| if s.is_empty() { "(none)".into() } else { format!("{} of {}", s.len(), VEGGIES.len()) })
                    .action(|s, new_set| {
                        s.veggies = new_set;
                    });
            });
        });
    }
}
