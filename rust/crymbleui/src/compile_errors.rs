//! The compile errors an application meets, each a rustdoc `compile_fail`
//! test with its error code, beside a control that compiles. Not API.
//!
//! Not here: a variant-only setter on the wrong variant (E0599): no overloaded builder of the dump has one (the
//! generator's test `rule_two_a_generic_over_the_rust_different_types` shows the impl it would sit on).
#![forbid(unsafe_code)]

/// the control: the same app with every line right compiles
///
/// ```
/// use crymbleui::{App, Color, Commands, Ui, widget::Text};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.text("a").color(Color::WHITE).handle().set_padding(1.0);
///         ui.button("t").action(|s| { if let Some(h) = s.find::<Text>("a") { h.set_text("b"); } });
///         ui.checkbox("Show done", self.flag).action(|s| s.n += 1);
///         ui.text_input().action(|s, v: String| s.name = v);
///         let (name, flag) = (ui.bind(|s| &mut s.name), ui.bind(|s| &mut s.flag));
///         ui.text_input().bind(name);
///         ui.checkbox("Bound", flag);
///         ui.button("x").action(|s| s.n += 1);
///         for i in 0..3 { let k = format!("{i}"); ui.button("x").action(move |s| s.n = k.len() as i32); }
///         let _ = ids::INC;
///     }
/// }
/// ```
pub struct Case0;

/// A wrong argument type: `text` takes a string
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.text(42);
///     }
/// }
/// ```
pub struct Case1;

/// A wrong optional type (e2): `spacing` takes a number
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.vstack().spacing("6");
///     }
/// }
/// ```
pub struct Case2;

/// An unknown element (e3)
///
/// ```compile_fail,E0599
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.vbox();
///     }
/// }
/// ```
pub struct Case3;

/// An unknown argument (e4): rustc suggests `color`
///
/// ```compile_fail,E0599
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.text("a").colour(Color::WHITE);
///     }
/// }
/// ```
pub struct Case4;

/// A missing required argument (e5)
///
/// ```compile_fail,E0061
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.checkbox("Show done").action(|s| s.n += 1);
///     }
/// }
/// ```
pub struct Case5;

/// A child in a leaf (e6): `text` has no `children`
///
/// ```compile_fail,E0599
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.text("a").children(|ui| { ui.text("b"); });
///     }
/// }
/// ```
pub struct Case6;

/// A misspelled id constant (e7)
///
/// ```compile_fail,E0425
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.button("x").id(ids::INK);
///     }
/// }
/// ```
pub struct Case7;

/// A wrong payload type (e8): `text_input`'s action gets a String
///
/// ```compile_fail,E0282
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.text_input().action(|s, v: i32| s.n = v);
///     }
/// }
/// ```
pub struct Case8;

/// Reading `self` in an action (e9): the action outlives the build
///
/// ```compile_fail,E0521
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.button("x").action(|s| s.n += self.n);
///     }
/// }
/// ```
pub struct Case9;

/// A loop variable not moved (e10): rustc suggests `move`
///
/// ```compile_fail,E0373
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         for i in 0..3 { let k = format!("{i}"); ui.button("x").action(|s| s.n = k.len() as i32); }
///     }
/// }
/// ```
pub struct Case10;

/// No overload takes the type (rule 2, no variant): `checkbox` takes a bool or a CheckState
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Color, Ui};
/// mod ids { pub const INC: &str = "inc"; }
/// struct S { n: i32, flag: bool, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.checkbox("x", 3);
///     }
/// }
/// ```
pub struct Case11;

/// the control of the next three: a `Headless` used where it was made, the state read between acts, `run` given the
/// maker
///
/// ```no_run
/// use crymbleui::{App, Ui, testing::{self, Headless}};
/// #[derive(Default)]
/// struct S { n: i32 }
/// impl App for S { fn build(&self, ui: &mut Ui<Self>) { ui.window("s", 10, 10).children(|_| {}); } }
/// testing::run(|| {
///     let mut h = Headless::new(S::default()).unwrap();
///     h.click("x");
///     let n = h.state().n;
///     h.click("x");
///     assert_eq!(h.state().n, n);
/// });
/// let _ = crymbleui::run(S::default);
/// ```
pub struct Case12;

/// A `Headless` sent to another thread: it is not `Send` (only the GUI thread may reach crymbleui)
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Ui, testing::{self, Headless}};
/// #[derive(Default)]
/// struct S;
/// impl App for S { fn build(&self, ui: &mut Ui<Self>) { ui.window("s", 10, 10).children(|_| {}); } }
/// testing::run(|| {
///     let mut h = Headless::new(S).unwrap();
///     std::thread::spawn(move || h.click("x"));
/// });
/// ```
pub struct Case13;

