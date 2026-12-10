//! The runtime core above the boundary: an app's state, its build into the stream, its action table and command
//! blocks, and the failure path (a panic is kept, the callback fails, the app is poisoned); `run`, the app in a
//! window. The boundary's trampolines call `Runtime::build` and `Runtime::event` under their `catch_unwind`, which
//! keeps a panic here (`keep`); the core's tests call them through the same trampolines (`boundary::fake`).
#![forbid(unsafe_code)]

use crate::binding::{self, BoundLenses};
use crate::boundary::{self, Link};
use crate::grid::{self, CELL, CELLS_LEFT, Lens, Lenses, Shown};
use crate::rt::Encoder;
use crate::{BoxConstraints, Error, Reader, Rect, Size, Wire, custom};
use std::any::Any;
use std::cell::{Cell, Ref, RefCell, RefMut};
use std::panic::resume_unwind;
use std::rc::{Rc, Weak};

/// An app: its state is `Self`; `build` writes its UI and runs on every rebuild (after every action that changes the
/// state, [`State`]).
///
/// ```
/// struct Counter { count: i32 }
/// impl crymbleui::App for Counter {
///     fn build(&self, ui: &mut crymbleui::Ui<Self>) {
///         ui.window("Counter", 200, 100).children(|ui| {
///             ui.text(format!("Count: {}", self.count)).id("count");
///             ui.button("Inc").id("inc").action(|s| s.count += 1);
///         });
///     }
/// }
/// ```
pub trait App: Sized + 'static {
    /// Write the UI of the current state: every element is a generated method of `ui`
    fn build(&self, ui: &mut Ui<Self>);

    /// Runs once when the app starts, before its first frame (crymbleui's `on_start`): where an app asks for its
    /// first timers (`s.after(..)`, the [`Commands`](crate::Commands)). It gets the state as an action does, and the
    /// app rebuilds after it by the same rule: only when it took the state mutably ([`State`]), as a Crystal app
    /// rebuilds after its `on_start` only when a `state` setter ran there.
    ///
    /// ```
    /// use crymbleui::{App, Commands, State, Ui};
    /// use std::time::Duration;
    /// struct Clock { ticks: i32 }
    /// impl App for Clock {
    ///     fn build(&self, ui: &mut Ui<Self>) {
    ///         ui.window("Clock", 200, 80).children(|ui| {
    ///             ui.text(format!("Ticks: {}", self.ticks));
    ///         });
    ///     }
    ///     fn start(s: &mut State<'_, Self>) {
    ///         s.after(Duration::from_secs(1), |s| s.ticks += 1); // a command: no rebuild at the start
    ///     }
    /// }
    /// ```
    fn start(_s: &mut State<'_, Self>) {}

    /// The window's background (crymbleui's `app_background_color`), read every frame, as crymbleui asks a Crystal app:
    /// `None` is crymbleui's own, the theme's `app_background` in a window (white headless). A colour the state holds
    /// shows at the next frame, with no rebuild.
    ///
    /// ```
    /// use crymbleui::{App, Color, Ui};
    /// struct Night { dark: bool }
    /// impl App for Night {
    ///     fn build(&self, ui: &mut Ui<Self>) {
    ///         ui.window("Night", 200, 80).children(|ui| {
    ///             ui.button("Toggle").action(|s| s.dark = !s.dark);
    ///         });
    ///     }
    ///     fn app_background_color(&self) -> Option<Color> {
    ///         self.dark.then(|| Color::new(20, 20, 40))
    ///     }
    /// }
    /// ```
    fn app_background_color(&self) -> Option<crate::Color> {
        None
    }
}

/// The `answer` callback's reserved slot (host/docs/dump_format.md, "The background"): the window's background
pub(crate) const BACKGROUND: u32 = u32::MAX;
/// Its second (host/docs/dump_format.md, "Merged cells"): a tile of a matrix's spans
pub(crate) const SPANS: u32 = u32::MAX - 1;
/// Its third (host/docs/dump_format.md, "The adapter"): a matrix adapter def's answer
pub(crate) const ADAPTER: u32 = u32::MAX - 2;

pub(crate) type Action<S> = Box<dyn FnMut(&mut State<'_, S>, &mut Reader<'_>)>;
type Block<S> = Box<dyn FnOnce(&mut State<'_, S>, &mut Reader<'_>)>;
/// A function a build placed (`summary:`): its arguments read, its answer written
pub(crate) type Answerer = Box<dyn Fn(&mut Reader<'_>, &mut Vec<u8>)>;

/// The state as an action or a command block receives it (`s` in `.action(|s| s.count += 1)`): it reads and writes as
/// the state itself.
///
/// Taking it mutably (a write, a `&mut` borrow of it or of a field, `&mut *s` passed on) marks the state changed, and
/// crymbleui rebuilds after the action only then - after every such use, even one that writes an equal value, as a
/// Crystal app rebuilds after every `state` setter; reading it, and its commands (`s.after(..)`, `s.quit()`), do not.
pub struct State<'a, S> {
    state: &'a mut S,
    changed: bool,
}

impl<S> std::ops::Deref for State<'_, S> {
    type Target = S;
    fn deref(&self) -> &S {
        self.state
    }
}

impl<S> std::ops::DerefMut for State<'_, S> {
    fn deref_mut(&mut self) -> &mut S {
        self.changed = true;
        self.state
    }
}

