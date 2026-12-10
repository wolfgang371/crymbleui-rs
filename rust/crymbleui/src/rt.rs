//! What the generated code calls: the encoder of a build or a paint list (the stream framing of
//! `host/docs/dump_format.md`), the choice of the overload that covers the setters given (the overload rule's case
//! 1, same file; the host replays plain ops), the action and command-block registration, the call into crymbleui.
//! Not application API.
#![forbid(unsafe_code)]

use crate::app::{CURRENT, Space};
use crate::wire::{Wire, put_len, put_str};
use crate::{Reader, Rows, State, Ui};
use std::rc::Rc;

/// Ends an element's or emitter's arguments (never a setter slot)
pub(crate) const END_ARGS: u8 = 0xFF;
/// Ends an element's children (never an op)
pub(crate) const END_CHILDREN: u16 = 0xFFFF;
const UNPATCHED: u8 = 0xFE;

/// What an overload's block writes after its arguments, always (given or not): nothing (no block, or an action, a
/// slot among the setters), its children (elements until `END_CHILDREN`), or its rows (a `ret:arr:arr:el` block's
/// value: `u32` count, each row a `u32` count and its cells, each an element)
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tail {
    None,
    Children,
    Rows,
}

/// One crymbleui overload of a generated method: its op, the setters it has (bits into `Shape::setters`), the blocks
/// it requires, what its block writes after the arguments, each setter's slot in it
#[doc(hidden)]
pub struct Cover {
    pub(crate) op: u32,
    pub(crate) has: u64,
    pub(crate) needs: u64,
    pub(crate) tail: Tail,
    pub(crate) slots: &'static [u8],
    pub(crate) sig: &'static str,
}

/// A generated method: its Crystal name, its setters (one index space), the overloads it merges
#[doc(hidden)]
pub struct Shape {
    pub(crate) name: &'static str,
    pub(crate) setters: &'static [&'static str],
    pub(crate) covers: &'static [Cover],
}

/// The bytes of one build, paint list or call being written
#[doc(hidden)]
#[derive(Default)]
pub struct Encoder {
    pub(crate) buf: Vec<u8>,
    // The setter slots of the open element whose overload is chosen when its arguments close (merged overloads)
    marks: Vec<(usize, u8)>,
    // The elements opened at the level being written (a block's own: `enter`, `leave`), what counts a row's cells
    opened: u32,
    // The custom widget kinds whose type's name this encoder's app has sent, by kind (host/docs/dump_format.md,
    // "Custom widgets"): an app's builds hand it on, so a name crosses once per app
    pub(crate) named: Vec<bool>,
    // The bindings' places (`crate::binding`), made by the build's first binding placed: none in a build without one,
    // nor in a matrix's cell (which refuses a binding)
    pub(crate) places: Option<Box<crate::binding::Places>>,
}

impl Encoder {
    /// Start an element or emitter: its op (`u16`; patched at the close when the shape merges overloads)
    pub(crate) fn open(&mut self, shape: &Shape) -> usize {
        debug_assert!(
            self.marks.is_empty(),
            "crymbleui: an element opened inside another's arguments"
        );
        let at = self.buf.len();
        self.opened += 1;
        let op = shape.covers[0].op as u16;
        self.buf.extend_from_slice(&op.to_le_bytes());
        at
    }

    /// The slot byte of setter `u`
    pub(crate) fn slot(&mut self, shape: &Shape, u: u8) {
        if let [only] = shape.covers {
            self.buf.push(only.slots[u as usize]);
        } else {
            self.marks.push((self.buf.len(), u));
            self.buf.push(UNPATCHED);
        }
    }

    /// The slot byte of a call's block (its parameter count, as an element's)
    pub(crate) fn slot_raw(&mut self, slot: usize) {
        self.buf.push(u8::try_from(slot).expect("crymbleui: a slot is a u8"));
    }

    pub(crate) fn end_args(&mut self) {
        self.buf.push(END_ARGS)
    }

    pub(crate) fn end_children(&mut self) {
        self.buf.extend_from_slice(&END_CHILDREN.to_le_bytes())
    }

