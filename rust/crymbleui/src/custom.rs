//! Custom widgets: a widget written in Rust is an ordinary crymbleui leaf, one widget class on the crymbleui side
//! whatever the Rust type. Its fields are its data: `ui.custom(w)` writes them into the build (by their [`Wire`]),
//! crymbleui keeps them as the widget's one reactive property, and asks Rust for its size and its paint list whenever
//! crymbleui's own rule says so - a changed value re-asks the measure and repaints, lays out again only when the size
//! changed; an equal value costs nothing. Rust answers from a fresh copy of the type, read from the data: a custom
//! widget holds no state of its own between those calls.
//!
//! Each Rust type is a KIND, registered on the GUI thread the first time a build places it: the kind number crosses
//! with the data, and the measure and paint callbacks find the type by it.
#![forbid(unsafe_code)]

use crate::rt::Encoder;
use crate::{BoxConstraints, Reader, Rect, Size, Wire};
use std::any::TypeId;
use std::cell::RefCell;

/// A widget written in Rust: an ordinary crymbleui leaf whose measure and paint this type answers. Its fields are its
/// data ([`Wire`]: [`data!`](crate::data) writes it, or a hand `impl`); placed with `ui.custom(w)`, with `.id(..)` and a
/// click `.action(..)`. `measure` and `paint` run on crymbleui's GUI thread while crymbleui lays out and paints; there
/// they may ask crymbleui ([`measure_text`](crate::measure_text), the value structs' methods such as
/// [`BoxConstraints::constrain`]).
///
/// ```
/// use crymbleui::{BoxConstraints, Color, CustomWidget, Painter, Rect, Size};
/// crymbleui::data! {
///     pub struct Swatch { pub color: Color = Color::new(0x30, 0x80, 0xff) }
/// }
/// impl CustomWidget for Swatch {
///     fn measure(&self, c: BoxConstraints) -> Size {
///         c.constrain(Size::new(24, 24))
///     }
///     fn paint(&self, b: Rect, p: &mut Painter) {
///         p.fill_rect(Rect::new(0, 0, b.width, b.height), self.color);
///     }
/// }
/// ```
pub trait CustomWidget: Wire + 'static {
    /// The widget's size within `constraints`
    fn measure(&self, constraints: BoxConstraints) -> Size;
    /// The widget's paint at `bounds` (its own coordinates: draw from 0, 0): crymbleui's `PrimitiveBuilder` emitters,
    /// as methods of `p`
    fn paint(&self, bounds: Rect, p: &mut Painter);
    /// What names the widget where it has no id, as a crymbleui widget's `label` does: its segment of the path id
    /// (`Window/HStack/New`) and so a test's target. The default is the type's name ([`Wire::NAME`]: a Crystal widget
    /// without a label is named by its class); None names it `ForeignWidget`
    fn label(&self) -> Option<&str> {
        Self::NAME
    }
}

/// The paint of a decorated container written in Rust (crymbleui's `DecoratedContainer` subclass): its fields are its
/// data ([`Wire`]), placed by a [`Composite`](crate::Composite) as `at.decorated(&self)` with its children; its
/// `background` is painted under them and its `foreground` over them, each at the container's bounds in its own
/// coordinates (draw from 0, 0), whenever crymbleui paints the container. Both default to nothing.
///
/// ```
/// use crymbleui::{Color, Decoration, Painter, Rect};
/// crymbleui::data! {
///     pub struct Framed { pub color: Color = Color::new(255, 200, 100) }
/// }
/// impl Decoration for Framed {
///     fn foreground(&self, b: Rect, p: &mut Painter) {
///         p.draw_rect(b, self.color).width(2.0);
///     }
/// }
/// ```
pub trait Decoration: Wire + 'static {
    /// The paint under the children (crymbleui's `draw_background`)
    fn background(&self, _bounds: Rect, _p: &mut Painter) {}
    /// The paint over the children (crymbleui's `draw_foreground`)
    fn foreground(&self, _bounds: Rect, _p: &mut Painter) {}
}

/// A paint list being written: every `PrimitiveBuilder` emitter is a generated method (`p.fill_rect(..)`,
/// `p.draw_text(..).font_scale(-1)`); an emitter with optional arguments is written when its builder drops
pub struct Painter {
    pub(crate) enc: Encoder,
}

// What the callbacks call for one kind: the type read from the data, then its measure or paint
#[derive(Clone, Copy)]
struct Kind {
    measure: fn(&[u8], BoxConstraints) -> Size,
    paint: fn(&[u8], Rect, &mut Painter),
}

thread_local! {
    // THE KIND REGISTRY of this thread (the GUI thread: builds, measures and paints run there): index = kind number
    static KINDS: RefCell<Vec<(TypeId, Kind)>> = const { RefCell::new(Vec::new()) };
}

/// How many kinds the registry holds (the host asks when a stream holds a kind past the count it was told last)
pub(crate) fn kinds() -> usize {
    KINDS.with(|k| k.borrow().len())
}