// Run `f` on the state through a `State`: whether it took the state mutably (the rebuild's answer, 1 or 0)
fn changes<S>(state: &mut S, f: impl FnOnce(&mut State<'_, S>)) -> i32 {
    let mut s = State { state, changed: false };
    f(&mut s);
    i32::from(s.changed)
}

/// One build being written: every element is a generated method (`ui.button("Inc")`), its optional arguments are
/// setters, its block is `.action(..)` or `.children(..)`; an element is written when its builder drops.
pub struct Ui<S> {
    pub(crate) enc: Encoder,
    pub(crate) actions: Vec<Action<S>>,
    pub(crate) grids: Vec<Lens<S>>,
    // the number of the build's first lens (`Lenses`)
    pub(crate) lenses_from: u32,
    pub(crate) answers: Vec<Answerer>,
    // the innermost composite whose build writes now (`compose`): a statement inside one panics
    pub(crate) composing: Option<&'static str>,
    // why the build fails once it returns: a panic that left an element open (`rt::left_open`)
    pub(crate) failed: Option<String>,
    // the elements given user data: their places in the build's handle table, their pairs (`.user_data(..)`)
    pub(crate) user_data: Vec<UserData>,
    // the build's bindings' lenses (`ui.bind`), by the order they were made: made by the build's first `bind` (none in
    // a build without one, nor in a matrix's cell, which refuses a binding)
    pub(crate) bind_lenses: Option<Box<BoundLenses<S>>>,
}

/// An element's user data: its place in its build's handle table, its pairs as given
pub(crate) type UserData = (u32, Box<[(String, String)]>);

impl<S> Ui<S> {
    /// A builder writing into `buf` (cleared), with no actions and no matrices yet; `named`: the custom widget kinds
    /// whose name its app has sent
    pub(crate) fn new(mut buf: Vec<u8>, named: Vec<bool>) -> Self {
        buf.clear();
        let mut enc = Encoder::with(buf);
        enc.named = named;
        Ui {
            enc,
            actions: Vec::new(),
            grids: Vec::new(),
            lenses_from: 0,
            answers: Vec::new(),
            composing: None,
            failed: None,
            user_data: Vec::new(),
            bind_lenses: None,
        }
    }
}

/// The rows of a `recursive_grid` being written (`ui.recursive_grid().rows(|g| ..)`; crymbleui's block that returns
/// `Array(Array(Widget))`): each [`row`](Rows::row) is one row, and each element written at the top of its `ui` one
/// cell, in order - a leaf, a container with its children, a nested `recursive_grid` (whose rows make its row
/// neighbours span). A grid's rows hold every widget its block builds: nothing but a row is written here, so a widget
/// placed in no row (which crymbleui refuses) cannot be written, nor a cell that is not a widget.
///
/// ```
/// struct Pad;
/// impl crymbleui::App for Pad {
///     fn build(&self, ui: &mut crymbleui::Ui<Self>) {
///         ui.window("Pad", 200, 100).children(|ui| {
///             ui.recursive_grid().spacing(5.0).rows(|g| {
///                 g.row(|ui| {
///                     ui.button("A").action(|_| {});
///                     ui.button("B").action(|_| {});
///                 });
///                 g.row(|ui| {
///                     ui.button("C").action(|_| {});
///                     ui.button("D").action(|_| {});
///                 });
///             });
///         });
///     }
/// }
/// ```
pub struct Rows<'u, S> {
    pub(crate) ui: &'u mut Ui<S>,
    pub(crate) count: u32,
}

impl<S> Rows<'_, S> {
    /// One row: its cells, each element `f` writes at the top of `ui`
    pub fn row(&mut self, f: impl FnOnce(&mut Ui<S>)) {
        let at = self.ui.enc.reserve();
        let outer = self.ui.enc.enter();
        f(self.ui);
        let cells = self.ui.enc.leave(outer);
        self.ui.enc.patch(at, cells);
        self.count += 1;
    }
}

/// The slot space of command blocks (bit 31): outside a build's generation, freed when the block fires (`after`) or
/// its timer is cancelled (`every`)
pub(crate) const PERSISTENT: u32 = 1 << 31;
/// The slot of the app's start in it (host/docs/dump_format.md, "The streams"): no command block's
pub(crate) const START: u32 = u32::MAX;
/// The slot space of hooks (bits 31 and 30; host/docs/dump_format.md, "Hooks"): a statement's block, kept as long as
/// crymbleui keeps it, freed when the host tells it left
pub(crate) const HOOK: u32 = PERSISTENT | CELL;
/// The event of the hooks crymbleui no longer holds (its payload: `u32` count, each hook's slot)
pub(crate) const HOOKS_LEFT: u32 = CELL | 2;

/// Values kept under small indices, an index reused once its value is taken: the command blocks of an app, the
/// actions of the cells shown
pub(crate) struct Slab<T> {
    places: Vec<Option<T>>,
    free: Vec<usize>,
}

impl<T> Slab<T> {
    pub(crate) const fn new() -> Self {
        Slab {
            places: Vec::new(),
            free: Vec::new(),
        }
    }

    /// Keep `v`: its index
    pub(crate) fn insert(&mut self, v: T) -> usize {
        if let Some(i) = self.free.pop() {
            self.places[i] = Some(v);
            return i;
        }
        self.places.push(Some(v));
        self.places.len() - 1
    }

