// CheckboxDemo
// Ported from crymbleui's `examples/checkbox_demo.cr`.
//
// Run with: cargo run -p ports --bin port -- checkbox_demo

use crymbleui::{App, CheckState, Ui};
use std::cell::Cell;

// Demo application showcasing checkbox features, including a tristate "Select all"
// that is a REAL union of the two boolean checkboxes above it.
pub struct CheckboxDemo {
    // Boolean checkboxes — the "items" the Select-all unions over.
    pub auto_toggle: bool,
    pub accept_terms: bool,

    // Counter to show rebuild behavior
    // (a `Cell`: `build` counts itself up without writing the state, so the count causes no rebuild, as the
    // original's `@rebuild_count += 1` calls no setter)
    pub rebuild_count: Cell<i32>,
}

impl Default for CheckboxDemo {
    fn default() -> Self {
        CheckboxDemo { auto_toggle: false, accept_terms: true, rebuild_count: Cell::new(0) }
    }
}

impl CheckboxDemo {
    // Tristate union of the two checkboxes above:
    //   none checked → Unchecked, all checked → Checked, some checked → Indeterminate.
    fn items_state(&self) -> CheckState {
        match [self.auto_toggle, self.accept_terms].iter().filter(|&&b| b).count() {
            0 => CheckState::Unchecked,
            2 => CheckState::Checked,
            _ => CheckState::Indeterminate,
        }
    }
}

impl App for CheckboxDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        // Increment rebuild count to show rebuilds working
        self.rebuild_count.set(self.rebuild_count.get() + 1);

        ui.window("Checkbox Demo", 600, 600).children(|ui| {
            ui.vstack().spacing(20.0).children(|ui| {
                ui.cpu_monitor();
                ui.text("Checkbox Widget Demo").font_scale(5);
                ui.text(format!("Rebuild count: {}", self.rebuild_count.get())).font_scale(0);

                // Section: Auto-toggle over a plain state Bool (`ui.checkbox(..).action(|s| ..)`)
                ui.text("Boolean Checkbox (Auto-toggle with toggle:):").font_scale(2);
                ui.checkbox("Enable auto-toggle feature", self.auto_toggle).action(|s| s.auto_toggle = !s.auto_toggle);

                // Section: Boolean Checkbox with Manual Control
                ui.text("Boolean Checkbox (Manual Control):").font_scale(2);
                ui.checkbox("Accept terms and conditions", self.accept_terms).action(|s| {
                    s.accept_terms = !s.accept_terms;
                });

                // Section: Tristate "Select all" — a REAL union of the two boxes above.
                // It reflects their combined state, and on click sets BOTH
                // (toggle-all: clear if all are set, otherwise set all).
                ui.text("Tristate \"Select all\" (union of the two above):").font_scale(2);
                ui.checkbox("Select all items", self.items_state()).action(|s| {
                    let target = s.items_state() != CheckState::Checked;
                    s.auto_toggle = target;
                    s.accept_terms = target;
                });

                // Section: Current State Display
                ui.text("Current State:").font_scale(2);
                ui.text(format!("Auto-toggle: {}", self.auto_toggle)).font_scale(0);
                ui.text(format!("Accept terms: {}", self.accept_terms)).font_scale(0);
                ui.text(format!("Select all (union): {:?}", self.items_state())).font_scale(0);

                // Reset button
                ui.button("Reset All").action(|s| {
                    s.auto_toggle = false;
                    s.accept_terms = false;
                });
            });
        });
    }
}