/// The kind number of `W`, registered at its first use on this thread
pub(crate) fn kind_of<W: CustomWidget>() -> u32 {
    KINDS.with(|k| {
        let mut k = k.borrow_mut();
        if let Some(i) = k.iter().position(|(t, _)| *t == TypeId::of::<W>()) {
            return i as u32;
        }
        k.push((
            TypeId::of::<W>(),
            Kind {
                measure: |d, c| read::<W>(d).measure(c),
                paint: |d, b, p| read::<W>(d).paint(b, p),
            },
        ));
        u32::try_from(k.len() - 1).expect("crymbleui: 2^32 custom widget types")
    })
}

// A decoration's registry entry: `W`'s background, its foreground the kind after it
struct Decorated<W>(std::marker::PhantomData<W>);

/// The kind number of decoration `W`'s background (its foreground's is the next), both registered at its first use
pub(crate) fn decoration_kind_of<W: Decoration>() -> u32 {
    KINDS.with(|k| {
        let mut k = k.borrow_mut();
        let id = TypeId::of::<Decorated<W>>();
        if let Some(i) = k.iter().position(|(t, _)| *t == id) {
            return i as u32;
        }
        let never = |_: &[u8], _: BoxConstraints| -> Size {
            panic!("crymbleui: a decoration is never measured (its container lays out its children)")
        };
        k.push((
            id,
            Kind {
                measure: never,
                paint: |d, b, p| read::<W>(d).background(b, p),
            },
        ));
        // the foreground: the next kind, found only through its background's
        k.push((
            TypeId::of::<()>(),
            Kind {
                measure: never,
                paint: |d, b, p| read::<W>(d).foreground(b, p),
            },
        ));
        u32::try_from(k.len() - 2).expect("crymbleui: 2^32 custom widget types")
    })
}

/// A decoration into a build: its background's kind, then its data (`u32` length and the bytes of its `Wire`)
pub(crate) fn put_decoration<W: Decoration>(e: &mut Encoder, w: &W) {
    e.u32(decoration_kind_of::<W>());
    put_data(e, w);
}

// A widget's or a decoration's data: `u32` length and the bytes of its `Wire`
fn put_data<W: Wire>(e: &mut Encoder, w: &W) {
    let at = e.buf.len();
    e.u32(0);
    w.put(&mut e.buf);
    let n = e.buf.len() - at - 4;
    let n = u32::try_from(n).unwrap_or_else(|_| panic!("crymbleui: a custom widget's data of {n} bytes"));
    e.buf[at..at + 4].copy_from_slice(&n.to_le_bytes());
}

/// A custom widget into a build: its kind, its label, then its data (`u32` length and the bytes of its `Wire`). The
/// label: `0` none; the type's name ([`Wire::NAME`], the default label) `2` and the name the first time the app writes
/// the kind, `3` (the kind's name) every later time; any other `1` and the label
pub(crate) fn put<W: CustomWidget>(e: &mut Encoder, w: &W) {
    let kind = kind_of::<W>();
    e.u32(kind);
    match w.label() {
        None => e.tag(0),
        Some(l) if W::NAME == Some(l) => {
            if e.name_sent(kind) {
                e.tag(3)
            } else {
                e.tag(2);
                e.str(l)
            }
        }
        Some(l) => {
            e.tag(1);
            e.str(l)
        }
    }
    put_data(e, w);
}

// The widget its data makes; data that does not read whole as `W` (a hand `Wire` whose `get` reads other than its
// `put` wrote: too few bytes, too many, a value no field takes) is a panic naming the type
fn read<W: Wire>(data: &[u8]) -> W {
    let mut r = Reader::of(data, std::any::type_name::<W>());
    let w = W::get(&mut r);
    if r.rest() != 0 {
        panic!(
            "crymbleui: the data of a `{}` has {} bytes, its `Wire::get` read {}: its `get` and `put` disagree",
            std::any::type_name::<W>(),
            data.len(),
            data.len() - r.rest()
        )
    }
    w
}

fn kind(kind: u32) -> Kind {
    let k = KINDS.with(|k| k.borrow().get(kind as usize).map(|(_, k)| *k));
    k.unwrap_or_else(|| {
        panic!("crymbleui: no custom widget kind {kind} on this thread (a kind is registered when a build places it)")
    })
}

/// The measure callback's Rust: the widget of `kind` read from `data`, measured
pub(crate) fn measure(k: u32, data: &[u8], c: BoxConstraints) -> Size {
    (kind(k).measure)(data, c)
}

/// The paint callback's Rust: the widget of `kind` read from `data`, its paint list written into `out` (cleared first)
pub(crate) fn paint(k: u32, data: &[u8], bounds: Rect, out: &mut Vec<u8>) {
    let f = kind(k).paint;
    out.clear();
    let mut p = Painter {
        enc: Encoder::with(std::mem::take(out)),
    };
    f(data, bounds, &mut p);
    *out = p.enc.buf;
}