    pub(crate) fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        self.places.get_mut(i).and_then(Option::as_mut)
    }

    /// The value at `i`, its index free again (None: nothing kept there)
    pub(crate) fn take(&mut self, i: usize) -> Option<T> {
        let v = self.places.get_mut(i).and_then(Option::take);
        self.free.extend(v.is_some().then_some(i));
        v
    }

    /// The values kept
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.places.len() - self.free.len()
    }
}

/// A repeating timer (crymbleui's `Timer`, as [`every`](crate::Commands::every) answers it): it runs its block every
/// interval until [`cancel`](Timer::cancel) stops it. Dropping it stops nothing (a Crystal `Timer` dropped does not
/// either); a timer that is never cancelled runs as long as the app. It belongs to the app that started it, as a
/// Crystal `Timer` to its scheduler: cancelled in another app's callback, or once its app ended or while it ends (its
/// state dropping, so a guard whose `Drop` cancels it is fine), it stops nothing; its own live app's `Timer` cancelled
/// where none of that app's callbacks runs (a test between its acts) panics, as it can stop nothing there. A GUI-thread
/// handle: not `Send`.
///
/// ```
/// use crymbleui::{App, Commands, State, Timer, Ui};
/// use std::time::Duration;
/// #[derive(Default)]
/// struct Blink { on: bool, timer: Option<Timer> }
/// impl App for Blink {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.window("Blink", 200, 80).children(|ui| {
///             ui.text(if self.on { "on" } else { "off" });
///             ui.button("Stop").action(|s| {
///                 if let Some(t) = s.timer.take() {
///                     t.cancel();
///                 }
///             });
///         });
///     }
///     fn start(s: &mut State<'_, Self>) {
///         s.timer = Some(s.every(Duration::from_millis(400), |s| s.on = !s.on));
///     }
/// }
/// ```
#[derive(Debug)]
pub struct Timer {
    /// the handle the library's app keeps it under (what crosses: the `timer` kind)
    pub(crate) id: u32,
    /// the slot of its block in the app's command space
    pub(crate) slot: u32,
    /// that command space: the app's (a `Weak` keeps its allocation, so no later app's space has its address)
    space: Weak<dyn Space>,
}

impl Timer {
    /// The timer `id` of the block in `slot` of `space`
    pub(crate) fn new(id: u32, slot: u32, space: &Rc<dyn Space>) -> Self {
        Timer {
            id,
            slot,
            space: Rc::downgrade(space),
        }
    }

    /// Stop the timer: its block runs no more (crymbleui's `Timer#cancel`), and the block is dropped - once it has
    /// returned, when it cancels its own timer; when crymbleui can still run it (a timer cancelled inside another
    /// command block that is due in the same pass, which crymbleui then still runs), after that pass. Inside a build,
    /// an action or a command block of its app; a timer of another app, or of one that ended or is ending, changes
    /// nothing anywhere; a live app's timer cancelled where no callback runs panics - except while a panic unwinds
    /// (a guard the failing test holds), where it stops nothing, so that panic is the one reported.
    pub fn cancel(self) {
        if let Some(space) = self.own_space() {
            self.call_cancel();
            space.cancel(&self);
        }
    }

    /// The command space of the app whose callback runs, when that app started this timer (None: its app ended or is
    /// ending, another app's callback runs, or no callback runs while a panic unwinds); a panic when its app lives and
    /// no callback runs
    pub(crate) fn own_space(&self) -> Option<Rc<dyn Space>> {
        let mine = self.space.upgrade()?;
        let Some(space) = CURRENT.with(|c| c.borrow().clone()) else {
            if std::thread::panicking() {
                return None;
            }
            panic!("crymbleui: Timer::cancel runs inside a build, an action or a command block (none runs)")
        };
        Rc::ptr_eq(&space, &mine).then_some(space)
    }
}

// A command's block as the app keeps it: one that runs once, or a repeating one - out of its place while it runs
// (`None`), whether its timer was cancelled. A Timer names its block by its slot alone: the slot stays the block's
// while the Timer lives (only its cancel, which consumes it, frees the slot), and the Timer is of this space
// (`Timer::own_space`)
enum Kept<S> {
    Once(Block<S>),
    Every { f: Option<Action<S>>, cancelled: bool },
}

/// The command blocks of one app (`after`, `every`), kept across builds. A block runs with `running` set: a timer
/// cancelled then may still be run by crymbleui in that pass (it takes the due timers off its queue before it runs
/// any), so its block is kept until the next callback that is no command block (`late`)
pub(crate) struct Timers<S> {
    kept: RefCell<Slab<Kept<S>>>,
    running: Cell<bool>,
    late: RefCell<Vec<usize>>,
    hooks: RefCell<Slab<Hook<S>>>,
    // the user data of the build that set it last (its generation): a handle of that build reads it while it is live
    user_data: RefCell<(u32, Vec<UserData>)>,
    // the app's mailbox while one lives off the GUI thread (`State::spawn`): its queue and its tick's timer
    pub(crate) mail: RefCell<Option<crate::mailbox::Mail<S>>>,
    // the mailbox's tick that just ran found nothing queued: its event answers 2, none of the app's code ran (the host
    // keeps its matrices' span memos)
    pub(crate) idle_tick: Cell<bool>,
}

// A statement's block as the app keeps it: in its place, or out of it while it runs - and whether the host told it
// left meanwhile (it is dropped once it returns)
enum Hook<S> {
    Kept(Action<S>),
    Running { left: bool },
}

