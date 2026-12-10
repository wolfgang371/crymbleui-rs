// Tutorial 07: TextInput
// ========================
// Single-line text entry fields.
// Ported from crymbleui's `tutorials/tutorial-07.cr`.
//
// Key concepts:
// - `ui.text_input().value(..).placeholder(..).action(|s, value| ..)` for simple change tracking
// - `ui.text_input().on_event(|s, value, event| ..)` for full event handling (Submit, Cancel, etc.)
// - Enter key fires Submit event
// - Supports selection, clipboard (Ctrl+C/X/V), Home/End
//
// Run with: cargo run -p ports --bin port -- tutorial_07

use crymbleui::{App, TextInputEvent, Ui};

#[derive(Default)]
pub struct TextInputDemo {
    pub name: String,
    pub submitted: String,
}

impl App for TextInputDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("TextInput Demo", 450, 250).children(|ui| {
            ui.vstack().spacing(12.0).padding(20.0).children(|ui| {
                ui.text("Simple mode (block receives value on each change):");
                ui.text_input()
                    .value(&self.name)
                    .placeholder("Type here...")
                    .action(|s, value| {
                        s.name = value;
                    });
                ui.text(format!("Value: {}", self.name)).font_scale(-1);

                ui.spacer();

                ui.text("Event mode (press Enter to submit):");
                ui.text_input()
                    .value(&self.submitted)
                    .placeholder("Type and press Enter...")
                    .on_event(|s, value, event| {
                        if event == TextInputEvent::Submit {
                            s.submitted = value;
                        }
                    });
                ui.text(format!("Submitted: {}", self.submitted)).font_scale(-1);
            });
        });
    }
}
