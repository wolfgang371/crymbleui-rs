//! Tests of an app without a window, under `cargo test` and its default harness. A process has one crymbleui
//! runtime, and only its GUI thread may call it, while the harness runs each test on a thread of its own: so every
//! test hands its body to [`run`], which runs it on that one GUI thread (started by the first test) after the bodies
//! before it; a body's panic becomes its test's. Inside, [`Headless`] is the app at its window's size with pixels:
//! acts by target as a user's input, reads by id. The acts take `&mut self`: a borrow of the state ([`Headless::state`])
//! cannot be held across one, as the act runs the app's actions and rebuilds it.
//!
//! ```no_run
//! use crymbleui::{App, Ui, testing::{self, Headless}};
//! #[derive(Default)]
//! struct Counter { count: i32 }
//! impl App for Counter {
//!     fn build(&self, ui: &mut Ui<Self>) {
//!         ui.window("Counter", 200, 100).children(|ui| {
//!             ui.text(format!("Count: {}", self.count)).id("count");
//!             ui.button("Inc").id("inc").action(|s| s.count += 1);
//!         });
//!     }
//! }
//! #[test]
//! fn inc_counts() {
//!     testing::run(|| {
//!         let mut ui = Headless::new(Counter::default()).unwrap();
//!         ui.click("inc");
//!         assert_eq!(ui.text("count"), "Count: 1");
//!     });
//! }
//! ```
//!
//! A body that never ends (an endless loop in its app) does not hang the run: after ten minutes its test fails naming
//! it, and every test after it fails at once, the GUI thread being busy with it for good.
//!
//! A TARGET is one string naming a widget as crymbleui names it: its path-id segment (its id, else its label, else its
//! class, as `Button`), then `#n` for the n-th in tree order when several share it (`"x#2"`); a key that ends in
//! `#<digits>` itself is quoted (`"\"Item #3\""`). A target several widgets share, or a click whose centre shows
//! another widget (scrolled out, covered), is refused: the act panics naming what is there.
#![forbid(unsafe_code)]

use crate::app::{Runtime, fail};
use crate::boundary::{self, Link, Table, acts, queries};
use crate::{App, Color, Error, Reader, Rect, Wire};
use std::any::Any;
use std::cell::{Ref, RefMut};
use std::ops::{Deref, DerefMut};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;

type Job = Box<dyn FnOnce() + Send>;
type Reply = Result<(), Box<dyn Any + Send>>;
type Jobs = mpsc::Sender<(Job, String, mpsc::Sender<Reply>)>;

static GUI: OnceLock<Mutex<Jobs>> = OnceLock::new();
// The test whose body the GUI thread runs (its thread's name), and whether a body has held it past the bound
static BUSY: Mutex<String> = Mutex::new(String::new());
static WEDGED: AtomicBool = AtomicBool::new(false);

// How long `run` waits for its body: a test harness's bound against a body that never returns (an endless loop in its
// app), far above any test's own time. Wall clock, the test harness's only: the library itself never waits on it
const BOUND: Duration = Duration::from_secs(600);

/// Run `body` on the process's one GUI thread, after the bodies before it; its panic becomes the caller's. Called on
/// that thread itself (inside a body, in a helper a body calls, in an action), it runs `body` there and then: the
/// thread is already the GUI thread, and it is busy with the caller. A body (with those queued before it) that has
/// not returned after ten minutes fails the test, naming the test whose body holds the thread; every later `run` fails
/// at once
pub fn run<F: FnOnce() + Send + 'static>(body: F) {
    if boundary::on_gui_thread() {
        return body();
    }
    if WEDGED.load(Ordering::Relaxed) {
        panic!("{}", wedged());
    }
    let jobs = GUI.get_or_init(|| Mutex::new(gui_thread()));
    let (tx, rx) = mpsc::channel();
    let name = std::thread::current().name().unwrap_or("a test").to_string();
    let sent = jobs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .send((Box::new(body), name, tx));
    if sent.is_err() {
        gone()
    }
    match answer(&rx, BOUND) {
        Ok(Some(Ok(()))) => {}
        Ok(Some(Err(p))) => resume_unwind(p),
        Ok(None) => gone(),
        Err(why) => {
            WEDGED.store(true, Ordering::Relaxed);
            panic!("{why}")
        }
    }
}

fn gone() -> ! {
    panic!(
        "crymbleui: the tests' GUI thread is gone (crymbleui's runtime was started before in this process, or it ended)"
    )
}