/// `run` given the state, not its maker: "expected an `FnOnce()` closure, found `S`"
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Ui};
/// #[derive(Default)]
/// struct S;
/// impl App for S { fn build(&self, ui: &mut Ui<Self>) { ui.window("s", 10, 10).children(|_| {}); } }
/// let _ = crymbleui::run(S::default());
/// ```
pub struct Case14;

/// The state held across an act: the act runs the app's actions on it and rebuilds, so the borrow cannot live across
/// it (the acts take `&mut self`)
///
/// ```compile_fail,E0502
/// use crymbleui::{App, Ui, testing::{self, Headless}};
/// #[derive(Default)]
/// struct S { n: i32 }
/// impl App for S { fn build(&self, ui: &mut Ui<Self>) { ui.window("s", 10, 10).children(|_| {}); } }
/// testing::run(|| {
///     let mut h = Headless::new(S::default()).unwrap();
///     let s = h.state();
///     h.click("x");
///     assert_eq!(s.n, 1);
/// });
/// ```
pub struct Case15;

/// The start as a method on the state (`&mut self`): it would take the state mutably on every start, a rebuild
/// whether it wrote or not; the start is `fn start(s: &mut State<'_, Self>)`, rebuilding as an action does
///
/// ```compile_fail,E0185
/// use crymbleui::{App, Ui};
/// struct S { n: i32 }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) { ui.window("s", 10, 10).children(|_| {}); }
///     fn start(&mut self) { self.n = 1; }
/// }
/// ```
pub struct Case16;

/// A widget built in a grid's block outside every row (crymbleui raises for one): the rows offer nothing but `row`
///
/// ```compile_fail,E0599
/// use crymbleui::{App, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.recursive_grid().rows(|g| {
///             g.button("x").action(|_| {});
///         });
///     }
/// }
/// ```
pub struct Case17;

/// A hand `Wire` of a struct with a `DragData` field reading it as `DragData::get(r)`: the inherent `get::<T>` (an
/// `on_drop`'s typed read) is found first, so the call does not compile - never another read; the field reads as
/// `<DragData as Wire>::get(r)`, as a `BTreeSet` field reads past std's `BTreeSet::get`
///
/// ```compile_fail,E0308
/// use crymbleui::{DragData, Reader, Wire};
/// struct Held { d: DragData }
/// impl Wire for Held {
///     fn put(&self, o: &mut Vec<u8>) { self.d.put(o) }
///     fn get(r: &mut Reader<'_>) -> Self { Held { d: DragData::get(r) } }
/// }
/// ```
pub struct Case18;

/// A handle sent to another thread: it is not `Send` (a handle reaches crymbleui on the GUI thread only, inside a
/// callback of its app)
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Commands, Ui, widget::Text};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.text("t").id("t");
///         ui.button("x").action(|s| {
///             let h = s.find::<Text>("t").unwrap();
///             std::thread::spawn(move || h.set_text("from another thread"));
///         });
///     }
/// }
/// ```
pub struct Case19;

/// `.handle()` on an element that takes a children block: it has none (a container closes with its children). Give it
/// an `id` and `find::<VStack>(id)` it where it is used
///
/// ```compile_fail,E0599
/// use crymbleui::{App, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         let v = ui.vstack().handle();
///         v.set_padding(4.0);
///     }
/// }
/// ```
pub struct Case20;

/// A custom widget's data written through a handle: there is no such setter (nor a getter of its encoded bytes). Its
/// data is its typed value, written by the build: change the state the build reads
///
/// ```compile_fail,E0599
/// use crymbleui::{App, BoxConstraints, Commands, CustomWidget, Painter, Rect, Size, Ui, widget::ForeignWidget};
/// crymbleui::data! {
///     #[derive(Clone, Debug, PartialEq)]
///     struct Dot { r: f64 = 4.0 }
/// }
/// impl CustomWidget for Dot {
///     fn measure(&self, c: BoxConstraints) -> Size { c.constrain(Size::new(self.r, self.r)) }
///     fn paint(&self, _: Rect, _: &mut Painter) {}
/// }
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.custom(Dot::default()).id("d");
///         ui.button("x").action(|s| {
///             let _ = s.find::<ForeignWidget>("d").unwrap().set_data(&[0xff; 4]);
///         });
///     }
/// }
/// ```
pub struct Case21;

/// A composite writing two elements into its slot: a slot holds ONE element (Crystal's composite IS its one container;
/// its children go into that container's `children`). The control: one container, its children, a decoration
///
/// ```
/// use crymbleui::{Composite, Decoration, Placed, Slot};
/// crymbleui::data! { struct One { a: String = String::new() } }
/// impl Decoration for One {}
/// impl Composite for One {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.decorated(&self).padding(4.0).children(|ui| {
///             ui.text(&self.a);
///             ui.button("Press").action(|_| {});
///         })
///     }
/// }
/// ```
///
/// ```compile_fail,E0382
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Two { a: String = String::new() } }
/// impl Composite for Two {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.vstack().children(|_| {});
///         at.hstack().children(|_| {})
///     }
/// }
/// ```
pub struct Case22;

