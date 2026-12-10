//! Two-way binding (host/docs/dump_format.md, "Bindings"): a [`Binding`] names a
//! field of the state (its lens), and a widget given it shows the field and writes it back - each keystroke, click or
//! pick sets the field at once, with no rebuild (crymbleui's `bind:`, a `Source` the widget adopts). The host keeps
//! the Source across builds, so a widget's caret, selection and edit survive them.
#![forbid(unsafe_code)]

use crate::Ui;
use crate::rt::{Encoder, Shape};
use crate::wire::{Reader, Wire};
use std::any::TypeId;
use std::cell::Cell;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A field of the state `S` of type `T` that widgets bind to: made by [`Ui::bind`] in a build, given to a bindable
/// widget of the same build (`ui.checkbox("Done", done)`, `ui.text_input().bind(name)`,
/// `ui.combo_box_items(&items, pick)`). The widget shows the field's value as the build had it, and every edit the user
/// makes writes the field at once - no action, no rebuild: what the build computed from the field shows the new value
/// at the next rebuild. A value the app writes (an action, a timer, a mailbox's post) shows at the rebuild after it,
/// as any state does. Two widgets given one binding share it: an edit in one shows in the other at once.
///
/// The field is the one place to write the value: a Crystal app writes its `Source`, a Rust app writes the field, and
/// the binding shows it. A write through the widget's handle to the bound property (a text input's `value`, a
/// checkbox's `checked`, a combo box's `selected_index`) while the app's code holds the state - an action, a timer, a
/// hook, a mailbox's post - is refused: it panics, naming the widget and the property (`TextInput "in_c"'s value is
/// bound to a field: write the field`), and the app fails as on any panic. The handle's other properties take writes
/// as any widget's do. In `build` such a write is not refused: a build's own writes through the handles of its
/// elements are sent after its root and applied once the build is made, when no code of the app holds the state, so
/// each is the build's value and reaches the field.
///
/// The lens is resolved at each edit, against the state as it is then: a lens that panics there (an index past the end
/// of rows an action removed without a rebuild) fails the app, the message naming the binding's widget and type.
///
/// The binding is the build's: given in a later build, or in a matrix's cell (which crymbleui asks for outside the
/// build), it panics saying so. Bind a field once and give the binding to every widget that shows it: two bindings of
/// one field (two `ui.bind` that reach the same field) are refused by name when the build is sent - they would be two
/// cells, and an edit in one widget would not show in the other.
///
/// Across builds the host keeps the widget's value cell by the binding's place in the tree - the innermost container
/// with an `id` around the widget that first takes it, the widget's own `id`, and its order among the bindings of that
/// container, `id` and `T` - and by `T`: a widget with an id keeps its cell (and with it its caret and edit) wherever
/// it moves in its container, and so does each row of a list whose rows are containers with ids. Without an id a
/// widget's cell is keyed by its order among the id-less bindings of its `T` in its container: when one of them stops
/// being built, those after it take new cells (their build's values; an edit in progress there starts over). Give
/// bound widgets in lists ids.
///
/// ```
/// use crymbleui::{App, Ui};
/// struct Form { name: String, done: bool }
/// impl App for Form {
///     fn build(&self, ui: &mut Ui<Self>) {
///         let name = ui.bind(|s| &mut s.name);
///         let done = ui.bind(|s| &mut s.done);
///         ui.window("Form", 300, 120).children(|ui| {
///             ui.vstack().children(|ui| {
///                 ui.text_input().bind(name).id("name");
///                 ui.checkbox("Done", done).id("done");
///             });
///         });
///     }
/// }
/// ```
pub struct Binding<S, T> {
    // the app whose build made it, that build's generation, its lens in the build's table
    app: u32,
    generation: u32,
    lens: u32,
    // a binding is the GUI thread's (not Send, not Sync), of one state and one value type
    of: PhantomData<Of<S, T>>,
}

// What a binding is of: a state (a raw pointer: neither Send nor Sync) and a value type
type Of<S, T> = (*const S, fn() -> T);

impl<S, T> Clone for Binding<S, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S, T> Copy for Binding<S, T> {}

