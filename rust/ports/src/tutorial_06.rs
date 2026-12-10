// Tutorial 06: Checkbox
// ======================
// Boolean toggles and tristate checkboxes.
// Ported from crymbleui's `tutorials/tutorial-06.cr`.
//
// Key concepts:
// - `ui.checkbox(label, self.state_var).action(|s| s.state_var = !s.state_var)` for auto-toggle over a plain state Bool (recommended)
// - `ui.checkbox(label, bool).action(|s| manual_toggle)` for manual control
// - `ui.checkbox(label, CheckState).action(|s| ..)` for tristate
// - Responds to click and keyboard (Space/Enter)
//
// Run with: cargo run -p ports --bin port -- tutorial_06

use crymbleui::{App, CheckState, Ui};

pub struct CheckboxDemo {
    pub option1: bool,
    pub option2: bool,
    pub tristate: CheckState,
}

impl Default for CheckboxDemo {
    fn default() -> Self {
        CheckboxDemo {
            option1: false,
            option2: true,
            tristate: CheckState::Indeterminate,
        }
    }
}

impl App for CheckboxDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Checkbox Demo", 400, 250).children(|ui| {
            ui.vstack().spacing(15.0).padding(20.0).children(|ui| {
                ui.text("Auto-toggle with toggle:");
                ui.checkbox(format!("Option 1 ({})", self.option1), self.option1)
                    .action(|s| s.option1 = !s.option1);

                ui.text("Manual toggle:");
                ui.checkbox(format!("Option 2 ({})", self.option2), self.option2)
                    .action(|s| {
                        s.option2 = !s.option2;
                    });

                ui.text("Tristate (cycles through states):");
                ui.checkbox(format!("Tristate ({:?})", self.tristate), self.tristate)
                    .action(|s| {
                        s.tristate = match s.tristate {
                            CheckState::Unchecked => CheckState::Checked,
                            CheckState::Checked => CheckState::Indeterminate,
                            CheckState::Indeterminate => CheckState::Unchecked,
                            _ => CheckState::Unchecked,
                        };
                    });
            });
        });
    }
}