// The body's reply, waited for `bound` at most (None: the GUI thread is gone); past it, why the test fails
fn answer(rx: &mpsc::Receiver<Reply>, bound: Duration) -> Result<Option<Reply>, String> {
    match rx.recv_timeout(bound) {
        Ok(reply) => Ok(Some(reply)),
        Err(mpsc::RecvTimeoutError::Disconnected) => Ok(None),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(format!("{} (waited {} s)", wedged(), bound.as_secs())),
    }
}

// What a wedged GUI thread is busy with
fn wedged() -> String {
    let busy = BUSY.lock().unwrap_or_else(|e| e.into_inner()).clone();
    format!(
        "crymbleui: the tests' GUI thread is still running the body of `{busy}`, which has not returned (an endless loop \
         in its app?): this test cannot run there"
    )
}

// The GUI thread: crymbleui's runtime, its entry serving the bodies one at a time (a refused handshake too: each
// body's `Headless::new` gets its error), each under its test's name
fn gui_thread() -> Jobs {
    let (tx, rx) = mpsc::channel::<(Job, String, mpsc::Sender<Reply>)>();
    std::thread::Builder::new()
        .name("crymbleui-gui".into())
        .spawn(move || {
            let _ = boundary::main(move |_verdict| {
                for (job, name, reply) in rx {
                    *BUSY.lock().unwrap_or_else(|e| e.into_inner()) = name;
                    let _ = reply.send(catch_unwind(AssertUnwindSafe(job)));
                }
            });
        })
        .expect("crymbleui: no thread for the GUI");
    tx
}

/// crymbleui's counters of a headless app
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Counters {
    /// Builds Rust made for it
    pub builds: u64,
    /// Actions and command blocks it ran
    pub actions: u64,
    /// Custom widgets measured
    pub measures: u64,
    /// Custom widgets painted
    pub paints: u64,
    /// Matrix cells made: each one crossing of the boundary
    pub cells: u64,
    /// Instructions the GUI thread retired since the app started (`None` where the machine has no perf counters)
    pub instructions: Option<u64>,
    /// Of them, in builds: Rust's, the check of the stream and its replay into crymbleui's builders
    pub build_instructions: Option<u64>,
    /// Bytes the GUI thread asked crymbleui's garbage collector for since the app started
    pub gc_bytes: u64,
    /// Widgets crymbleui laid out (its `full_layouts`: a layout that did not skip)
    pub layouts: u64,
    /// Primitives crymbleui drew (its test renderer's, every layer; in a real window it stays at its count when the
    /// window opened: the window's surfaces are not the test renderer's)
    pub primitives: u64,
    /// Calls the app's callbacks made back into crymbleui: queries (`measure_text`), value-struct methods
    /// (`constrain`), commands
    pub calls: u64,
    /// Of `instructions`, in custom widgets' measures (Rust's measure, its calls, the crossing)
    pub measure_instructions: Option<u64>,
    /// Of `instructions`, in custom widgets' paints (Rust's paint, its calls, the crossing, the paint list replayed)
    pub paint_instructions: Option<u64>,
    /// Matrix structures asked: one crossing for each matrix a build places
    pub structures: u64,
    /// The events that told Rust matrix cells left (each one crossing): the actions of the cells crymbleui let go,
    /// freed
    pub cells_left: u64,
    /// Answers of the build's functions crymbleui asked (`summary:`): each one crossing, as often as crymbleui calls
    /// a Crystal proc in its place
    pub answers: u64,
    /// Tiles of matrix spans (merged cells) crymbleui's matrices asked: each one crossing, a tile of 16 x 16 cells; a
    /// grid that answers no span is asked one tile after each build that places it
    pub spans: u64,
    /// Answers of matrix adapter defs crymbleui asked (`cell_assign`, `cell_get_name`, ..): each one crossing; a def the
    /// grid does not write is asked once after each build that places the matrix
    pub grid_answers: u64,
}

/// An app without a window, at its `window(..)` size, with pixels, on the GUI thread of [`run`]. Acts settle (every
/// frame they cause is drawn) and take a target; reads take an id. A failure - a panic in its `build`, an action, a
/// command block, or a build crymbleui refuses - comes back as a panic from the act that caused it; the app is poisoned
/// then and refuses every further act. At most one is live at a time; not `Send`.
pub struct Headless<A: App> {
    rt: Rc<Runtime<A>>,
    link: Option<Link<A>>,
    handle: i32,
}