/// A composite whose element is no container builder of the composable set (`vstack`, `hstack`, `flow`, `tabs`,
/// `decorated`): a slot has no other method. A button inside a container is that container's child
///
/// ```compile_fail,E0599
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Pressable { a: String = String::new() } }
/// impl Composite for Pressable {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.button("Press").action(|_| {})
///     }
/// }
/// ```
pub struct Case23;

/// A slot made by the app: it is made by `ui.compose(..)` only (its fields are the crate's)
///
/// ```compile_fail,E0451
/// use crymbleui::{App, Slot, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         Slot { ui, name: None }.vstack();
///     }
/// }
/// ```
pub struct Case24;

/// A composite writing no element into its slot - an empty `build`, or the slot dropped or forgotten: its one element
/// is what `build` answers, a [`Placed`](crate::Placed) that only an element's `children(..)` makes (Crystal's composite
/// IS its container, always placed). A container without children writes `.children(|_| {})`
///
/// ```compile_fail,E0308
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Empty { a: i32 = 0 } }
/// impl Composite for Empty {
///     fn build<S: 'static>(self, _at: Slot<S>) -> Placed {}
/// }
/// ```
///
/// ```compile_fail,E0308
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Forgot { a: i32 = 0 } }
/// impl Composite for Forgot {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         std::mem::forget(at);
///     }
/// }
/// ```
pub struct Case25;

/// A statement written where a composite's ONE element goes: a slot has the composable builders only, so a statement
/// (`on_closed`, which places no widget) is no element of it, and no [`Placed`](crate::Placed) is made from it. Inside
/// the element's children it compiles (the control) and panics when the build writes it, naming it: a crymbleui
/// container class has no `on_closed` (the App's), so Crystal's composite cannot write one
///
/// ```compile_fail,E0599
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Closer { a: i32 = 0 } }
/// impl Composite for Closer {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.on_closed(|_| {})
///     }
/// }
/// ```
///
/// ```
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Closer { a: i32 = 0 } }
/// impl Composite for Closer {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.vstack().children(|ui| {
///             ui.on_closed(|_| {});
///         })
///     }
/// }
/// ```
pub struct Case26;

/// A [`Placed`](crate::Placed) kept beyond its composite's build (stashed in a static, to be answered by another
/// composite that places nothing): it lives as long as its [`Slot`](crate::Slot), so no `'static` place takes it, and
/// no other slot's build answers one. The control: answered where it was made
///
/// ```compile_fail,E0521
/// use crymbleui::{Composite, Placed, Slot};
/// use std::cell::RefCell;
/// thread_local! { static KEPT: RefCell<Option<Placed<'static>>> = const { RefCell::new(None) }; }
/// crymbleui::data! { struct Stasher { a: i32 = 0 } }
/// impl Composite for Stasher {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         let p = at.vstack().children(|_| {});
///         KEPT.with(|k| *k.borrow_mut() = Some(p));
///         panic!("caught by the app")
///     }
/// }
/// ```
///
/// ```compile_fail
/// use crymbleui::{Composite, Placed, Slot};
/// fn kept() -> Placed<'static> {
///     unimplemented!()
/// }
/// crymbleui::data! { struct Ghost { a: i32 = 0 } }
/// impl Composite for Ghost {
///     fn build<S: 'static>(self, _at: Slot<S>) -> Placed {
///         kept()
///     }
/// }
/// ```
///
/// ```
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Plain { a: i32 = 0 } }
/// impl Composite for Plain {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         let p = at.vstack().children(|_| {});
///         p
///     }
/// }
/// ```
pub struct Case27;

/// An unplaced element without its block: `unplaced`'s block has no empty value (it makes the one widget the element
/// is), so the block is the method's argument and leaving it out is a missing argument. The control: with its block
///
/// ```compile_fail,E0061
/// use crymbleui::{App, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.unplaced();
///     }
/// }
/// ```
///
/// ```
/// use crymbleui::{App, DragData, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         let item = ui.unplaced(|ui| ui.button("Item").action(|_| {}).handle());
///         ui.draggable(Some(DragData::widget(item))).children(|ui| {
///             ui.text("drag");
///         });
///     }
/// }
/// ```
pub struct Case28;

