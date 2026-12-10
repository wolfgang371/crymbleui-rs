// ports/src/badge.rs: a badge - a label in a rounded box sized to its text - a custom widget that MEASURES TEXT: its
// measure and its paint ask crymbleui for the label's size (`measure_text`) and constrain it (`constrain`). Written
// without the `data!` macro: its `Wire` and `Default` by hand, the fields in order.
use crymbleui::{BoxConstraints, Color, CustomWidget, Painter, Reader, Rect, Size, Vec2, Wire, measure_text};

#[derive(Clone, Debug, PartialEq)]
pub struct Badge {
    pub label: String,
    pub font_scale: i32,
    pub color: Color,
    pub text_color: Color,
}

impl Default for Badge {
    fn default() -> Self {
        Badge {
            label: String::new(),
            font_scale: 0,
            color: Color::new(0x30, 0x80, 0xff),
            text_color: Color::WHITE,
        }
    }
}

impl Wire for Badge {
    fn put(&self, o: &mut Vec<u8>) {
        self.label.put(o);
        self.font_scale.put(o);
        self.color.put(o);
        self.text_color.put(o);
    }
    fn get(r: &mut Reader<'_>) -> Self {
        Badge {
            label: Wire::get(r),
            font_scale: Wire::get(r),
            color: Wire::get(r),
            text_color: Wire::get(r),
        }
    }
}

// the space around the label
const PAD_X: f64 = 8.0;
const PAD_Y: f64 = 3.0;

impl CustomWidget for Badge {
    fn measure(&self, c: BoxConstraints) -> Size {
        let t = measure_text(&self.label, self.font_scale);
        c.constrain(Size::new(t.width + 2.0 * PAD_X, t.height + 2.0 * PAD_Y))
    }
    fn paint(&self, b: Rect, p: &mut Painter) {
        let (w, h) = (b.width, b.height);
        // the rounded box: a cross of two rectangles, a circle in each corner
        let r = (h / 2.0).min(6.0);
        p.fill_rect(Rect::new(r, 0, w - 2.0 * r, h), self.color);
        p.fill_rect(Rect::new(0, r, w, h - 2.0 * r), self.color);
        for (x, y) in [(r, r), (w - r, r), (r, h - r), (w - r, h - r)] {
            p.draw_circle(Vec2::new(x, y), r, self.color);
        }
        // the label, centred (the box may be wider than the text when constrained)
        let t = measure_text(&self.label, self.font_scale);
        let at = Vec2::new((w - t.width) / 2.0, (h - t.height) / 2.0);
        p.draw_text(&self.label, at, self.text_color)
            .font_scale(self.font_scale);
    }
    // its label names it in the tree, as its Crystal twin's `label` property does
    fn label(&self) -> Option<&str> {
        Some(&self.label)
    }
}