impl<A: App> Headless<A> {
    /// Start `app` headless: its first build. `Err(NotGuiThread)` off the GUI thread, `Err(Mismatch)` against a library
    /// of another vocabulary, `Err(Runtime)` while another `Headless` is live; a panic in its start (`App::start`) or
    /// its first build is resumed
    pub fn new(app: A) -> Result<Self, Error> {
        let table = boundary::table()?;
        let rt = Rc::new(Runtime::new(app));
        let link = Link::new(&rt);
        match boundary::start(table, &link) {
            Ok(handle) => Ok(Headless {
                rt,
                link: Some(link),
                handle,
            }),
            Err(message) => {
                link.release(); // the library keeps no callback of an app it did not start
                if let Some(p) = rt.take_failure() {
                    resume_unwind(p)
                }
                Err(Error::Runtime(message))
            }
        }
    }

    /// Start `app` as [`new`](Self::new) does, then show it in a REAL WINDOW on the display (SFML, as `run` opens one)
    /// at its `window(..)` size: from then on its frames are drawn there, [`pixels`](Self::pixels) answers the frame
    /// the window showed last (read from its back buffer as it was handed to the window system) and the
    /// [`tree`](Self::tree)'s first line ends ` in a real window`. The window draws text as the headless font's stripes
    /// (so the layout is the headless font's too), lines, circles and triangles as the headless backend does, and
    /// clears to the headless background, so its frames are comparable pixel for pixel with a headless app's in the
    /// same state; what is the window's own is the rest: the layers on the GPU, their clip, composite and caches, the
    /// resize. Clicks, wheels and drags call the app's handlers at a widget's centre, as headless; typed text
    /// ([`type_text`](Self::type_text)) goes through the window's own keyboard dispatch, refused and failed as
    /// headless; [`advance`](Self::advance) runs the app's timers as headless (only an advance runs them; the window's
    /// own timer path is not used) and settles in the window; [`press`](Self::press) panics there. The window system's mouse and keyboard never reach the app (only its resize does).
    /// `Err(Window)` when `DISPLAY` is not set (a `DISPLAY` naming no server aborts the process: SFML's); when the
    /// window's pixels cannot be read back (its back buffer does not read back two probe colours it was cleared to),
    /// `pixels` panics saying so. Reads work with the screen locked
    pub fn in_window(app: A) -> Result<Self, Error> {
        let ui = Self::new(app)?;
        let t = ui.table();
        match boundary::act(t, ui.handle, acts::WINDOW, &[], &[]) {
            0 => Ok(ui),
            1 => fail(&ui.rt, t),
            _ => Err(Error::Window(boundary::last_error(t))),
        }
    }

    /// Click the target (the real mouse path at its centre)
    #[track_caller]
    pub fn click(&mut self, target: &str) {
        self.act(acts::CLICK, target, &[])
    }

    /// Click the target at the point `x`, `y` from its top left corner, as a user clicks a place inside it (a checkbox in
    /// a matrix's cell, a panel's title bar) - the real mouse path there. A point outside the target, or one that shows
    /// another widget, panics with the reason
    #[track_caller]
    pub fn click_at(&mut self, target: &str, x: f64, y: f64) {
        let mut at = x.to_le_bytes().to_vec();
        at.extend_from_slice(&y.to_le_bytes());
        self.act(acts::CLICK, target, &at)
    }

    /// Click the target, then type `text` to what holds the keyboard
    #[track_caller]
    pub fn type_text(&mut self, target: &str, text: &str) {
        self.act(acts::TYPE, target, text.as_bytes())
    }

    /// Turn the mouse wheel over the target's centre: `notches` positive away from the user
    #[track_caller]
    pub fn wheel(&mut self, target: &str, notches: f64) {
        self.act(acts::WHEEL, target, &notches.to_le_bytes())
    }

    /// Turn the mouse wheel over the target's centre with Shift held: sideways, `notches` positive to the left
    #[track_caller]
    pub fn shift_wheel(&mut self, target: &str, notches: f64) {
        self.act(acts::SHIFT_WHEEL, target, &notches.to_le_bytes())
    }

