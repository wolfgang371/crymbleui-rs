// Tutorial 30: Fitted - a clock that follows the window
// ====================================================
// A clock whose digits grow and shrink with the window: `fitted { }` shows its one child scaled to
// the space it is given, and no widget inside knows about it. The text is rasterised at its final
// size (crisp at any size), and a click lands where it is drawn.
// Ported from crymbleui's `tutorials/tutorial-30.cr`.
//
// Key concepts:
// - `fitted { text(now) }` - no font_scale: the box decides the size. The child is laid out at its
//   natural size and drawn scaled by the largest factor that fits, keeping its proportions; what
//   is left over (above and below a wide clock) shows what lies behind.
// - In a vstack or hstack, `expanded(fill_area: true) { fitted { } }` gives it all the remaining
//   space AND centres it there. A plain `expanded` fills only the stack's own axis: the fitted
//   then takes just the width its image needs, at the start of the row.
// - Keep the text's length constant (`%H:%M:%S`): a string that changes width changes the factor,
//   and the image would wobble every tick.
// - Nothing that owns a layer may be inside a fitted (scroll_view, window_panel, layer /
//   aligned_layer, popup): it raises, naming the widget and what to do. Dropdowns opened from
//   inside open at their natural size.
//
// Run with: cargo run -p ports --bin port -- tutorial_30

use crymbleui::{App, Commands, State, Ui};
use std::time::Duration;

// Where the time comes from: crymbleui's clock (`local_time`), which a headless test moves itself. The original
// reads it when the app is made (`@now = tick` in `initialize`); a port reads it in its start, the first place a
// query answers, so `now` starts empty and the start sets it before the first frame.
#[derive(Default)]
pub struct ClockApp {
    pub now: String,
}

impl App for ClockApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 30: Fitted", 360, 160).children(|ui| {
            ui.vstack().spacing(4.0).children(|ui| {
                ui.text("Resize the window - the clock follows it").id("hint");
                ui.expanded().fill_area(true).children(|ui| {
                    ui.fitted().id("clock_box").children(|ui| {
                        ui.text(&self.now).id("clock");
                    });
                });
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        s.now = tick();
        s.every(Duration::from_secs(1), |s| s.now = tick());
    }
}

fn tick() -> String {
    crymbleui::local_time("%H:%M:%S")
}