impl<S: 'static> Timers<S> {
    pub(crate) fn new() -> Self {
        Timers {
            kept: RefCell::new(Slab::new()),
            running: Cell::new(false),
            late: RefCell::new(Vec::new()),
            hooks: RefCell::new(Slab::new()),
            user_data: RefCell::new((0, Vec::new())),
            mail: RefCell::new(None),
            idle_tick: Cell::new(false),
        }
    }

    /// The user data of build `generation`, replacing the last's (a handle of an older build reads none)
    pub(crate) fn set_user_data(&self, generation: u32, table: Vec<UserData>) {
        let old = std::mem::replace(&mut *self.user_data.borrow_mut(), (generation, table));
        drop(old);
    }

    /// A statement's block (a hook): its slot, until the host tells it left
    pub(crate) fn add_hook(&self, f: Action<S>) -> u32 {
        let i = self.hooks.borrow_mut().insert(Hook::Kept(f));
        hook_slot(i)
    }

    /// Fire the hook of `slot` on `state` straight into the hook space (a test's way to fire one while it runs)
    #[cfg(test)]
    pub(crate) fn fire_hook_on(&self, slot: u32, state: &mut S) {
        changes(state, |s| self.fire_hook(slot, s, &mut Reader::new(&[])));
    }

    /// Run the hook of `slot` with the state, out of its place while it runs: told left meanwhile (`hooks_left`), it
    /// is dropped once it returns
    fn fire_hook(&self, slot: u32, s: &mut State<'_, S>, r: &mut Reader<'_>) {
        let i = (slot & !HOOK) as usize;
        let mut f = {
            let mut hooks = self.hooks.borrow_mut();
            match hooks.get_mut(i) {
                Some(h @ Hook::Kept(_)) => match std::mem::replace(h, Hook::Running { left: false }) {
                    Hook::Kept(f) => f,
                    Hook::Running { .. } => unreachable!(),
                },
                Some(Hook::Running { .. }) => panic!("crymbleui: hook {i} fired while it runs"),
                None => panic!("crymbleui: hook {i} fired, but it is not kept (it left before)"),
            }
        };
        // back in its place, or dropped, also when it panics
        let mut back = HookBack {
            hooks: &self.hooks,
            i,
            f: None,
        };
        f(s, r);
        back.f = Some(f);
    }

    /// The host told these hooks left (`HOOKS_LEFT`'s payload): each dropped, a running one once it returns
    pub(crate) fn hooks_left(&self, r: &mut Reader<'_>) {
        let n = crate::wire::get_len(r);
        for _ in 0..n {
            let slot = crate::wire::get_u32(r);
            assert!(
                slot & HOOK == HOOK,
                "crymbleui: {slot:#x} left, which is no hook's slot"
            );
            let i = (slot & !HOOK) as usize;
            let mut hooks = self.hooks.borrow_mut();
            match hooks.get_mut(i) {
                Some(Hook::Running { left }) => *left = true,
                Some(Hook::Kept(_)) => {
                    let gone = hooks.take(i);
                    drop(hooks);
                    drop(gone);
                }
                None => panic!("crymbleui: hook {i} left, but it is not kept"),
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn hooks(&self) -> usize {
        self.hooks.borrow().len()
    }

    fn keep(&self, k: Kept<S>) -> u32 {
        let i = self.kept.borrow_mut().insert(k);
        u32::try_from(i)
            .ok()
            .filter(|i| i & HOOK == 0)
            .expect("crymbleui: 2^30 command blocks")
            | PERSISTENT
    }

    /// A block that runs once: its slot
    pub(crate) fn add(&self, f: Block<S>) -> u32 {
        self.keep(Kept::Once(f))
    }

    /// A repeating block: its slot, until its timer is cancelled
    pub(crate) fn add_every(&self, f: Action<S>) -> u32 {
        self.keep(Kept::Every {
            f: Some(f),
            cancelled: false,
        })
    }

    /// `t` was cancelled: its block is dropped now, or - inside a command block, where crymbleui may still run it in
    /// this pass - after it ran there, else at the next callback that is no command block; a running block (one that
    /// cancels its own timer) once it returns. A timer of no block kept here (another app's) frees nothing
    pub(crate) fn cancel(&self, t: &Timer) {
        let i = (t.slot & !PERSISTENT) as usize;
        let mut kept = self.kept.borrow_mut();
        let Some(Kept::Every { cancelled, .. }) = kept.get_mut(i) else {
            return;
        };
        *cancelled = true;
        if self.running.get() {
            self.late.borrow_mut().push(i);
        } else {
            let gone = kept.take(i);
            drop(kept);
            drop(gone);
        }
    }

    /// Drop the blocks of timers cancelled inside a command block: no pass of crymbleui runs now
    pub(crate) fn release_late(&self) {
        let late = std::mem::take(&mut *self.late.borrow_mut());
        for i in late {
            let gone = self.kept.borrow_mut().take(i);
            drop(gone);
        }
    }

    /// Run the block of `slot` with the state: a block that runs once is freed first, a repeating one is out of its
    /// place while it runs and back after (a cancel inside it cannot drop it)
    fn fire(&self, slot: u32, s: &mut State<'_, S>, r: &mut Reader<'_>) {
        let i = (slot & !PERSISTENT) as usize;
        let taken = match self.kept.borrow_mut().get_mut(i) {
            Some(Kept::Every { f, .. }) => Err(f.take()),
            Some(Kept::Once(_)) => Ok(()),
            None => panic!("crymbleui: command block {i} fired, but it is not pending (it fired before)"),
        };
        let _running = Running::set(&self.running);
        match taken {
            Ok(()) => {
                let Some(Kept::Once(f)) = self.kept.borrow_mut().take(i) else {
                    unreachable!()
                };
                f(s, r)
            }
            Err(None) => panic!("crymbleui: repeating block {i} fired while it runs"),
            Err(Some(mut f)) => {
                f(s, r);
                // a cancelled timer's block has run for the last time (crymbleui runs a due timer once a pass and
                // reschedules no cancelled one): dropped now, also when it cancelled itself; else back in its place
                let mut kept = self.kept.borrow_mut();
                match kept.get_mut(i) {
                    Some(Kept::Every { cancelled: true, .. }) => {
                        let gone = kept.take(i);
                        drop(kept);
                        self.late.borrow_mut().retain(|&j| j != i);
                        drop(gone);
                        drop(f);
                    }
                    Some(Kept::Every { f: place, .. }) => *place = Some(f),
                    _ => unreachable!("a running block's place is kept"),
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn pending(&self) -> usize {
        self.kept.borrow().len()
    }
}

/// The command space of the app whose callback runs now, as `Timer::cancel` reaches it (it knows no state type)
pub(crate) trait Space {
    fn cancel(&self, t: &Timer);
    fn any(&self) -> &dyn Any;
    /// The value of `key` in the user data of the element at `index` of build `generation`: the last pair of the key
    fn user_data(&self, generation: u32, index: u32, key: &str) -> Option<String>;
}

impl<S: 'static> Space for Timers<S> {
    fn cancel(&self, t: &Timer) {
        Timers::cancel(self, t)
    }
    fn user_data(&self, generation: u32, index: u32, key: &str) -> Option<String> {
        let kept = self.user_data.borrow();
        if kept.0 != generation {
            return None;
        }
        let i = kept.1.binary_search_by_key(&index, |e| e.0).ok()?;
        kept.1[i].1.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }
    fn any(&self) -> &dyn Any {
        self
    }
}

/// The slot of the hook kept at `i`: the hook space's (bits 31 and 30), below the app's start
pub(crate) fn hook_slot(i: usize) -> u32 {
    u32::try_from(i)
        .ok()
        .filter(|i| i & HOOK == 0 && i | HOOK != START)
        .expect("crymbleui: 2^30 hooks")
        | HOOK
}

// A running hook's way back: into its place when it returns (its `f` set), dropped when it was told left meanwhile;
// when it panics (`f` unset) its place is freed - the app is poisoned and runs nothing more
struct HookBack<'a, S> {
    hooks: &'a RefCell<Slab<Hook<S>>>,
    i: usize,
    f: Option<Action<S>>,
}

impl<S> Drop for HookBack<'_, S> {
    fn drop(&mut self) {
        let mut hooks = self.hooks.borrow_mut();
        let stays = matches!(hooks.get_mut(self.i), Some(Hook::Running { left: false }));
        match (stays, self.f.take()) {
            (true, Some(f)) => {
                if let Some(place) = hooks.get_mut(self.i) {
                    *place = Hook::Kept(f);
                }
            }
            (_, f) => {
                let gone = hooks.take(self.i);
                drop(hooks);
                drop(gone);
                drop(f);
            }
        }
    }
}

// Marks a command block running for its extent, also when it panics
struct Running<'a>(&'a Cell<bool>);

impl<'a> Running<'a> {
    fn set(c: &'a Cell<bool>) -> Self {
        c.set(true);
        Running(c)
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

thread_local! {
    // The command blocks of the app whose build, action or command block runs now (a `Timers<S>`), for the commands
    // with a block and `Timer::cancel`
    pub(crate) static CURRENT: RefCell<Option<Rc<dyn Space>>> = const { RefCell::new(None) };
}

thread_local! {
    // Whether a function argument answers now (`summary:`): a command with a block inside it is refused by name
    pub(crate) static ANSWERING: Cell<bool> = const { Cell::new(false) };
}

// Marks a function answering for its extent, also when it panics
struct Answering(bool);

impl Answering {
    fn enter() -> Self {
        Answering(ANSWERING.replace(true))
    }
}

impl Drop for Answering {
    fn drop(&mut self) {
        ANSWERING.set(self.0);
    }
}

// Sets CURRENT for the extent of one event, restoring the outer value even when the action panics
struct Current(Option<Rc<dyn Space>>);

impl Current {
    fn set(t: Rc<dyn Space>) -> Self {
        Current(CURRENT.with(|c| c.replace(Some(t))))
    }
}

impl Drop for Current {
    fn drop(&mut self) {
        let outer = self.0.take();
        CURRENT.with(|c| *c.borrow_mut() = outer);
    }
}

/// One running app above the boundary: its state, the last build's bytes, actions and matrices' lenses, the actions of
/// the matrices' cells shown, its command blocks, the last paint list of its custom widgets and the last answer of its
/// matrices, its failure. Every callback
/// body runs in `unpoisoned`.
pub(crate) struct Runtime<A: App> {
    // before `state`: fields drop in order, so the state drops once its app's space is gone (a Timer it cancels then
    // stops nothing)
    timers: Rc<Timers<A>>,
    state: RefCell<A>,
    actions: RefCell<Vec<Action<A>>>,
    grids: RefCell<Lenses<A>>,
    answers: RefCell<Vec<Answerer>>,
    // whether the live build placed a function (`answers` holds some)
    functions: Cell<bool>,
    // whether the last build gave user data (its timers hold a table)
    user_data: Cell<bool>,
    // the live build's bindings: its lenses, and their order of placement (a bound write's place is its index)
    binds: RefCell<(BoundLenses<A>, binding::Placed)>,
    answered: RefCell<Vec<u8>>,
    shown: RefCell<Shown<A>>,
    // its id in the process (its handles carry it), and the builds written so far: the generation of the next is one
    // more (the host counts the builds that went live; a build it refuses poisons the app, so the two agree)
    id: u32,
    generation: Cell<u32>,
    // the last build's bytes, and the custom widget kinds whose name its builds and cells have sent (each build's and
    // cell's encoder hands it on): kept together, one take and one put a build
    out: RefCell<(Vec<u8>, Vec<bool>)>,
    painted: RefCell<Vec<u8>>,
    cell: RefCell<Vec<u8>>,
    failure: Cell<Option<Box<dyn Any + Send>>>,
    poisoned: Cell<bool>,
}

impl<A: App> Runtime<A> {
    pub(crate) fn new(state: A) -> Self {
        Runtime {
            timers: Rc::new(Timers::new()),
            state: RefCell::new(state),
            actions: RefCell::new(Vec::new()),
            grids: RefCell::new(Lenses::new()),
            answers: RefCell::new(Vec::new()),
            functions: Cell::new(false),
            user_data: Cell::new(false),
            binds: RefCell::new((Vec::new(), Vec::new())),
            answered: RefCell::new(Vec::new()),
            shown: RefCell::new(Shown::new()),
            id: crate::handle::new_app(),
            generation: Cell::new(0),
            out: RefCell::new((Vec::new(), Vec::new())),
            painted: RefCell::new(Vec::new()),
            cell: RefCell::new(Vec::new()),
            failure: Cell::new(None),
            poisoned: Cell::new(false),
        }
    }

    // A callback's body, unless the app is poisoned: then it runs nothing more (-1 at once); this app's handles reach
    // crymbleui while it runs. Its panic unwinds to the trampoline's `catch_unwind`, which keeps it here
    fn unpoisoned(&self, f: impl FnOnce() -> i32) -> i32 {
        if self.poisoned.get() {
            return -1;
        }
        let _running = crate::handle::Running::enter(self.id);
        f()
    }

    /// A callback's panic: kept for the caller once the host has returned (the first only), the app poisoned
    pub(crate) fn keep(&self, p: Box<dyn Any + Send>) {
        self.poisoned.set(true);
        let first = self.failure.take().unwrap_or(p);
        self.failure.set(Some(first));
    }

    /// The `build` callback: the state's UI into the stream (`output`), its actions replacing the last build's (and
    /// its cells' actions); after its root, the writes through its handles
    pub(crate) fn build(&self) -> i32 {
        self.unpoisoned(|| {
            let _current = Current::set(self.timers.clone());
            self.timers.release_late();
            let generation = self.generation.get() + 1;
            self.generation.set(generation);
            let _writing = crate::handle::Writing::start(generation);
            let (buf, named) = std::mem::take(&mut *self.out.borrow_mut());
            let mut ui = Ui::new(buf, named);
            ui.lenses_from = self.grids.borrow().next();
            self.state.borrow().build(&mut ui);
            if let Some(why) = ui.failed {
                panic!("{why}")
            }
            binding::none_refused();
            let lenses = ui.bind_lenses.take().map_or_else(Vec::new, |l| *l);
            let placed = ui.enc.places.take().map_or_else(Vec::new, |p| p.placed);
            if !placed.is_empty() {
                binding::values(&lenses, &placed, &mut self.state.borrow_mut(), &mut ui.enc);
            }
            crate::handle::flush(&mut ui.enc.buf);
            if lenses.capacity() == 0 && placed.capacity() == 0 && self.binds.borrow().0.capacity() == 0 {
                // no binding in this build nor in the last: the empty tables, never allocated, hold nothing to drop
                std::mem::forget(lenses);
                std::mem::forget(placed);
            } else {
                *self.binds.borrow_mut() = (lenses, placed);
            }
            *self.actions.borrow_mut() = ui.actions;
            self.grids.borrow_mut().went_live(ui.lenses_from, ui.grids);
            if ui.answers.capacity() == 0 && !self.functions.get() {
                // no function in this build nor in the last: nothing to replace, and the empty table, never
                // allocated, holds nothing to drop
                std::mem::forget(ui.answers);
            } else {
                self.functions.set(!ui.answers.is_empty());
                *self.answers.borrow_mut() = ui.answers;
            }
            if ui.user_data.capacity() == 0 && !self.user_data.get() {
                // no user data in this build nor in the last: nothing to replace, and the empty table, never
                // allocated, holds nothing to drop
                std::mem::forget(ui.user_data);
            } else {
                self.user_data.set(!ui.user_data.is_empty());
                self.timers.set_user_data(generation, ui.user_data);
            }
            *self.shown.borrow_mut() = Shown::new();
            *self.out.borrow_mut() = (ui.enc.buf, ui.enc.named);
            0
        })
    }

    /// The last build's bytes (valid until the next build, as the boundary's out-buffers are)
    pub(crate) fn output(&self) -> Ref<'_, [u8]> {
        Ref::map(self.out.borrow(), |b| b.0.as_slice())
    }

    /// The `event` callback: the action of `slot` of the last build, a shown cell's action, or a command block (bit
    /// 31), run with the state (a [`State`]) and the payload, or the app's start; 1 (rebuild) when it took the state
    /// mutably, else 0 - or 2 for a mailbox tick that found nothing queued (none of the app's code ran); cells that
    /// left free their actions (0). A slot the last build did not register, a cell no
    /// shown cell's id names, or a block that already fired, is a failure (the host refuses an older build's
    /// actions before they reach Rust: `Host#fire`)
    pub(crate) fn event(&self, slot: u32, payload: &[u8]) -> i32 {
        self.unpoisoned(|| {
            let _current = Current::set(self.timers.clone());
            if slot & PERSISTENT == 0 || slot == START {
                self.timers.release_late();
            }
            let mut r = Reader::new(payload);
            if slot & binding::BOUND_MASK == binding::BOUND {
                // a bound widget's edit: into the field, no rebuild (the widget shows it). The state is held only by
                // the app's own code, which wrote through the widget's handle: refused (`binding::refused` names it)
                let Ok(mut state) = self.state.try_borrow_mut() else {
                    binding::refuse();
                    return 0;
                };
                let binds = self.binds.borrow();
                binding::write(&binds.0, &binds.1, slot & !binding::BOUND_MASK, &mut state, &mut r);
                return 0;
            }
            let rc = self.event_with_state(slot, &mut r);
            binding::none_refused();
            rc
        })
    }

    fn event_with_state(&self, slot: u32, r: &mut Reader<'_>) -> i32 {
        let mut state = self.state.borrow_mut();
        if slot == START {
            changes(&mut *state, A::start)
        } else if slot == CELL {
            // a shown cell's action: the id its answer carried, the action's place in it (dump_format.md, "Matrices")
            let (id, k) = cell_head(r);
            let mut shown = self.shown.borrow_mut();
            let f = shown.action(id, k);
            changes(&mut *state, |s| f(s, r))
        } else if slot == CELLS_LEFT {
            self.shown.borrow_mut().left(r);
            0
        } else if slot == HOOKS_LEFT {
            self.timers.hooks_left(r);
            0
        } else if slot & HOOK == HOOK {
            changes(&mut *state, |s| self.timers.fire_hook(slot, s, r))
        } else if slot & PERSISTENT != 0 {
            let rc = changes(&mut *state, |s| self.timers.fire(slot, s, r));
            // a mailbox tick that ran no post ran none of the app's code (dump_format.md, "The C ABI")
            if self.timers.idle_tick.take() { 2 } else { rc }
        } else {
            let mut actions = self.actions.borrow_mut();
            let n = actions.len();
            let Some(f) = actions.get_mut(slot as usize) else {
                panic!("crymbleui: action {slot} is not of the current build (it has {n})")
            };
            changes(&mut *state, |s| f(s, r))
        }
    }

    // The grid of lens `lens` (the live build's, or the one's before it) in `state`
    fn grid_of<'s>(&self, state: &'s A, lens: u32) -> &'s dyn grid::Grid<A> {
        self.grids.borrow().get(lens)(state)
    }

    /// The `grid` callback: the structure (`row` < 0) or the cell at `row`, `col` of the matrix of
    /// lens `lens`, the live build's or the one's before it (valid until the next grid answer, as the boundary's
    /// out-buffers are)
    pub(crate) fn grid(&self, lens: u32, row: i32, col: i32) -> Option<Ref<'_, [u8]>> {
        let rc = self.unpoisoned(|| {
            let Ok(state) = self.state.try_borrow() else {
                panic!("crymbleui: a matrix asked its grid while an action writes the state")
            };
            let g = self.grid_of(&state, lens);
            let mut out = self.cell.borrow_mut();
            if row < 0 {
                grid::structure(g, &mut out)
            } else {
                // the cell names a custom widget's type as the app's builds do: once
                let named = std::mem::take(&mut self.out.borrow_mut().1);
                let named = grid::cell(g, row, col, &mut out, named, |actions| {
                    self.shown.borrow_mut().keep(actions)
                });
                self.out.borrow_mut().1 = named;
            }
            0
        });
        (rc == 0).then(|| Ref::map(self.cell.borrow(), |b| b.as_slice()))
    }

    /// The `answer` callback: the answer of the last build's function of `slot` to `args` (valid until the next answer,
    /// as the boundary's out-buffers are). The host asks only the live build's functions (`GenApp#answer_slot`)
    pub(crate) fn answer(&self, slot: u32, args: &[u8]) -> Option<Ref<'_, [u8]>> {
        let rc = self.unpoisoned(|| {
            let mut out = self.answered.borrow_mut();
            out.clear();
            if slot == BACKGROUND {
                let Ok(state) = self.state.try_borrow() else {
                    panic!("crymbleui: the background is asked while the state is borrowed")
                };
                state.app_background_color().put(&mut out);
                return 0;
            }
            if slot == SPANS {
                let Ok(state) = self.state.try_borrow() else {
                    panic!("crymbleui: a matrix asked its spans while an action writes the state")
                };
                let (lens, k, at, size) = grid::question(args);
                grid::spans(self.grid_of(&state, lens), k, at, size, &mut out);
                return 0;
            }
            if slot == ADAPTER {
                let Ok(state) = self.state.try_borrow() else {
                    panic!("crymbleui: a matrix asked its grid while an action writes the state")
                };
                let r = &mut Reader::new(args);
                let (lens, k) = (crate::wire::get_u32(r), crate::wire::get_u32(r));
                grid::answer(self.grid_of(&state, lens), k, r, &mut out);
                return 0;
            }
            let _answering = Answering::enter();
            let answers = self.answers.borrow();
            let n = answers.len();
            let Some(f) = answers.get(slot as usize) else {
                panic!("crymbleui: function {slot} is not of the current build (it has {n})")
            };
            f(&mut Reader::new(args), &mut out);
            0
        });
        (rc == 0).then(|| Ref::map(self.answered.borrow(), |b| b.as_slice()))
    }

    /// The `measure` callback: the size of the custom widget of `kind` made from `data`
    pub(crate) fn measure(&self, kind: u32, data: &[u8], c: BoxConstraints) -> Option<Size> {
        let mut size = None;
        self.unpoisoned(|| {
            size = Some(custom::measure(kind, data, c));
            0
        });
        size
    }

    /// The `paint` callback: the paint list of the custom widget of `kind` made from `data` (valid until the next
    /// paint, as the boundary's out-buffers are)
    pub(crate) fn paint(&self, kind: u32, data: &[u8], bounds: Rect) -> Option<Ref<'_, [u8]>> {
        let rc = self.unpoisoned(|| {
            custom::paint(kind, data, bounds, &mut self.painted.borrow_mut());
            0
        });
        (rc == 0).then(|| Ref::map(self.painted.borrow(), |b| b.as_slice()))
    }

    /// The panic a callback kept, to resume once the host has returned
    pub(crate) fn take_failure(&self) -> Option<Box<dyn Any + Send>> {
        self.failure.take()
    }

    #[cfg(test)]
    pub(crate) fn poisoned(&self) -> bool {
        self.poisoned.get()
    }

    /// The user data its timers keep: the build that set it, how many elements
    #[cfg(test)]
    pub(crate) fn user_data_kept(&self) -> (u32, usize) {
        let k = self.timers.user_data.borrow();
        (k.0, k.1.len())
    }

    pub(crate) fn state(&self) -> Ref<'_, A> {
        self.state.borrow()
    }

    pub(crate) fn state_mut(&self) -> RefMut<'_, A> {
        self.state.borrow_mut()
    }

    #[cfg(test)]
    pub(crate) fn timers(&self) -> &Timers<A> {
        &self.timers
    }

    #[cfg(test)]
    pub(crate) fn timers_rc(&self) -> Rc<Timers<A>> {
        self.timers.clone()
    }

    #[cfg(test)]
    pub(crate) fn space(&self) -> Rc<dyn Space> {
        self.timers.clone()
    }

    #[cfg(test)]
    pub(crate) fn actions(&self) -> usize {
        self.actions.borrow().len()
    }

    /// The shown cells whose actions are kept
    #[cfg(test)]
    pub(crate) fn kept(&self) -> usize {
        self.shown.borrow().len()
    }
}

