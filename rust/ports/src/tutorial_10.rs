// Tutorial 10: ScrollView
// ========================
// Scrollable containers for large content.
// Ported from crymbleui's `tutorials/tutorial-10.cr`.
//
// Key concepts:
// - `ui.scroll_view().direction(..).children(|ui| ..)` for scrollable area
// - Directions: Vertical (default), Horizontal, Both
// - Mouse wheel scrolls, scrollbar is draggable
// - Content can be larger than viewport
//
// Run with: cargo run -p ports --bin port -- tutorial_10

use crymbleui::{App, ScrollDirection, Ui};

#[derive(Default)]
pub struct ScrollViewDemo;

impl App for ScrollViewDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("ScrollView Demo", 400, 300).children(|ui| {
            ui.vstack().spacing(10.0).padding(10.0).children(|ui| {
                ui.text("Scroll down to see more items:");

                ui.expanded().children(|ui| {
                    ui.scroll_view().direction(ScrollDirection::Vertical).children(|ui| {
                        ui.vstack().spacing(5.0).children(|ui| {
                            for i in 0..30 {
                                ui.button(format!("Item {}", i + 1))
                                    .action(move |_| println!("Clicked item {}", i + 1));
                            }
                        });
                    });
                });
            });
        });
    }
}