impl<S, T> std::fmt::Debug for Binding<S, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Binding<{}>#{}", std::any::type_name::<T>(), self.lens)
    }
}

/// A build's lens to a bound field: the field's value into the build's values (answering the field: where it is and
/// its type, none for a field of no size), an edit's value into the field, the field's type (by name)
pub(crate) trait Lensed<S> {
    fn put(&self, state: &mut S, e: &mut Encoder) -> Option<Field>;
    fn set(&self, state: &mut S, r: &mut Reader<'_>);
    fn ty(&self) -> &'static str;
}

/// A field of the state: its address and its type
pub(crate) type Field = (usize, TypeId);

struct Lens<F, T>(F, PhantomData<fn() -> T>);

impl<S, T: Wire + 'static, F: Fn(&mut S) -> &mut T> Lensed<S> for Lens<F, T> {
    fn put(&self, state: &mut S, e: &mut Encoder) -> Option<Field> {
        let field = (self.0)(state);
        e.put(&*field);
        // two fields of no size may share an address: such a field is no field to compare
        (size_of::<T>() != 0).then(|| (std::ptr::from_mut(field).addr(), TypeId::of::<T>()))
    }
    fn set(&self, state: &mut S, r: &mut Reader<'_>) {
        *(self.0)(state) = T::get(r);
    }
    fn ty(&self) -> &'static str {
        let t = std::any::type_name::<T>();
        t.rsplit("::").next().unwrap_or(t)
    }
}

pub(crate) type BoundLenses<S> = Vec<Box<dyn Lensed<S>>>;

impl<S: 'static> Ui<S> {
    /// A binding to the field `lens` names (`ui.bind(|s| &mut s.name)`), for a bindable widget of this build: see
    /// [`Binding`]. The lens is the app's own code: it runs when the build is sent (to read the field) and at each
    /// edit (to write it), never during the build itself
    pub fn bind<T: Wire + 'static>(&mut self, lens: impl Fn(&mut S) -> &mut T + 'static) -> Binding<S, T> {
        let lenses = self.bind_lenses.get_or_insert_with(Default::default);
        let lens_at = u32::try_from(lenses.len()).expect("crymbleui: more than 2^32 bindings in one build");
        lenses.push(Box::new(Lens(lens, PhantomData)));
        Binding {
            app: crate::handle::running(),
            generation: crate::handle::generation(),
            lens: lens_at,
            of: PhantomData,
        }
    }
}

/// The place of `b` in the build being written (its first use gives it the next, with the element of `shape` it is
/// given to), written as the wire's `bind:` u32; a binding of another build, or one given in a matrix's cell, panics
/// saying so
#[track_caller]
pub(crate) fn place<S, T>(e: &mut Encoder, b: Binding<S, T>, shape: &'static Shape) {
    let generation = crate::handle::generation();
    if generation == 0 {
        panic!(
            "crymbleui: a binding in a matrix's cell: crymbleui asks for a cell outside the build, which keeps no \
             binding; bind the field in the app's build, or give the cell's widget a value and an action"
        )
    }
    if b.generation != generation || b.app != crate::handle::running() {
        panic!(
            "crymbleui: {b:?} is of another build: a binding is given to widgets of the build that made it (`ui.bind` \
             in each build)"
        )
    }
    let at = e.places.get_or_insert_with(Default::default);
    let i = b.lens as usize;
    if at.bound.len() <= i {
        at.bound.resize(i + 1, 0);
    }
    if at.bound[i] == 0 {
        at.placed.push((b.lens, shape.name));
        at.bound[i] = numbered(at.placed.len());
    }
    let p = at.bound[i] - 1;
    e.u32(p);
}

