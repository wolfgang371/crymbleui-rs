// Hello World Counter Application
// Ported from crymbleui's `examples/hello_world.cr`.
//
// Demonstrates:
// - Declarative UI with `build`
// - Button actions (automatic rebuild on state change)
// - VStack layout
// - Text widgets
//
// Run with: cargo run -p ports --bin port -- hello_world

use crymbleui::{App, Color, Ui};

#[derive(Default)]
pub struct HelloWorld {
    // State macro automatically triggers rebuild when count changes
    pub count: i32,
}

impl App for HelloWorld {
    fn build(&self, ui: &mut Ui<Self>) {
        // Declarative UI with DSL - much cleaner than manual widget creation!
        ui.window("Hello World - CrymbleUI", 400, 300).children(|ui| {
            ui.vstack().id("container").spacing(10.0).children(|ui| {
                ui.cpu_monitor().font_scale(3);

                // Title text
                ui.text("Hello, CrymbleUI!").id("title").font_scale(5).color(Color { r: 0, g: 100, b: 180, a: 255 });

                // Counter display
                ui.text(format!("Count: {}", self.count)).id("counter_text").font_scale(3);

                // Increment button - no manual rebuild needed!
                ui.button("Increment").action(|s| {
                    // Must use `s.count` to trigger setter
                    s.count += 1;
                });

                // Decrement button
                ui.button("Decrement").action(|s| {
                    // Must use `s.count` to trigger setter
                    s.count -= 1;
                });

                // Reset button with custom colors
                ui.button("Reset")
                    .id("reset_btn")
                    .background_color(Color { r: 180, g: 0, b: 0, a: 255 })
                    .border_color(Color { r: 140, g: 0, b: 0, a: 255 })
                    .action(|s| {
                        // Must use `s.count` to trigger setter
                        s.count = 0;
                    });
            });
        });
    }
}