    /// A block's level begins: the count of the elements opened at the level around it, kept for `leave`
    pub(crate) fn enter(&mut self) -> u32 {
        std::mem::take(&mut self.opened)
    }

    /// A block's level ends: the elements opened at it (its children, a row's cells), the level around it back
    pub(crate) fn leave(&mut self, outer: u32) -> u32 {
        std::mem::replace(&mut self.opened, outer)
    }

    /// Room for a `u32` count written once it is known (`patch`)
    pub(crate) fn reserve(&mut self) -> usize {
        let at = self.buf.len();
        self.u32(0);
        at
    }

    pub(crate) fn patch(&mut self, at: usize, v: u32) {
        self.buf[at..at + 4].copy_from_slice(&v.to_le_bytes())
    }

    pub(crate) fn put<T: Wire>(&mut self, v: &T) {
        v.put(&mut self.buf)
    }

    pub(crate) fn str(&mut self, v: &str) {
        put_str(&mut self.buf, v)
    }

    pub(crate) fn f64(&mut self, v: f64) {
        v.put(&mut self.buf)
    }

    pub(crate) fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes())
    }

    /// A nilable's tag: 0 nil, 1 a value follows
    pub(crate) fn tag(&mut self, t: u8) {
        self.buf.push(t)
    }

    /// Whether this encoder's app has sent custom widget kind `kind`'s name before; from now on it has
    #[inline]
    pub(crate) fn name_sent(&mut self, kind: u32) -> bool {
        let k = kind as usize;
        if let Some(sent) = self.named.get_mut(k) {
            if *sent {
                return true;
            }
            *sent = true;
        } else {
            self.named.resize(k + 1, false);
            self.named[k] = true;
        }
        false
    }

    /// A call's arguments: room for most of them at once (a value method's receiver and argument, a short string)
    pub(crate) fn call() -> Self {
        Self::with(Vec::with_capacity(64))
    }

    /// An encoder writing into `buf` (a build reuses the last one's)
    pub(crate) fn with(buf: Vec<u8>) -> Self {
        Encoder {
            buf,
            marks: Vec::new(),
            opened: 0,
            named: Vec::new(),
            places: None,
        }
    }

    /// `Array(String)`: `u32` count, then each string
    pub(crate) fn strs<T: AsRef<str>>(&mut self, v: &[T]) {
        put_len(&mut self.buf, v.len());
        for s in v {
            put_str(&mut self.buf, s.as_ref())
        }
    }

    /// `Array(T)`: `u32` count, then each item
    pub(crate) fn slice<T: Wire>(&mut self, v: &[T]) {
        put_len(&mut self.buf, v.len());
        for x in v {
            x.put(&mut self.buf)
        }
    }
}

