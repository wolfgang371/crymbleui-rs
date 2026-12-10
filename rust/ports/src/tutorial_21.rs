// Tutorial 21: Custom Widgets
// ============================
// Creating custom widget classes using DSL composition.
// Ported from crymbleui's `tutorials/tutorial-21.cr`.
//
// Key concepts:
// - Extend a container (`at.vstack()`, `at.hstack()`) and override `build` to use DSL
// - DSL methods (`ui.text(..)`, `ui.button(..)`, etc.) work inside custom widget's `build`
// - For custom drawing, create a leaf widget with `paint`
// - For BOTH DSL + custom drawing, use `at.decorated(..)` with `background`/`foreground`
// - Use `ui.compose(..)` and `ui.custom(..)` in the app to add custom widgets
//
// Run with: cargo run -p ports --bin port -- tutorial_21

use crymbleui::{
    App, BoxConstraints, Color, Composite, CustomWidget, Decoration, Painter, Placed, Rect, Size, Slot, Ui, Vec2,
};

// =============================================================================
// PATTERN 1: DSL-based custom widget (simple containers)
// =============================================================================
// Extend a container and use DSL in `build` to compose children.
// This is the main pattern for creating reusable UI components.

crymbleui::data! {
    pub struct InfoCard { pub title: String = String::new(), pub description: String = String::new() }
}

impl Composite for InfoCard {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack()
            .spacing(5.0)
            .padding(10.0)
            .background_color(Color { r: 60, g: 60, b: 80, a: 255 })
            .children(|ui| {
                ui.text(&self.title).font_scale(1).color(Color { r: 255, g: 220, b: 100, a: 255 });
                ui.text(&self.description).font_scale(-1).color(Color { r: 180, g: 180, b: 180, a: 255 });
            })
    }
}

// =============================================================================
// PATTERN 2: Primitive-based custom widget (pure custom drawing)
// =============================================================================
// For widgets that need custom rendering (shapes, charts, etc.)

crymbleui::data! {
    pub struct ColoredCircle {
        pub radius: f64 = 20.0,
        pub color: Color = Color { r: 100, g: 150, b: 255, a: 255 },
    }
}

impl CustomWidget for ColoredCircle {
    fn measure(&self, _constraints: BoxConstraints) -> Size {
        Size::new(self.radius * 2.0, self.radius * 2.0)
    }

    fn paint(&self, bounds: Rect, p: &mut Painter) {
        p.draw_circle(Vec2::new(bounds.width / 2.0, bounds.height / 2.0), self.radius, self.color).fill(true);
    }
}

// =============================================================================
// PATTERN 3: `at.decorated(..)` (DSL + custom drawing combined!)
// =============================================================================
// Use `at.decorated(..)` to have BOTH:
// - DSL children via `build`
// - Custom primitives via `background` and `foreground`
//
// Rendering order:
// 1. `background` renders UNDER children
// 2. Children render on top
// 3. `foreground` renders OVER everything

crymbleui::data! {
    pub struct FancyCard { pub title: String = String::new() }
}

impl Decoration for FancyCard {
    // Custom background: gradient-like effect with two colors
    fn background(&self, bounds: Rect, p: &mut Painter) {
        // Top half: lighter
        p.fill_rect(
            Rect::new(0, 0, bounds.width, bounds.height / 2.0),
            Color { r: 80, g: 80, b: 120, a: 255 },
        );
        // Bottom half: darker
        p.fill_rect(
            Rect::new(0.0, bounds.height / 2.0, bounds.width, bounds.height / 2.0),
            Color { r: 50, g: 50, b: 90, a: 255 },
        );
    }

    // Custom foreground: gold border on top of everything
    fn foreground(&self, bounds: Rect, p: &mut Painter) {
        p.draw_rect(bounds, Color { r: 255, g: 200, b: 100, a: 255 }).width(2.0);
    }
}

impl Composite for FancyCard {
    // DSL children: text widgets positioned normally
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.decorated(&self).padding(15.0).spacing(8.0).children(|ui| {
            ui.text(&self.title).font_scale(1).color(Color { r: 255, g: 255, b: 255, a: 255 });
            ui.text("Custom background + foreground!")
                .font_scale(-1)
                .color(Color { r: 180, g: 180, b: 180, a: 255 });
        })
    }
}

// =============================================================================
// App using all three custom widget patterns
// =============================================================================

#[derive(Default)]
pub struct CustomWidgetDemo;

impl App for CustomWidgetDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Custom Widget Demo", 550, 450).children(|ui| {
            ui.vstack().spacing(20.0).padding(20.0).children(|ui| {
                ui.text("Pattern 1: DSL-based (extends VStack):");
                ui.hstack().spacing(15.0).children(|ui| {
                    ui.compose(InfoCard { title: "Feature A".into(), description: "Uses DSL internally".into() });
                    ui.compose(InfoCard { title: "Feature B".into(), description: "Extends VStack".into() });
                });

                ui.text("Pattern 2: Primitive-based (custom drawing):");
                ui.hstack().spacing(10.0).children(|ui| {
                    ui.custom(ColoredCircle { radius: 15.0, color: Color { r: 255, g: 100, b: 100, a: 255 } });
                    ui.custom(ColoredCircle { radius: 20.0, color: Color { r: 100, g: 255, b: 100, a: 255 } });
                    ui.custom(ColoredCircle { radius: 25.0, color: Color { r: 100, g: 100, b: 255, a: 255 } });
                });

                ui.text("Pattern 3: DecoratedContainer (DSL + custom drawing!):");
                ui.hstack().spacing(15.0).children(|ui| {
                    ui.compose(FancyCard { title: "Fancy Card A".into() });
                    ui.compose(FancyCard { title: "Fancy Card B".into() });
                });
            });
        });
    }
}
