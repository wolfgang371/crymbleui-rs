// Stress Panel Demo: the SAME 400-button grid in two panels — floored (never clips) vs ScrollView.
//
// The "flashing selected cell" is a LOCALIZED reactive update, the way every flash in crymbleui works
// (text_input cursor, focus highlight, …): one App-owned clock toggles a `@blink_on` phase and re-colours
// ONLY the selected cell(s) via find(id) + the reactive colour setter — a single-widget re-render, NOT an
// app `state` change. A `state`-driven blink would `app.rebuild` every 400ms, and a rebuild blanket-repaints
// all 800 cells (app.cr:372) → ~70% CPU and an unresponsive window. Buttons carry stable ids ("gf::r,c" /
// "gs::r,c") so the clock can reach the current instance after any rebuild; build() derives each cell's
// initial colour from the same (selected, blink_on), so a click-rebuild shows the right colour with no flicker.
// Ported from crymbleui's `examples/stress_panel_demo.cr`.
//
// Left out: the `puts` lines before `CrymbleUI.run` (the original's `main`; the goldens do not hold them).
//
// Run with: cargo run -p ports --bin port -- stress_panel_demo

use crymbleui::widget::Button;
use crymbleui::{App, Color, Commands, ScrollDirection, State, Timer, Ui};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::time::Duration;

const ROWS: i32 = 20;
const COLS: i32 = 20;
const TOTAL_BUTTONS: i32 = ROWS * COLS;

const ORANGE: Color = Color { r: 255, g: 165, b: 0, a: 255 };
const ORANGE_BORDER: Color = Color { r: 255, g: 140, b: 0, a: 255 };
const BASE: Color = Color { r: 0, g: 120, b: 215, a: 255 };
const BASE_BORDER: Color = Color { r: 0, g: 100, b: 180, a: 255 };

pub struct StressPanelDemo {
    pub click_count: i32,
    pub last_clicked: String,

    // Plain ivars — the flash must NOT go through app `state` (that rebuilds). @selected keys by grid prefix.
    // "gf" | "gs" => selected label
    pub selected: BTreeMap<String, String>,
    pub blink_on: Cell<bool>,
    pub clock: Option<Timer>,
}

impl Default for StressPanelDemo {
    fn default() -> Self {
        StressPanelDemo {
            click_count: 0,
            last_clicked: "none".to_string(),
            selected: BTreeMap::new(),
            blink_on: Cell::new(false),
            clock: None,
        }
    }
}

impl App for StressPanelDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("CrymbleUI - Floor vs Scroll", 1400, 950).children(|ui| {
            // Instructions
            ui.vstack().spacing(5.0).children(|ui| {
                ui.cpu_monitor();
                ui.text(format!(
                    "The SAME {}-button grid in two panels — drag each panel's right edge inward:",
                    TOTAL_BUTTONS
                ))
                .font_scale(2)
                .color(Color { r: 0, g: 100, b: 180, a: 255 });
                ui.text("• LEFT (floored, no ScrollView): the panel FLOORS at the grid's width — it won't shrink past the content, so nothing clips.")
                    .font_scale(-1);
                ui.text("• RIGHT (ScrollView, opt-in): the panel shrinks freely and the ScrollView scrolls the grid.")
                    .font_scale(-1);
                ui.text(format!("Clicks: {} | Last: {}", self.click_count, self.last_clicked))
                    .font_scale(-1)
                    .color(Color { r: 180, g: 0, b: 0, a: 255 });
            });

            // LEFT — grid directly: floors at the grid's content size, never clips.
            ui.window_panel("Floored — never clips", 20.0, 170.0, 700.0, 620.0).children(|ui| {
                self.grid(ui, "gf");
            });

            // RIGHT — grid in a ScrollView(Both): opt-in shrink + scroll.
            ui.window_panel("ScrollView(Both) — shrinks + scrolls", 750.0, 170.0, 420.0, 620.0).children(|ui| {
                ui.scroll_view().direction(ScrollDirection::Both).id("scroll").children(|ui| {
                    self.grid(ui, "gs");
                });
            });
        });
    }
}

// The original's private defs: the clock, the lit test, the repaint, the click, the grid
impl StressPanelDemo {
    // One repeating clock (started on the first click). Each tick flips the phase and re-colours ONLY the
    // selected cell(s) in place — find(id) + colour setter marks that one widget for re-render, no rebuild.
    fn ensure_clock(s: &mut State<'_, Self>) {
        if s.clock.is_some() {
            return;
        }
        s.clock = Some(s.every(Duration::from_millis(400), |s| {
            s.blink_on.set(!s.blink_on.get());
            s.repaint_selected();
        }));
    }

    fn lit(&self, prefix: &str, label: &str) -> bool {
        self.blink_on.get() && self.selected.get(prefix).is_some_and(|selected| selected == label)
    }

    fn repaint_selected(&self) {
        for (prefix, label) in &self.selected {
            if let Some(btn) = self.find::<Button>(&format!("{prefix}::{label}")) {
                btn.set_background_color(Some(if self.lit(prefix, label) { ORANGE } else { BASE }));
                btn.set_border_color(Some(if self.lit(prefix, label) { ORANGE_BORDER } else { BASE_BORDER }));
            }
        }
    }

    fn click(s: &mut State<'_, Self>, prefix: &str, label: &str) {
        Self::ensure_clock(s);
        s.selected.insert(prefix.to_string(), label.to_string());
        s.blink_on.set(true);
        // click_count/last_clicked are state → one rebuild (rare) updates the counter text; build() re-derives
        // every cell's colour, so the newly-selected cell is orange immediately.
        s.click_count += 1;
        s.last_clicked = label.to_string();
    }

    fn grid(&self, ui: &mut Ui<Self>, prefix: &'static str) {
        ui.vstack().id(prefix).spacing(2.0).children(|ui| {
            for row in 0..ROWS {
                ui.hstack().spacing(2.0).children(|ui| {
                    for col in 0..COLS {
                        let label = format!("{row},{col}");
                        ui.button(&label)
                            .id(format!("{prefix}::{label}"))
                            .font_scale(-5)
                            .padding(3.0)
                            .background_color(if self.lit(prefix, &label) { ORANGE } else { BASE })
                            .border_color(if self.lit(prefix, &label) { ORANGE_BORDER } else { BASE_BORDER })
                            .action(move |s| Self::click(s, prefix, &label));
                    }
                });
            }
        });
    }
}