    /// Make the window `width` x `height`, as a user's resize does (the build's `window(..)` size stays what it says)
    #[track_caller]
    pub fn resize(&mut self, width: u32, height: u32) {
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX).to_le_bytes();
        self.act(acts::RESIZE, "", &[side(width), side(height)].concat())
    }

    /// A key or a chord to what holds the keyboard: "Enter", "Escape", "Ctrl+S" (SFML's key names). Headless only: in
    /// a real window ([`in_window`](Self::in_window)) it panics, as crymbleui's testing Driver parses the chord, in a
    /// private method (`Driver#chord_events`)
    #[track_caller]
    pub fn press(&mut self, chord: &str) {
        self.act(acts::PRESS, "", chord.as_bytes())
    }

    /// Drag the draggable at or above `source` onto the drop target at or above `target` as a user's drag, as
    /// crymbleui's testing Driver drags: the press at the source (open popups and menus it is outside of close, the
    /// focus a press gives), dropped at the target's centre. A source that does not act (disabled, not shown), an end in
    /// a matrix, or a drop the target refuses (a type it does not accept) panics with the reason
    #[track_caller]
    pub fn drag(&mut self, source: &str, target: &str) {
        self.act(acts::DRAG, source, target.as_bytes())
    }

    /// Hold a drag as a user does: press at the draggable at or above `source` (its centre: the real mouse path) and
    /// move the mouse to `over`'s centre (any widget: a drop target or not). The drag is in progress - its ghost drawn,
    /// a drop target under it that accepts it highlighted, and the app's acts and rebuilds go on - until
    /// [`release`](Self::release) lets it go. A source that does not act, a centre showing another widget, an end in a
    /// matrix, or a drag held already panics with the reason
    #[track_caller]
    pub fn hold(&mut self, source: &str, over: &str) {
        self.act(acts::HOLD, source, over.as_bytes())
    }

    /// Release the drag [`hold`](Self::hold) holds, where the mouse is: a drop target under it that accepts the drag
    /// takes it (its `on_drop` runs), else nothing is dropped - as a user's release. Without a drag held it panics
    #[track_caller]
    pub fn release(&mut self) {
        self.act(acts::RELEASE, "", &[])
    }

    /// Move the pointer onto `target`'s centre as a user does: crymbleui derives the hover there (the hovered widget,
    /// its enter and exit) and runs the app's `on_hover_change` - also while a drag is held ([`hold`](Self::hold)),
    /// as crymbleui's testing driver hovers, where a user's move then goes to the pressed widget. A target that does not resolve, whose centre shows
    /// another widget, or that lies in a matrix (the grid takes the hover) panics with the reason
    #[track_caller]
    pub fn hover(&mut self, target: &str) {
        self.act(acts::HOVER, target, &[])
    }

    /// The window's close button: crymbleui's close request - the app's `on_closed`, else it quits (headless no window
    /// closes: [`tree`](Self::tree)'s first line counts the quit)
    #[track_caller]
    pub fn close(&mut self) {
        self.act(acts::CLOSE, "", &[])
    }

    /// Press the close button of the window panel the target names, as crymbleui's testing Driver presses it (it finds
    /// the panel by its id, so the panel needs one): the panel closes and asks for a rebuild. A target that is no
    /// window panel, a panel without a close button or one that is covered panics with the reason, as do an empty target
    /// (the window's close is [`close`](Self::close)) and a panel whose id finds another widget first (a duplicate id). Headless only: in a real window
    /// ([`in_window`](Self::in_window)) it panics
    #[track_caller]
    pub fn close_panel(&mut self, target: &str) {
        self.act(acts::CLOSE_PANEL, target, &[])
    }

    /// Let `time` pass on crymbleui's clock (held otherwise): timers due run, then it settles
    #[track_caller]
    pub fn advance(&mut self, time: Duration) {
        self.act(acts::ADVANCE, "", &time.as_secs_f64().to_le_bytes())
    }

    // The library's table: this app is used on the thread it was made on (not `Send`), so the table is gone only when
    // the body or `run` it was made in has returned (an app kept in a thread-local past it)
    #[track_caller]
    fn table(&self) -> &'static Table {
        boundary::table().unwrap_or_else(|_| {
            panic!(
                "crymbleui: this headless app outlived crymbleui's runtime: it is used after the body (or `run`) it was \
                 made in returned"
            )
        })
    }

    // Every act goes through here: it runs the app's actions and rebuilds, so the public acts take `&mut self` (no
    // borrow of the state lives across one); the rebuild of a `StateMut` comes here once its borrow is gone
    #[track_caller]
    fn act(&self, code: u32, target: &str, arg: &[u8]) {
        let t = self.table();
        match boundary::act(t, self.handle, code, target.as_bytes(), arg) {
            0 => {}
            1 => fail(&self.rt, t),
            _ => panic!("crymbleui: {}", boundary::last_error(t)),
        }
    }

    #[track_caller]
    fn query(&self, code: u32, id: &str) -> (i32, Vec<u8>) {
        let t = self.table();
        let (rc, out) = boundary::query(t, self.handle, code, id.as_bytes());
        if rc < 0 {
            panic!("crymbleui: {}", boundary::last_error(t))
        }
        (rc, out)
    }

    /// The text the widget with this id shows (a text's, a button's or checkbox's label, an input's value)
    #[track_caller]
    pub fn text(&self, id: &str) -> String {
        String::from_utf8_lossy(&self.query(queries::TEXT, id).1).into_owned()
    }

    /// Whether a widget with this id is shown (the window tree or its overlays)
    #[track_caller]
    pub fn present(&self, id: &str) -> bool {
        self.query(queries::PRESENT, id).0 == 1
    }

    /// Whether the checkbox (or menu item) with this id shows checked
    #[track_caller]
    pub fn checked(&self, id: &str) -> bool {
        self.query(queries::CHECKED, id).0 == 1
    }

    /// The vertical scroll offset of the scroll view with this id
    #[track_caller]
    pub fn scroll_y(&self, id: &str) -> f64 {
        f64::get(&mut Reader::new(&self.query(queries::SCROLL_Y, id).1))
    }

    /// The window's pixels: RGBA, row by row (a pixel never drawn is 0, 0, 0, 0). Headless, an image is laid out but
    /// none of its pixels is drawn: these pixels show an image's place and size only, not its key, bytes or tint (the
    /// [`image_log`](Self::image_log) tells which image was drawn where). In a real window
    /// ([`in_window`](Self::in_window)) the frame it showed last, as it was handed to the window system; a panic when
    /// it showed none, when its last frame raised (what it showed then is no frame of the app's), or when its pixels
    /// cannot be read (the back buffer did not read back two probe colours it was cleared to)
    #[track_caller]
    pub fn pixels(&self) -> Vec<u8> {
        self.query(queries::PIXELS, "").1
    }

    /// The text drawn since the last ask (or the start): each string with its size, in drawing order. The library keeps
    /// it until it is asked: an app that draws and is never asked keeps every string it drew
    #[track_caller]
    pub fn text_log(&mut self) -> Vec<(String, f64)> {
        let b = self.query(queries::TEXT_LOG, "").1;
        let mut r = Reader::new(&b);
        crate::wire::get_items(&mut r, |r| (String::get(r), f64::get(r)))
    }

    /// The images drawn since the last ask (or the start), in drawing order: each one's identity, the rect it was
    /// drawn into and its tint. The identity is the source's key; for a source with bytes, the key followed by
    /// ` (<n> bytes, fnv1a64 <16 hex digits>)` - their size and FNV-1a 64 digest - so one key over other bytes is
    /// another image. Headless no image pixel is drawn, so this is how a test tells which image shows; in a real
    /// window ([`in_window`](Self::in_window)) the window draws them, and logs none. The library keeps the log until it
    /// is asked, as the text log
    #[track_caller]
    pub fn image_log(&mut self) -> Vec<(String, Rect, Color)> {
        let b = self.query(queries::IMAGE_LOG, "").1;
        let mut r = Reader::new(&b);
        crate::wire::get_items(&mut r, |r| (String::get(r), Rect::get(r), Color::get(r)))
    }

    /// The widget tree as crymbleui names it: a first line `window <width>x<height> "<title>" quits <n>` (the window's
    /// size now, a [`resize`](Self::resize)'s after one; `<n>` the quits the app asked for: headless a quit closes
    /// nothing; its failure is none), then ` not resizable` when the build's window asked for that
    /// (`ui.window(..).resizable(false)`), ending ` in a real window` when the app is shown in one
    /// ([`in_window`](Self::in_window): the window open, the app's layers drawn there), then every widget's path id
    /// (`Window/VStack/Count: 1`), one a line, in tree order (the window tree, then its overlays)
    #[track_caller]
    pub fn tree(&self) -> String {
        String::from_utf8_lossy(&self.query(queries::TREE, "").1).into_owned()
    }

    /// crymbleui's counters of this app
    #[track_caller]
    pub fn counters(&self) -> Counters {
        let b = self.query(queries::COUNTERS, "").1;
        let mut r = Reader::new(&b);
        // eighteen i64, -1 where it is not counted
        let [
            builds,
            actions,
            measures,
            paints,
            cells,
            instructions,
            build_instructions,
            gc_bytes,
            layouts,
            primitives,
            calls,
            measure_instructions,
            paint_instructions,
            structures,
            cells_left,
            answers,
            spans,
            grid_answers,
        ] = [(); 18].map(|()| {
            let mut v = [0; 8];
            v.copy_from_slice(r.take(8));
            u64::try_from(i64::from_le_bytes(v)).ok()
        });
        let count = |v: Option<u64>| v.expect("crymbleui: the counters record: a count below 0");
        Counters {
            builds: count(builds),
            actions: count(actions),
            measures: count(measures),
            paints: count(paints),
            cells: count(cells),
            instructions,
            build_instructions,
            gc_bytes: count(gc_bytes),
            layouts: count(layouts),
            primitives: count(primitives),
            calls: count(calls),
            measure_instructions,
            paint_instructions,
            structures: count(structures),
            cells_left: count(cells_left),
            answers: count(answers),
            spans: count(spans),
            grid_answers: count(grid_answers),
        }
    }

    /// The bytes live in crymbleui's garbage-collected heap, after a full collection (the crate's heap test)
    #[cfg(test)]
    #[track_caller]
    pub(crate) fn gc_live(&self) -> u64 {
        let b = self.query(queries::GC_LIVE, "").1;
        let mut v = [0; 8];
        v.copy_from_slice(Reader::new(&b).take(8));
        u64::from_le_bytes(v)
    }

    #[cfg(test)]
    pub(crate) fn parts(&self) -> (&Rc<Runtime<A>>, i32) {
        (&self.rt, self.handle)
    }

    /// The state as it is now
    pub fn state(&self) -> Ref<'_, A> {
        self.rt.state()
    }

    /// The state to change from the test; the app rebuilds when the guard drops
    pub fn state_mut(&mut self) -> StateMut<'_, A> {
        let app = &*self;
        StateMut {
            state: Some(app.rt.state_mut()),
            app,
        }
    }
}

