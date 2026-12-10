// Tutorial 28: Tabs
// =================
// Putting several pages in one panel, with a tab strip on top.
// Ported from crymbleui's `tutorials/tutorial-28.cr`.
//
// Key concepts:
// - `ui.tabs().id(..).active(..)` wraps `ui.tab("Label").children(|ui| ..)` pages; the strip is drawn on top and the
//   active page fills the rest of the box.
// - Every page is BUILT, not just the visible one. The hidden pages keep their widgets in the
//   tree, so ids stay findable — and the keyboard shortcuts they declare stay registered and
//   keep firing. Press Ctrl+2 below while the first tab is forward: the counter on the second
//   page still changes, because shortcuts belong to the panel, not to whichever page happens
//   to be showing.
// - `.active(..)` survives a rebuild, so the tab the user picked is not reset by unrelated state
//   changes.
//
// Run with: cargo run -p ports --bin port -- tutorial_28

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct Tutorial28App {
    pub ones: i32,
    pub twos: i32,
}

impl App for Tutorial28App {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 28: Tabs", 620, 420).children(|ui| {
            ui.window_panel("Report", 20.0, 20.0, 560.0, 340.0).id("report").children(|ui| {
                // Kept OUTSIDE the tabs on purpose: a strip of context that should stay readable
                // whichever page is forward.
                ui.text("Both pages are live. Ctrl+1 and Ctrl+2 work from either one.");

                ui.tabs().id("views").active(0).children(|ui| {
                    ui.tab("Summary").children(|ui| {
                        ui.text("Summary page");
                        ui.text(format!("counted on this page: {}", self.ones));
                        ui.button("Count here").shortcut("^1").id("count_one").action(|s| s.ones += 1);
                    });

                    ui.tab("Details").children(|ui| {
                        ui.text("Details page");
                        ui.text(format!("counted on this page: {}", self.twos));
                        ui.button("Count there").shortcut("^2").id("count_two").action(|s| s.twos += 1);
                    });
                });
            });
        });
    }
}