/// A build's placed bindings, in place order: each one's lens and the element it was first given to
pub(crate) type Placed = Vec<(u32, &'static str)>;

/// The places of a build's bindings: each lens's place + 1 (0: not placed yet), and the lenses in place order with
/// the element each was first given to. On the build's encoder only once a binding is placed: a matrix's cell, made
/// with an encoder of its own for each cell, refuses a binding, so it carries none
#[derive(Default)]
pub(crate) struct Places {
    pub(crate) bound: Vec<u32>,
    pub(crate) placed: Placed,
}

/// The `n`-th place of a build (from 1): at most the places an edit's event carries (`BOUND | place`, 29 bits)
fn numbered(n: usize) -> u32 {
    match u32::try_from(n) {
        Ok(n) if n <= !BOUND_MASK + 1 => n,
        _ => panic!(
            "crymbleui: binding {n} of one build: an edit's event carries its place in 29 bits, so a build places \
             2^29 bindings at most"
        ),
    }
}

/// The build's values (host/docs/dump_format.md, "Bindings"): u16 0xFFFE, their count, each placed binding's field,
/// in place order - nothing when the build placed none
pub(crate) fn values<S>(lenses: &BoundLenses<S>, placed: &[(u32, &'static str)], state: &mut S, e: &mut Encoder) {
    if placed.is_empty() {
        return;
    }
    e.buf.extend_from_slice(&BINDS.to_le_bytes());
    e.u32(u32::try_from(placed.len()).expect("counted when placed"));
    let mut fields = Vec::with_capacity(placed.len());
    for &(l, el) in placed {
        let lens = &lenses[l as usize];
        let mut field = None;
        named(el, lens.ty(), "when the build read it", || field = lens.put(state, e));
        if let Some(f) = field {
            fields.push((f, el, lens.ty()));
        }
    }
    once(&mut fields);
}

/// The fields a build's bindings read, each with the element it was given to and its type: two that name one field
/// (one address, one type) are refused by name - two bindings are two Sources, so an edit in one widget would not
/// show in the other
fn once(fields: &mut [(Field, &str, &str)]) {
    fields.sort_unstable_by_key(|f| f.0);
    if let Some(w) = fields.windows(2).find(|w| w[0].0 == w[1].0) {
        panic!(
            "crymbleui: two bindings to one field (a {}, given to {} and {}): bind once and pass the binding to both",
            w[0].2, w[0].1, w[1].1
        )
    }
}

// The lens of a binding given to `el`, of type `ty`, run: its panic becomes one that names the binding
fn named(el: &str, ty: &str, when: &str, f: impl FnOnce()) {
    if let Err(p) = catch_unwind(AssertUnwindSafe(f)) {
        let why = p
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| p.downcast_ref::<&str>().copied())
            .unwrap_or("(no message)");
        panic!("crymbleui: the lens of {el}'s binding to a {ty} panicked {when}: {why}")
    }
}

/// The marker before a build's bindings' values
pub(crate) const BINDS: u16 = 0xFFFE;

/// The event of a bound write (host/docs/dump_format.md, "Bindings"): BOUND | the binding's place in the live build
pub(crate) const BOUND: u32 = 0x6000_0000;
pub(crate) const BOUND_MASK: u32 = 0xE000_0000;

/// An edit of the binding at `place` of the live build: its value into the field, without marking the state changed
/// (the widget shows it already: no rebuild). The lens is resolved now, against the state as it is now
pub(crate) fn write<S>(
    lenses: &BoundLenses<S>,
    placed: &[(u32, &'static str)],
    place: u32,
    state: &mut S,
    r: &mut Reader<'_>,
) {
    let Some(&(l, el)) = placed.get(place as usize) else {
        panic!(
            "crymbleui: binding {place} is not of the current build (it placed {})",
            placed.len()
        )
    };
    let lens = &lenses[l as usize];
    named(el, lens.ty(), "at an edit", || lens.set(state, r));
}

thread_local! {
    // A bound widget's write told while the app's code held the state: refused, for the write that caused it to name
    static REFUSED: Cell<bool> = const { Cell::new(false) };
}

/// A bound widget's write, told while the app's code holds the state: not written into the field (a lens resolved
/// against the state the app is changing would reach another field); the handle write that caused it panics
pub(crate) fn refuse() {
    REFUSED.set(true);
}

/// After a handle's write of `prop` through `h`: whether the host told a bound write the state could not take, which
/// panics naming the widget and the property
#[track_caller]
pub(crate) fn refused<C>(h: crate::Handle<C>, prop: &str) {
    if REFUSED.get() {
        REFUSED.set(false);
        let class = std::any::type_name::<C>().rsplit("::").next().unwrap_or("?");
        let widget = crate::Handle::<crate::widget::Widget>::new(h.app, h.generation, h.index);
        let w = match widget.id().flatten() {
            Some(id) => format!("{class} {id:?}"),
            None => format!("a {class}"),
        };
        panic!(
            "crymbleui: {w}'s {prop} is bound to a field: write the field (a write through a handle to a bound \
             property while the app's code holds the state - an action, a timer, a hook, a post - is refused; the \
             binding shows the field)"
        )
    }
}

/// After the app's code held the state: a bound write it caused through no handle's write, refused by name
pub(crate) fn none_refused() {
    if REFUSED.get() {
        REFUSED.set(false);
        panic!(
            "crymbleui: a bound widget's value was written while the app's code held the state: write the field \
             (the binding shows it)"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handle::{Running, Writing};

    #[derive(Default)]
    struct S {
        name: String,
        n: i32,
        on: bool,
    }

    // A build of app 1, generation 3: the bindings' places as they are first given (a lens made but never given takes
    // none), the values in place order, an edit into its field
    #[test]
    fn places_number_first_uses_and_edits_reach_their_fields() {
        let _running = Running::enter(1);
        let _writing = Writing::start(3);
        let mut ui = Ui::<S>::new(Vec::new(), Vec::new());
        let (_name, n, on) = (ui.bind(|s| &mut s.name), ui.bind(|s| &mut s.n), ui.bind(|s| &mut s.on));
        let place = |ui: &mut Ui<S>, f: &dyn Fn(&mut Encoder)| {
            let at = ui.enc.buf.len();
            f(&mut ui.enc);
            u32::from_le_bytes(ui.enc.buf[at..at + 4].try_into().unwrap())
        };
        let (input, checkbox) = (&crate::shapes::TEXT_INPUT, &crate::shapes::CHECKBOX_0);
        assert_eq!(
            place(&mut ui, &|e| super::place(e, on, checkbox)),
            0,
            "first given, first place"
        );
        assert_eq!(
            place(&mut ui, &|e| super::place(e, n, input)),
            1,
            "the next given, the next place (a lens never given takes none)"
        );
        assert_eq!(
            place(&mut ui, &|e| super::place(e, on, input)),
            0,
            "given again: its place"
        );
        let placed = ui.enc.places.take().expect("two places").placed;
        assert_eq!(
            placed,
            [(2, "checkbox"), (1, "text_input")],
            "each with the element it was first given to"
        );
        let mut s = S {
            name: "x".into(),
            n: 7,
            on: true,
        };
        let mut e = Encoder::with(Vec::new());
        let lenses = ui.bind_lenses.take().expect("three lenses");
        values(&lenses, &placed, &mut s, &mut e);
        assert_eq!(e.buf, [0xFE, 0xFF, 2, 0, 0, 0, 1, 7, 0, 0, 0]);
        write(&lenses, &placed, 1, &mut s, &mut Reader::new(&(-2_i32).to_le_bytes()));
        assert_eq!(s.n, -2);
        assert_eq!(numbered(1 << 29), 1 << 29, "place 2^29 - 1, the last an event carries");
        let past = std::panic::catch_unwind(|| numbered((1 << 29) + 1));
        assert!(past.is_err(), "a place past the event slot's 29 bits is refused");
        let (a, b) = (TypeId::of::<i32>(), TypeId::of::<[i32; 1]>());
        once(&mut [((8, a), "x", "i32"), ((16, a), "y", "i32"), ((8, b), "z", "[i32; 1]")]);
        let twice =
            std::panic::catch_unwind(|| once(&mut [((8, a), "x", "i32"), ((16, a), "y", "i32"), ((8, a), "z", "i32")]));
        assert!(twice.is_err(), "one field (address and type) twice: refused");
        let mut none = Encoder::with(Vec::new());
        values(&lenses, &[], &mut s, &mut none);
        assert!(none.buf.is_empty(), "no binding placed: no section");
    }
}
