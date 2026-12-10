//! Handles: a widget instance crymbleui made, named from Rust (host/docs/dump_format.md, "Handles").
#![forbid(unsafe_code)]

use crate::rt::{Answer, Encoder, call};
use crate::{Reader, Wire};
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, Ordering};

// The handle calls' `call` ops, beside the dump's numbering
const FIND: u32 = 0x8000_0000;
const SET: u32 = FIND + 1;
const GET: u32 = FIND + 2;
const ROOT: u32 = FIND + 3;
const FIND_ALL: u32 = FIND + 4;
const IS: u32 = FIND + 5;
const HOVERED: u32 = FIND + 6;
const ANNOUNCE: u32 = FIND + 7;
/// The setter slot that enters an element into its build's handle table
pub(crate) const HANDLE: u8 = 0xFD;

/// One widget instance crymbleui made: an element of a build (`.handle()`, as Crystal's `b = button(..)`) or one the
/// live tree holds ([`find`](crate::Commands::find)). `C` is its class (a marker of [`widget`](crate::widget)): the
/// handle has the properties of `C` and of every class above it - `set_x(v)` writes crymbleui's `x=`, `x()` reads
/// crymbleui's `x`.
///
/// It names that INSTANCE, as a Crystal reference does: valid while its build is the live one and the widget lives -
/// it is in the live tree, or it is one of that build's unplaced widgets (`ui.unplaced(..)`: placed nowhere, as
/// Crystal's `Button.new`, living as long as its build) - inside a callback of its own app. A rebuild replaces every
/// widget, so a handle of an earlier build answers `false` and `None`: find the widget again. A write through a valid
/// handle takes effect as a Crystal app's write of the same setter: a visual property shows in the next frame. Through
/// an invalid handle a write does nothing. It is not `Send`.
///
/// In `build`, a write through a handle of the build being written is sent after the build's root and shows in that
/// build's first frame; a read through it answers `None` (its widget is made when crymbleui replays the build).
/// [`find`](crate::Commands::find) there answers the LIVE tree's widget, as Crystal's `find` does in `build`.
///
/// An element with a children or rows block (`vstack`, `recursive_grid`, ..) has no `.handle()`: it closes with its
/// block. Give it an `id` and [`find`](crate::Commands::find) it where it is used: `s.find::<VStack>("status")`.
///
/// ```
/// use crymbleui::widget::Button;
/// use crymbleui::{App, Commands, Ui};
/// struct Lamp { on: std::cell::Cell<bool> }
/// impl App for Lamp {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.window("Lamp", 200, 100).children(|ui| {
///             let b = ui.button("Disabled").action(|_| {}).handle(); // `b = button("Disabled") { }`
///             b.set_enabled(false);                                // `b.enabled = false`
///             ui.button("Blink").id("blink").action(|s| {
///                 // no state written, no rebuild: the live button recoloured
///                 s.on.set(!s.on.get());
///                 if let Some(b) = s.find::<Button>("blink") {
///                     b.set_background_color(Some(crymbleui::Color::new(255, 165, 0)));
///                 }
///             });
///         });
///     }
/// }
/// ```
pub struct Handle<C> {
    // the app that made it (0: none), its build's generation, its place in that build's table
    pub(crate) app: u32,
    pub(crate) generation: u32,
    pub(crate) index: u32,
    class: PhantomData<fn() -> C>,
    gui: PhantomData<*const ()>,
}

impl<C> Handle<C> {
    pub(crate) fn new(app: u32, generation: u32, index: u32) -> Self {
        Handle {
            app,
            generation,
            index,
            class: PhantomData,
            gui: PhantomData,
        }
    }
}

impl<C> Handle<C> {
    /// crymbleui's `find_all` with its class test (`w.find_all { |x| x.is_a?(D) }`): every widget of this one's subtree
    /// that is a `D`, in crymbleui's order - this widget first when it is one, then its children's, depth first - as
    /// handles of the live tree. No widgets when this handle is no longer valid, or is one of the build being written.
    /// A widget answered again keeps its handle: reading the tree on every tick does not grow what the library keeps.
    /// In `build` (from [`root`](crate::Commands::root) or `find` there) the handles are the previous, still live
    /// tree's: a write through one reaches that widget at once, and the new build keeps only what crymbleui carries
    /// over by reconciling (a panel's `closed`), as in Crystal.
    ///
    /// panels_demo's `r.find_all { |w| w.is_a?(WindowPanel) }.count { |p| !p.closed }` in `build`:
    ///
    /// ```
    /// use crymbleui::widget::WindowPanel;
    /// use crymbleui::{App, Commands, Ui};
    /// struct PanelsDemo;
    /// impl PanelsDemo {
    ///     fn open_panel_count(&self) -> usize {
    ///         let Some(r) = self.root() else { return 3 }; // no root yet: the first build
    ///         r.find_all::<WindowPanel>().iter().filter(|p| p.closed() == Some(false)).count()
    ///     }
    /// }
    /// impl App for PanelsDemo {
    ///     fn build(&self, ui: &mut Ui<Self>) {
    ///         ui.window("Panels", 400, 300).children(|ui| {
    ///             ui.text(format!("Open Panels: {}", self.open_panel_count()));
    ///             ui.window_panel("Tools", 50.0, 100.0, 200.0, 150.0).id("tools_panel").children(|_| {});
    ///         });
    ///     }
    /// }
    /// ```
    pub fn find_all<D: WidgetClass>(self) -> Vec<Handle<D>> {
        if !ours(&self) || self.generation == WRITING.get() {
            return Vec::new();
        }
        let All(places) = call(FIND_ALL, "Handle::find_all", &head(self, D::CLASS));
        places
            .into_iter()
            .map(|i| Handle::new(self.app, self.generation, i))
            .collect()
    }

