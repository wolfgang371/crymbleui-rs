// Sticky write: input cells whose write-back is a STATE WRITE. The Rust side of the Crystal twin `Twins::EditWrite`
// (host/spec/twins/matrix.cr), whose adapter's write-back calls `request_rebuild`, as a `state` setter does.
//
// THIS PINS A CRYMBLEUI BEHAVIOUR, IT IS NOT AN EXAMPLE TO COPY: a write-back that rebuilds loses the edit in progress
// on both sides - the rebuild makes every cell again, the one being typed into too, so each key restarts the edit
// ("Zed" typed stores "Z", then "e", then "d"). It is a crymbleui finding (the editing cell is not carried across a
// rebuild); a cell edit belongs in the grid with interior mutability, as the sticky port keeps it.

use crymbleui::{App, Grid, TextInputMode, Ui};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Sheet {
    pub edits: BTreeMap<(usize, usize), String>,
}

impl Grid<EditWrite> for Sheet {
    fn row_count(&self) -> usize {
        20
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<EditWrite>) {
        let v = self.edits.get(&(row, col)).cloned().unwrap_or_else(|| format!("({row},{col})"));
        ui.text_input().value(v).mode(TextInputMode::QuickEntry).action(move |s, v| {
            s.sheet.edits.insert((row, col), v);
        });
    }
}

#[derive(Default)]
pub struct EditWrite {
    pub sheet: Sheet,
}

impl App for EditWrite {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("W", 720, 440).children(|ui| {
            ui.vstack().children(|ui| {
                let e: Vec<String> = self.sheet.edits.iter().map(|((r, c), v)| format!("{r},{c}={v}")).collect();
                ui.text(format!("edits: {}", e.join(" "))).id("edits");
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.sheet).id("m");
                });
            });
        });
    }
}
