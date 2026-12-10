// FlashingButton - Button that flashes when selected
// Demonstrates scheduler-based animations
//
// Stress Test: 400 buttons (20x20 grid)
// Demonstrates scheduler-based animations with low CPU usage
// Ported from crymbleui's `examples/stress_test.cr`.
//
// A Rust app cannot subclass `Button`: `FlashingButton`'s two methods become two functions over a handle
// (`start_flashing`, `flash`), `@flash_on` lives in the timer's closure, and its constructor's defaults are written
// where the button is made. `stop_flashing` is never called by the original and is left out. The `puts` lines before
// `CrymbleUI.run` (the original's `main`) are left out as well.
//
// Run with: cargo run -p ports --bin port -- stress_test

use crymbleui::widget::Button;
use crymbleui::{App, Color, Commands, Handle, Timer, Ui};
use std::cell::Cell;
use std::time::Duration;

const ROWS: i32 = 20;
const COLS: i32 = 20;
const TOTAL_BUTTONS: i32 = ROWS * COLS;

const ORANGE: Color = Color { r: 255, g: 165, b: 0, a: 255 };
const ORANGE_BORDER: Color = Color { r: 255, g: 140, b: 0, a: 255 };
const BASE: Color = Color { r: 0, g: 120, b: 215, a: 255 };
const BASE_BORDER: Color = Color { r: 0, g: 100, b: 180, a: 255 };

pub struct StressTest {
    pub click_count: i32,
    pub last_clicked: String,

    // Persist flashing state across rebuilds (state changes trigger rebuilds)
    pub selected_button_id: Option<String>,
    pub active_timer_id: Cell<Option<Timer>>,
}

impl Default for StressTest {
    fn default() -> Self {
        StressTest {
            click_count: 0,
            last_clicked: "none".to_string(),
            selected_button_id: None,
            active_timer_id: Cell::new(None),
        }
    }
}

impl App for StressTest {
    fn build(&self, ui: &mut Ui<Self>) {
        // start_time = Time.instant  # Uncomment to measure build time
        ui.window(format!("CrymbleUI Stress Test - {} Buttons", TOTAL_BUTTONS), 1000, 800).children(|ui| {
            ui.vstack().spacing(5.0).children(|ui| {
                ui.cpu_monitor();
                ui.text(format!("Stress Test: {} Buttons", TOTAL_BUTTONS)).font_scale(3).color(Color { r: 0, g: 100, b: 180, a: 255 });

                ui.text(format!("Clicks: {} | Last: {}", self.click_count, self.last_clicked)).font_scale(0);

                // Create 20x20 grid of buttons
                for row in 0..ROWS {
                    ui.hstack().spacing(5.0).children(|ui| {
                        for col in 0..COLS {
                            let button_label = format!("{row},{col}");
                            let button_id = format!("btn_{row}_{col}");

                            let id = button_id.clone();
                            let btn = ui
                                .button(&button_label)
                                .font_scale(-3)
                                .padding(5.0)
                                .text_color(Color::WHITE)
                                .background_color(BASE)
                                .border_color(BASE_BORDER)
                                .action(move |s| {
                                    // Cancel old timer BEFORE state change to prevent delay
                                    if let Some(t) = s.active_timer_id.take() {
                                        t.cancel();
                                    }

                                    s.selected_button_id = Some(id.clone());

                                    s.click_count += 1;
                                    s.last_clicked = button_label.clone();
                                })
                                .handle();

                            // Restore flashing after rebuild: cancel old timer, start new one
                            // (Each rebuild creates new widget tree, so must restart animation)
                            if self.selected_button_id.as_deref() == Some(button_id.as_str()) {
                                if let Some(t) = self.active_timer_id.take() {
                                    t.cancel();
                                }
                                self.active_timer_id.set(Some(self.start_flashing(btn)));
                            }
                        }
                    });
                }
            });
        });
    }
}

// FlashingButton's methods: start the flashing animation and answer its timer, update the colours by the flash state
impl StressTest {
    fn start_flashing(&self, btn: Handle<Button>) -> Timer {
        let mut flash_on = true;
        update_colors(btn, flash_on);

        // Toggle every 400ms
        self.every(Duration::from_millis(400), move |_| {
            flash_on = !flash_on;
            update_colors(btn, flash_on);
        })
    }
}

fn update_colors(btn: Handle<Button>, flash_on: bool) {
    if flash_on {
        // Highlight - bright orange
        btn.set_background_color(Some(ORANGE));
        btn.set_border_color(Some(ORANGE_BORDER));
    } else {
        // Base colors
        btn.set_background_color(Some(BASE));
        btn.set_border_color(Some(BASE_BORDER));
    }
}