/// End an element's arguments: the overload that covers the setters given (the overload rule's case 1: it has every
/// setter given, and every block it requires is given), its op and slots written. None covers (`ui.button("x")` without
/// its `.action`, `.action` with `.on_event`): a panic in `build`, the app's failure like any other.
pub(crate) fn close_args(e: &mut Encoder, shape: &'static Shape, at: usize, given: u64) -> &'static Cover {
    close_with(e, shape, at, given, false)
}

// `close_args`, the handle slot written before the end when `handle`
fn close_with(e: &mut Encoder, shape: &'static Shape, at: usize, given: u64, handle: bool) -> &'static Cover {
    let Some(c) = shape
        .covers
        .iter()
        .find(|c| given & !c.has == 0 && c.needs & !given == 0)
    else {
        e.marks.clear();
        panic!("{}", refusal(shape, given));
    };
    if shape.covers.len() > 1 {
        e.buf[at..at + 2].copy_from_slice(&(c.op as u16).to_le_bytes());
        for (pos, u) in e.marks.drain(..) {
            e.buf[pos] = c.slots[u as usize];
        }
    }
    if handle {
        e.buf.push(crate::handle::HANDLE);
    }
    e.end_args();
    c
}

/// `.handle()`: the element closed with the handle slot, its place in the build's table (an element with a children
/// or rows block has no `.handle()`)
pub(crate) fn close_handle<C>(
    e: &mut Encoder,
    shape: &'static Shape,
    at: usize,
    given: u64,
    again: bool,
) -> crate::Handle<C> {
    if again {
        // its user data wrote the handle slot and took its place: the build's last
        close_args(e, shape, at, given);
        return crate::handle::last_made();
    }
    let h = crate::handle::made();
    close_with(e, shape, at, given, true);
    h
}

/// `.user_data(pairs)`: the first time, the handle slot among the element's setters and the build's next place, then
/// the pairs kept under that place (given again: replaced). In `build` only
pub(crate) fn user_data<S>(ui: &mut Ui<S>, again: bool, pairs: &[(impl AsRef<str>, impl AsRef<str>)]) {
    if !crate::handle::in_build() {
        panic!(
            "crymbleui: `.user_data` is given in `build`: its element becomes a handle of the build, and a matrix's \
             cell is written when crymbleui asks, outside the build"
        )
    }
    let pairs: Box<[(String, String)]> = pairs
        .iter()
        .map(|(k, v)| (k.as_ref().to_owned(), v.as_ref().to_owned()))
        .collect();
    if again {
        if let Some(last) = ui.user_data.last_mut() {
            last.1 = pairs;
        }
        return;
    }
    let place = crate::handle::made::<()>().index;
    ui.enc.buf.push(crate::handle::HANDLE);
    ui.user_data.push((place, pairs));
}

/// End an element whose block was not given: its arguments, and its block's value empty when its overload writes one
/// always (no children, no rows: `ui.vstack()` is an empty stack, `ui.recursive_grid()` an empty grid)
pub(crate) fn close(e: &mut Encoder, shape: &'static Shape, at: usize, given: u64) {
    match close_args(e, shape, at, given).tail {
        Tail::Children => e.end_children(),
        Tail::Rows => e.u32(0),
        Tail::None => {}
    }
}

/// A build's element builder dropped before its element closed: closed now (`close`) - or, while a panic unwinds
/// through it (out of its block, an argument, its close), left open (`left_open`)
pub(crate) fn drop_open<S>(ui: &mut Ui<S>, shape: &'static Shape, at: usize, given: u64) {
    if std::thread::panicking() {
        left_open(ui, shape.name)
    } else {
        close(&mut ui.enc, shape, at, given)
    }
}

/// A panic unwinds out of element `name` (or composite `name`) of the build `ui` writes, which it began and did not
/// end: the build fails once it returns (`Ui::failed`), naming the innermost such element and the composite it is in -
/// also when the app catches the panic, as the element's bytes are incomplete. Crystal keeps an element whose block
/// raised, with what it wrote before; a build here is sent whole or not at all
#[cold]
pub(crate) fn left_open<S>(ui: &mut Ui<S>, name: &str) {
    if ui.failed.is_none() {
        let inside = ui
            .composing
            .map(|c| format!(", in the composite `{c}`"))
            .unwrap_or_default();
        ui.failed = Some(format!(
            "crymbleui: a panic left an element open: `{name}`{inside}; the app caught it, but a build cannot take back \
             an element it began, so the build fails"
        ));
    }
}

/// The extent of element `name`'s block (or of a composite's build): noted as left open when a panic unwinds out of it
pub(crate) struct Open<'u, S> {
    pub(crate) ui: &'u mut Ui<S>,
    pub(crate) name: &'static str,
}

impl<S> Drop for Open<'_, S> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            left_open(self.ui, self.name)
        }
    }
}

