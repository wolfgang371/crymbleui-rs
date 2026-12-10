// ports/src/handles.rs: handles, against the Crystal twin host/spec/twins/handles.cr - a handle kept from a builder
// and written right after it (`b.enabled = false`), one written after the element below it, and `find` naming the live
// tree's widget in an action, written without a rebuild (the next rebuild writes the build's own text again).
use crymbleui::widget::{Button, Text};
use crymbleui::{App, Color, Commands, Ui};

#[derive(Default)]
pub struct Handles {
    pub clicks: i32,
}

pub mod ids {
    pub const COUNT: &str = "count";
    pub const COUNT_BUTTON: &str = "count_button";
    pub const PAINT: &str = "paint";
}

impl App for Handles {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Handles", 320, 220).children(|ui| {
            ui.vstack().id("main").spacing(6).padding(8.0).children(|ui| {
                let off = ui.button("Disabled").id("off").action(|_| {}).handle();
                off.set_enabled(false);
                let tinted = ui.button("Tinted").id("tinted").action(|_| {}).handle();
                ui.text(format!("Clicks: {}", self.clicks)).id(ids::COUNT);
                tinted.set_background_color(Some(Color::new(255, 165, 0)));
                ui.button("Count").id(ids::COUNT_BUTTON).action(|s| s.clicks += 1);
                ui.button("Paint").id(ids::PAINT).action(|s| {
                    if let Some(t) = s.find::<Text>(ids::COUNT) {
                        t.set_text("painted, no rebuild");
                    }
                    if let Some(b) = s.find::<Button>("off") {
                        b.set_text("found");
                    }
                });
            });
        });
    }
}