/// A worker thread holds what it was given and its mailbox, nothing else of the app. The control: a worker with a
/// `Send` value moved in, its mailbox cloned into a second thread, posts that write the state
///
/// ```
/// use crymbleui::{App, Mailbox, State, Ui};
/// #[derive(Default)]
/// struct S { n: usize, name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.button("go").action(|s| {
///             let name = s.name.clone();
///             s.spawn(move |mb: Mailbox<S>| {
///                 let other = mb.clone();
///                 std::thread::spawn(move || other.post(|s| s.n += 1)).join().unwrap();
///                 mb.post(move |s| s.n = name.len());
///             });
///         });
///     }
///     fn start(s: &mut State<'_, Self>) {
///         s.spawn(|mb| mb.post(|s| s.n = 1));
///     }
/// }
/// ```
pub struct Case29;

/// A `Handle` moved into a worker: a handle is the GUI thread's (not `Send`)
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         let label = ui.text("a").handle();
///         ui.button("go").action(move |s| {
///             s.spawn(move |_| label.set_text("b"));
///         });
///     }
/// }
/// ```
pub struct Case30;

/// A `Timer` moved into a worker: a timer is the GUI thread's (not `Send`)
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Commands, State, Ui};
/// use std::time::Duration;
/// struct S;
/// impl App for S {
///     fn build(&self, _: &mut Ui<Self>) {}
///     fn start(s: &mut State<'_, Self>) {
///         let t = s.every(Duration::from_secs(1), |_| {});
///         s.spawn(move |_| t.cancel());
///     }
/// }
/// ```
pub struct Case31;

/// The state moved into a worker (`s`, and with it the app's commands): it is borrowed for the action only
///
/// ```compile_fail,E0521
/// use crymbleui::{App, Ui};
/// struct S { n: i32 }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.button("go").action(|s| {
///             s.spawn(move |_| s.n += 1);
///         });
///     }
/// }
/// ```
pub struct Case32;

/// The `Ui` moved into a thread: a build is written on the GUI thread, in `build` only
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         std::thread::scope(|t| {
///             t.spawn(|| ui.text("a"));
///         });
///     }
/// }
/// ```
pub struct Case33;

/// A post that holds what is not `Send` (an `Rc`): a post crosses from the worker to the GUI thread
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Mailbox, Ui};
/// use std::rc::Rc;
/// struct S { n: usize }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.button("go").action(|s| {
///             s.spawn(|mb: Mailbox<S>| {
///                 let shared = Rc::new(5);
///                 mb.post(move |s| s.n = *shared);
///             });
///         });
///     }
/// }
/// ```
pub struct Case34;

/// A worker started inside `build`: `spawn` is a method of the state, which a build does not have (a build runs on
/// every rebuild)
///
/// ```compile_fail,E0599
/// use crymbleui::{App, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, _: &mut Ui<Self>) {
///         self.spawn(|_| {});
///     }
/// }
/// ```
pub struct Case35;

/// A binding of a value of the wrong type: a checkbox binds a `bool`, not an `i32`
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Ui};
/// struct S { n: i32 }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         let n = ui.bind(|s| &mut s.n);
///         ui.checkbox("Count", n);
///     }
/// }
/// ```
pub struct Case36;

/// A lens that does not reach its field through the state: it borrows a local of the build, which the binding would
/// outlive (a lens lives as long as its build's table, and runs at each edit)
///
/// ```compile_fail,E0597
/// use crymbleui::{App, Ui};
/// struct S;
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         let mut name = String::new();
///         let b = ui.bind(|_s| &mut name);
///         ui.text_input().bind(b);
///     }
/// }
/// ```
pub struct Case37;

/// A binding sent to another thread: it is the GUI thread's, as its build is (not `Send`)
///
/// ```compile_fail,E0277
/// use crymbleui::{App, Ui};
/// struct S { name: String }
/// impl App for S {
///     fn build(&self, ui: &mut Ui<Self>) {
///         let b = ui.bind(|s| &mut s.name);
///         std::thread::spawn(move || drop(b));
///     }
/// }
/// ```
pub struct Case38;

/// A binding inside a composite: `Composite::build` is generic over the state, so it names no field of the app's (a
/// composite is placed in any app; its build cannot bind). The control: the same composite showing a value
///
/// ```
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Named { name: String = String::new() } }
/// impl Composite for Named {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.vstack().children(|ui| {
///             ui.text_input().value(&self.name);
///         })
///     }
/// }
/// ```
///
/// ```compile_fail,E0609
/// use crymbleui::{Composite, Placed, Slot};
/// crymbleui::data! { struct Named { name: String = String::new() } }
/// impl Composite for Named {
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.vstack().children(|ui| {
///             let b = ui.bind(|s: &mut S| &mut s.name);
///             ui.text_input().bind(b);
///         })
///     }
/// }
/// ```
pub struct Case39;