/// The state of a [`Headless`] being changed; dropping it rebuilds the app (a failure there panics)
pub struct StateMut<'a, A: App> {
    state: Option<RefMut<'a, A>>,
    app: &'a Headless<A>,
}

impl<A: App> Deref for StateMut<'_, A> {
    type Target = A;
    fn deref(&self) -> &A {
        self.state.as_ref().expect("held until the drop")
    }
}

impl<A: App> DerefMut for StateMut<'_, A> {
    fn deref_mut(&mut self) -> &mut A {
        self.state.as_mut().expect("held until the drop")
    }
}

impl<A: App> Drop for StateMut<'_, A> {
    fn drop(&mut self) {
        self.state = None;
        if !std::thread::panicking() {
            self.app.act(acts::REBUILD, "", &[])
        }
    }
}

impl<A: App> Drop for Headless<A> {
    fn drop(&mut self) {
        let Some(link) = self.link.take() else { return };
        // Not released (leaked) in two cases, so nothing the callbacks reach is freed while they might run: the
        // runtime is gone (this app outlived the body or `run` it was made in: the library is not called at all), or
        // it is dropped inside one of its own callbacks (the library ends the app once that act returns)
        let Ok(t) = boundary::table() else { return };
        if boundary::drop_app(t, self.handle) == 0 {
            link.release()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A body whose reply never comes: its wait ends at the bound, naming the test whose body holds the GUI thread
    #[test]
    fn a_reply_that_never_comes_ends_the_wait_at_the_bound_naming_the_busy_body() {
        let (tx, rx) = mpsc::channel::<Reply>();
        *BUSY.lock().unwrap() = "endless".into();
        let why = answer(&rx, Duration::from_millis(20)).expect_err("no reply within the bound");
        assert!(why.contains("still running the body of `endless`"), "{why}");
        tx.send(Ok(())).unwrap();
        assert!(matches!(answer(&rx, Duration::from_millis(20)), Ok(Some(Ok(())))));
        drop(tx);
        assert!(
            matches!(answer(&rx, Duration::from_millis(20)), Ok(None)),
            "the GUI thread gone"
        );
    }
}