/// The one element of a `ret:el` block, written by `f` after its element's arguments closed (`unplaced`, whose block is
/// its argument: it has no empty value), and what `f` answers; a block that writes another count of elements panics
/// (the host would read the first as the block's value and place the others where the element stands), and so does
/// one in a matrix's cell (the host refuses it there)
pub(crate) fn element<S, R>(ui: &mut Ui<S>, shape: &'static Shape, f: impl FnOnce(&mut Ui<S>) -> R) -> R {
    let open = Open { ui, name: shape.name };
    if !crate::handle::in_build() {
        panic!(
            "crymbleui: `{}` is made in `build`: its widget lives as long as a build, and a matrix's cell is written \
             when crymbleui asks, outside the build",
            shape.name
        )
    }
    let outer = open.ui.enc.enter();
    let r = f(open.ui);
    let n = open.ui.enc.leave(outer);
    if n != 1 {
        panic!(
            "crymbleui: `{}`'s block makes one widget: it wrote {n} elements",
            shape.name
        )
    }
    r
}

fn refusal(shape: &Shape, given: u64) -> String {
    let names = |bits: u64| -> Vec<String> {
        (0..shape.setters.len())
            .filter(|u| bits & (1 << u) != 0)
            .map(|u| format!(".{}", shape.setters[u]))
            .collect()
    };
    if let [only] = shape.covers {
        let missing = names(only.needs & !given).join(" and ");
        return format!(
            "crymbleui: `{}` needs {missing}: crymbleui's `{}` requires its block",
            shape.name, only.sig
        );
    }
    let given = names(given);
    let sigs: Vec<&str> = shape.covers.iter().map(|c| c.sig).collect();
    format!(
        "crymbleui: no overload of `{}` takes {}{}; crymbleui has {}",
        shape.name,
        if given.is_empty() {
            "no setter".to_string()
        } else {
            given.join(" with ")
        },
        if given.len() > 1 { " together" } else { "" },
        sigs.join(" and ")
    )
}

/// The rows of a `ret:arr:arr:el` block, written by `f` after its element's arguments closed: their count, then each
/// row (`Rows::row`)
pub(crate) fn rows<S>(ui: &mut Ui<S>, f: impl FnOnce(&mut Rows<'_, S>)) {
    let at = ui.enc.reserve();
    let mut g = Rows { ui, count: 0 };
    f(&mut g);
    let n = g.count;
    g.ui.enc.patch(at, n);
}

/// Register an action of this build: its slot (index into the build's table)
pub(crate) fn action<S: 'static>(ui: &mut Ui<S>, f: impl FnMut(&mut State<'_, S>, &mut Reader<'_>) + 'static) -> u32 {
    let slot = u32::try_from(ui.actions.len())
        .ok()
        .filter(|s| s & (crate::app::PERSISTENT | crate::grid::CELL) == 0);
    let slot = slot.expect("crymbleui: more than 2^30 actions in one build");
    ui.actions.push(Box::new(f));
    slot
}

/// Register a function of this build (`summary:`): its slot (index into the build's answer table)
pub(crate) fn answer_fn<S>(ui: &mut Ui<S>, f: impl Fn(&mut Reader<'_>, &mut Vec<u8>) + 'static) -> u32 {
    let slot = function_slot(ui.answers.len());
    ui.answers.push(Box::new(f));
    slot
}

/// The slot of the function at place `n` of a build's answer table: never one of the reserved slots, at which the
/// host asks the window's background and a matrix's spans
pub(crate) fn function_slot(n: usize) -> u32 {
    let slot = u32::try_from(n).ok().filter(|&s| s < crate::app::ADAPTER);
    slot.expect(
        "crymbleui: a function slot collides with the reserved ones (0xFFFF_FFFD to 0xFFFF_FFFF): at most 2^32 - 3 \
         functions in one build",
    )
}

/// Register statement `name`'s block (a hook: `on_closed`) with the running app: a slot in the hook space, kept until
/// the host tells it left. In `build` only (a matrix's cell is made outside it), and not inside a composite (a crymbleui
/// container class has no `on_closed`: the host refuses it there with the same words)
pub(crate) fn hook<S: 'static>(
    ui: &Ui<S>,
    name: &str,
    f: impl FnMut(&mut State<'_, S>, &mut Reader<'_>) + 'static,
) -> u32 {
    if ui.composing.is_some() {
        panic!(
            "crymbleui: a statement ({name}) inside a composite: crymbleui's composite (a container class's `build`) has no {name}; write it in the app's build"
        )
    }
    if CURRENT.with(|c| c.borrow().is_none()) {
        panic!("crymbleui: a statement (`{name}`) is written in `build` only, not in a matrix's cell")
    }
    space::<S, _>(|t, _| t.add_hook(Box::new(f)))
}

