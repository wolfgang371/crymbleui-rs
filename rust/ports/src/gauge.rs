// ports/src/gauge.rs: the todo app's gauge, a custom widget written in Rust. Its fields are its data (`data!` writes
// their `Wire` and, from the defaults, `Default`); its measure asks crymbleui's `BoxConstraints#constrain`, its paint
// is crymbleui's PrimitiveBuilder emitters.
use crymbleui::{BoxConstraints, Color, CustomWidget, Painter, Rect, Size, Vec2};
crymbleui::data! {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Gauge { pub value: f64 = 0.0, pub color: Color = Color::new(0x30, 0x80, 0xff), pub size: f64 = 1.0 }
}
impl CustomWidget for Gauge {
    fn measure(&self, c: BoxConstraints) -> Size {
        c.constrain(Size::new(100.0 * self.size, 16.0 * self.size))
    }
    fn paint(&self, b: Rect, p: &mut Painter) {
        let (w, h) = (b.width, b.height);
        p.fill_rect(Rect::new(0, 0, w, h), Color::new(0x20, 0x20, 0x20));
        p.fill_rect(Rect::new(2, 2, (w - 4.0) * self.value, h - 4.0), self.color);
        p.draw_text(
            format!("{}%", (self.value * 100.0).round() as i32),
            Vec2::new(4, 2),
            Color::WHITE,
        )
        .font_scale(-1);
    }
}