    /// crymbleui's `user_data[key]?`: the value its element was given for `key` (`.user_data(..)`; a key given twice:
    /// the last), answered in Rust - nothing crosses. `None` when the element was given no such key, outside a callback
    /// of its app, through a handle of the build being written (as a read is), and through one of an earlier build: a
    /// rebuild makes every widget anew, with the user data its build gives it (crymbleui does not carry it over).
    ///
    /// statusbar_demo's status line, from the hovered button's text:
    ///
    /// ```
    /// use crymbleui::{App, Commands, Ui};
    /// struct Demo;
    /// impl App for Demo {
    ///     fn build(&self, ui: &mut Ui<Self>) {
    ///         ui.window("Status", 400, 200).children(|ui| {
    ///             ui.button("Save").user_data(&[("hover_text", "Save the file")]).action(|_| {});
    ///             let status = ui.statusbar().text("Ready").handle();
    ///             ui.on_hover_change(move |s| {
    ///                 let text = s.hovered_widget().and_then(|w| w.user_data("hover_text"));
    ///                 status.set_text(text.as_deref().unwrap_or("Ready"));
    ///             });
    ///         });
    ///     }
    /// }
    /// ```
    ///
    /// A value is a string, as crymbleui's `Hash(Symbol, String)` holds:
    ///
    /// ```compile_fail
    /// # use crymbleui::{App, Ui};
    /// # struct Demo;
    /// # impl App for Demo { fn build(&self, ui: &mut Ui<Self>) {
    /// ui.button("Save").user_data(&[("count", 1)]).action(|_| {});
    /// # } }
    /// ```
    ///
    /// and only the elements crymbleui gives user data take it (`button`, `text_input`), not a text:
    ///
    /// ```compile_fail
    /// # use crymbleui::{App, Ui};
    /// # struct Demo;
    /// # impl App for Demo { fn build(&self, ui: &mut Ui<Self>) {
    /// ui.text("Saved").user_data(&[("hover_text", "x")]);
    /// # } }
    /// ```
    pub fn user_data(self, key: &str) -> Option<String> {
        // a handle of the build being written answers none too: its table is kept once that build returned
        if !ours(&self) {
            return None;
        }
        crate::app::CURRENT.with(|c| c.borrow().as_ref()?.user_data(self.generation, self.index, key))
    }
}

impl<C> Clone for Handle<C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C> Copy for Handle<C> {}

impl<C> PartialEq for Handle<C> {
    fn eq(&self, other: &Self) -> bool {
        (self.app, self.generation, self.index) == (other.app, other.generation, other.index)
    }
}

impl<C> Eq for Handle<C> {}

impl<C> std::fmt::Debug for Handle<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Handle<{}>(build {}, #{})",
            std::any::type_name::<C>().rsplit("::").next().unwrap_or("?"),
            self.generation,
            self.index
        )
    }
}

/// A crymbleui widget class: a marker of [`widget`](crate::widget), the type parameter of a [`Handle`] and of
/// [`find`](crate::Commands::find) (crymbleui's class test `.as?(C)`). Sealed.
///
/// ```
/// use crymbleui::widget::{Text, Widget};
/// use crymbleui::{App, Commands, Handle, State};
/// # #[derive(Default)] struct Panel;
/// # impl App for Panel { fn build(&self, _: &mut crymbleui::Ui<Self>) {} }
/// fn disable(s: &State<'_, Panel>, id: &str) {
///     // any widget: a property of Widget's; a Text: Text's own too
///     if let Some(w) = s.find::<Widget>(id) {
///         w.set_enabled(false);
///     }
///     let t: Option<Handle<Text>> = s.find(id); // None when the widget of `id` is no Text
///     if let Some(t) = t {
///         t.set_text("disabled");
///     }
/// }
/// ```
pub trait WidgetClass: crate::seal::Class {
    #[doc(hidden)]
    const CLASS: u32;
}