// The command space of the running app (its state type `S`): inside its build, an action or a command block
pub(crate) fn space<S: 'static, T>(f: impl FnOnce(&crate::app::Timers<S>, &Rc<dyn Space>) -> T) -> T {
    if crate::app::ANSWERING.get() {
        panic!(
            "crymbleui: a command with a block (`after`, `every`) inside a function argument (`summary:`): a function answers a value while crymbleui lays out, and keeps nothing"
        )
    }
    let space = CURRENT.with(|c| c.borrow().clone());
    let Some(space) = space else {
        if !crate::boundary::on_gui_thread() {
            panic!(
                "crymbleui: a command with a block runs inside a build, an action or a command block of a running \
                 app, and none runs on this thread (before `run`, or off its GUI thread: a worker hands its work back \
                 through its mailbox)"
            )
        }
        panic!("crymbleui: a command with a block runs inside a build, an action or a command block of a running app")
    };
    let Some(timers) = space.any().downcast_ref::<crate::app::Timers<S>>() else {
        panic!(
            "crymbleui: a command on another app's state (`{}`)",
            std::any::type_name::<S>()
        )
    };
    f(timers, &space)
}

/// Register a command's block that runs once (`after`) with the running app: a slot in the persistent space, freed when
/// it fires
pub(crate) fn command_block<S: 'static>(f: impl FnOnce(&mut State<'_, S>, &mut Reader<'_>) + 'static) -> u32 {
    space::<S, _>(|t, _| t.add(Box::new(f)))
}

/// Register a command's block that repeats (`every`): a slot in the persistent space, freed when its timer is cancelled
pub(crate) fn repeating_block<S: 'static>(f: impl FnMut(&mut State<'_, S>, &mut Reader<'_>) + 'static) -> u32 {
    space::<S, _>(|t, _| t.add_every(Box::new(f)))
}

/// The command `op` (`name`) that started the repeating block of `slot`: the Timer the library answers (its handle)
/// for that block, the running app's
pub(crate) fn timer<S: 'static>(slot: u32, op: u32, name: &str, args: &Encoder) -> crate::Timer {
    let id = crate::boundary::call(op, name, &args.buf, |b| crate::wire::get_u32(&mut Reader::new(b)));
    space::<S, _>(|_, space| crate::Timer::new(id, slot, space))
}

/// A call into crymbleui (the boundary's `call`) of op `op`, `name` in Rust: a query, a value-struct method, a
/// command, its answer read from the library's out-buffer while it is valid (`()`: a call without one); on the GUI
/// thread only
pub(crate) fn call<T: Answer>(op: u32, name: &str, args: &Encoder) -> T {
    crate::boundary::call(op, name, &args.buf, |b| T::read(&mut Reader::new(b)))
}

/// Before a call that writes crymbleui's process-wide state (a Globals def that answers nothing: `Theme::set`): a
/// panic naming it while a build is written. crymbleui replays the build after it returns, so the write would reach
/// the elements written before it (`cpu_monitor`'s theme colour), where in a Crystal build it would not
pub(crate) fn writes_global(name: &str) {
    if crate::handle::writing() {
        panic!(
            "crymbleui: {name} belongs in a callback or in start, not in build: crymbleui replays a build after it \
             returns, so a switch inside it would reach the elements written before it"
        )
    }
}

/// What a call answers: a value by its `Wire`, or nothing
pub(crate) trait Answer {
    fn read(r: &mut Reader<'_>) -> Self;
}

impl<T: Wire> Answer for T {
    fn read(r: &mut Reader<'_>) -> Self {
        T::get(r)
    }
}

impl Answer for () {
    fn read(_: &mut Reader<'_>) {}
}