/// Start crymbleui, make the state with `make` on its GUI thread, open the window of its build (its `window(..)`) and
/// return when the window closes. A panic in `make`, in `build` or in an action closes the window and comes back
/// here, resumed; crymbleui's runtime starts once per process, so a second `run` is `Err(Runtime)`.
///
/// ```no_run
/// struct Hello;
/// impl crymbleui::App for Hello {
///     fn build(&self, ui: &mut crymbleui::Ui<Self>) {
///         ui.window("Hello", 200, 80).children(|ui| {
///             ui.text("Hello");
///         });
///     }
/// }
/// fn main() -> Result<(), crymbleui::Error> {
///     crymbleui::run(|| Hello)
/// }
/// ```
pub fn run<A: App>(make: impl FnOnce() -> A + Send + 'static) -> Result<(), Error> {
    boundary::main(move |verdict| {
        verdict?;
        let t = boundary::table()?;
        let rt = Rc::new(Runtime::new(make()));
        let link = Link::new(&rt);
        let rc = boundary::run(t, &link);
        link.release();
        match rc {
            0 => Ok(()),
            1 => fail(&rt, t),
            _ => Err(Error::Window(boundary::last_error(t))),
        }
    })?
}

/// The failure a callback of `rt` kept, resumed; when none was kept (a build the host refused, a callback on another
/// thread) a panic with the library's message
pub(crate) fn fail<A: App>(rt: &Runtime<A>, t: &boundary::Table) -> ! {
    if let Some(p) = rt.take_failure() {
        resume_unwind(p)
    }
    let why = if boundary::stray_callback() {
        "a callback came on another thread than crymbleui's GUI thread".to_string()
    } else {
        boundary::last_error(t)
    };
    panic!("crymbleui: {why}")
}

/// The head of a cell action's payload (host/docs/dump_format.md, "Matrices"; its bytes are a line of wire.samples):
/// the id its cell's actions are kept under, the action's slot in the cell
pub(crate) fn cell_head(r: &mut Reader<'_>) -> (u32, usize) {
    (crate::wire::get_u32(r), crate::wire::get_len(r))
}