static APPS: AtomicU32 = AtomicU32::new(0);

/// A new runtime's id, unique in the process, never 0
pub(crate) fn new_app() -> u32 {
    APPS.fetch_add(1, Ordering::Relaxed) + 1
}

thread_local! {
    // The app whose callback runs on this thread (0: none): only its handles reach crymbleui
    static RUNNING: Cell<u32> = const { Cell::new(0) };
    // The build being written on this thread (its generation, 0: none), its handles made so far, and the writes through
    // them, sent after its root
    static WRITING: Cell<u32> = const { Cell::new(0) };
    static MADE: Cell<u32> = const { Cell::new(0) };
    static WRITES: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The extent of a callback of app `app`; the app around it back when it ends, a panic included
pub(crate) struct Running(u32);

impl Running {
    pub(crate) fn enter(app: u32) -> Self {
        Running(RUNNING.replace(app))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.set(self.0);
    }
}

fn ours<C>(h: &Handle<C>) -> bool {
    h.app != 0 && h.app == RUNNING.get()
}

/// Whether a build is being written on this thread
pub(crate) fn writing() -> bool {
    WRITING.get() != 0
}

/// The extent of one build being written. When it ends, a panic included, WRITING and MADE are restored and the
/// queued writes are dropped, not restored
pub(crate) struct Writing {
    outer: (u32, u32),
}

impl Writing {
    pub(crate) fn start(generation: u32) -> Self {
        let outer = (WRITING.replace(generation), MADE.replace(0));
        Writing { outer }
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        WRITING.set(self.outer.0);
        MADE.set(self.outer.1);
        // the one clear: Drop runs on unwind too, so a panicking build's writes die with it, before any later build
        WRITES.with(|w| w.borrow_mut().clear());
    }
}

/// The u16 that begins a build's writes, after its root and the statements after it (host/docs/dump_format.md, "A
/// build"): where an element's op would be
pub(crate) const WRITES_MARK: u16 = 0xFFFF;

/// The build's writes through its handles, appended to its stream after its root and the statements after it:
/// [`WRITES_MARK`], then the writes (nothing when there are none)
pub(crate) fn flush(out: &mut Vec<u8>) {
    WRITES.with(|w| {
        let mut w = w.borrow_mut();
        if !w.is_empty() {
            out.extend_from_slice(&WRITES_MARK.to_le_bytes());
            out.append(&mut w);
        }
    });
}

/// The generation of the build being written on this thread (0: none - a matrix's cell, an action)
pub(crate) fn generation() -> u32 {
    WRITING.get()
}

/// Whether a build is being written (a matrix's cell is written outside every build)
pub(crate) fn in_build() -> bool {
    WRITING.get() != 0
}

/// `.handle()`: the next place of the build being written (its element closes with the handle slot)
pub(crate) fn made<C>() -> Handle<C> {
    let generation = WRITING.get();
    if generation == 0 {
        panic!(
            "crymbleui: `.handle()` is made in `build`: a matrix's cell is written when crymbleui asks, outside the build"
        )
    }
    let index = MADE.get();
    MADE.set(index + 1);
    Handle::new(RUNNING.get(), generation, index)
}

/// The place an element's user data took (`.handle()` after `.user_data(..)`): the build's last
pub(crate) fn last_made<C>() -> Handle<C> {
    Handle::new(RUNNING.get(), WRITING.get(), MADE.get() - 1)
}

/// A property's write (`prop`: its number, `name` its name; `put` writes the value): false outside a callback of the
/// handle's app; a handle of the build being written: kept for after the root (true); any other: crymbleui's answer -
/// a write that reaches a bound field while the app's code holds the state panics naming it (`crate::binding`)
#[track_caller]
pub(crate) fn set<C>(h: Handle<C>, prop: u32, name: &str, put: impl FnOnce(&mut Encoder)) -> bool {
    if !ours(&h) {
        return false;
    }
    if h.generation != 0 && h.generation == WRITING.get() {
        WRITES.with(|w| {
            let mut e = Encoder::with(std::mem::take(&mut *w.borrow_mut()));
            e.u32(h.index);
            e.u32(prop);
            put(&mut e);
            *w.borrow_mut() = e.buf;
        });
        return true;
    }
    let mut e = head(h, prop);
    put(&mut e);
    let set = call::<bool>(SET, "a handle's property setter", &e);
    crate::binding::refused(h, name);
    set
}

/// The head of a handle's set and get (wire.samples `handlecall`), and of `find_all` (a class in the property's place)
pub(crate) fn head<C>(h: Handle<C>, prop: u32) -> Encoder {
    let mut e = Encoder::call();
    e.u32(h.generation);
    e.u32(h.index);
    e.u32(prop);
    e
}

/// A property's read: None outside a callback of the handle's app, through a handle of the build being written, and
/// through one crymbleui no longer holds live
pub(crate) fn get<C, T: Wire>(h: Handle<C>, prop: u32) -> Option<T> {
    if !ours(&h) || h.generation == WRITING.get() {
        return None;
    }
    call::<Option<T>>(GET, "a handle's property getter", &head(h, prop))
}

/// An announcement `k` (the dump's `grid announce` lines) on a matrix: its arguments written by `put`. False outside a
/// callback of the handle's app, through a handle of the build being written (its matrix reads its grid whole when
/// made), and through one crymbleui no longer holds live
pub(crate) fn announce<C>(h: Handle<C>, k: u32, put: impl FnOnce(&mut Vec<u8>)) -> bool {
    if !ours(&h) || h.generation == WRITING.get() {
        return false;
    }
    let mut e = head(h, k);
    put(&mut e.buf);
    call::<bool>(ANNOUNCE, "an announcement on a matrix", &e)
}

/// The app whose callback runs on this thread (0: none)
pub(crate) fn running() -> u32 {
    RUNNING.get()
}

/// The handle (`app`, `generation`, `index`) as a drag carries it into the build being written: its index there. A
/// handle of another build or app panics, naming it: the host knows a drag's widget by the build's own table, as
/// crymbleui's drag holds the instance the build made
pub(crate) fn of_this_build(app: u32, generation: u32, index: u32) -> u32 {
    let writing = WRITING.get();
    if app == 0 || app != RUNNING.get() || writing == 0 || generation != writing {
        panic!(
            "crymbleui: a drag of a widget carries a handle of the build being written (an unplaced element's \
             `.handle()`), not one of build {generation}{}",
            if app == 0 || app != RUNNING.get() {
                " of another app (or none)".to_string()
            } else if writing == 0 {
                " outside a build (a matrix's cell is written outside it)".to_string()
            } else {
                format!(" in build {writing}")
            }
        )
    }
    index
}

/// crymbleui's `as?(C)` on the widget of handle (`app`, `generation`, `index`): its handle as a `C`, when the handle is
/// valid and its widget is a `C`; None outside a callback of its app and for a handle of the build being written
pub(crate) fn is<C: WidgetClass>(app: u32, generation: u32, index: u32) -> Option<Handle<C>> {
    let h = Handle::new(app, generation, index);
    if !ours(&h) || generation == WRITING.get() {
        return None;
    }
    call::<bool>(IS, "DragData::widget_as", &head(h, C::CLASS)).then_some(h)
}

/// None outside a callback of an app
pub(crate) fn find<C: WidgetClass>(id: &str) -> Option<Handle<C>> {
    let app = RUNNING.get();
    if app == 0 {
        return None;
    }
    let mut e = Encoder::call();
    e.str(id);
    e.u32(C::CLASS);
    call::<Found>(FIND, "find", &e).0.map(|(g, i)| Handle::new(app, g, i))
}

/// None outside a callback of an app
pub(crate) fn root() -> Option<Handle<crate::widget::Widget>> {
    let app = RUNNING.get();
    if app == 0 {
        return None;
    }
    call::<Found>(ROOT, "root", &Encoder::call())
        .0
        .map(|(g, i)| Handle::new(app, g, i))
}

/// None outside a callback of an app
pub(crate) fn hovered() -> Option<Handle<crate::widget::Widget>> {
    let app = RUNNING.get();
    if app == 0 {
        return None;
    }
    call::<Found>(HOVERED, "hovered_widget", &Encoder::call())
        .0
        .map(|(g, i)| Handle::new(app, g, i))
}

/// `find_all`'s answer (wire.samples `foundall`): the places, all of the receiver's generation
pub(crate) struct All(pub(crate) Vec<u32>);

impl Answer for All {
    fn read(r: &mut Reader<'_>) -> Self {
        let n = crate::wire::get_u32(r) as usize;
        if n > r.rest() / 4 {
            r.refuse(format_args!(
                "find_all's answer counts {n} handles; {} bytes follow",
                r.rest()
            ))
        }
        All((0..n).map(|_| crate::wire::get_u32(r)).collect())
    }
}

/// `find`'s (and `root`'s) answer (wire.samples `found`)
pub(crate) struct Found(pub(crate) Option<(u32, u32)>);

impl Answer for Found {
    fn read(r: &mut Reader<'_>) -> Self {
        match u8::get(r) {
            0 => Found(None),
            1 => Found(Some((crate::wire::get_u32(r), crate::wire::get_u32(r)))),
            t => r.refuse(format_args!("find's answer is 0 or 1, not {t}")),
        }
    }
}
