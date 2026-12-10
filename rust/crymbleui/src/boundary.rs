//! The boundary, version 1 (host/docs/dump_format.md, "The boundary"): the C table crymbleui's static library hands
//! over, the callbacks it calls, the one symbol - and the only `unsafe` of the crate. Everything here runs on
//! crymbleui's GUI thread: the library calls the Rust entry inside it, and the table is reachable only from the thread
//! the entry runs on (a thread-local), so a call from any other thread is a clean error, never a call into the
//! library. Every callback and the entry run their Rust code under `catch_unwind`: a panic never unwinds into
//! Crystal; it is kept (a callback's in its app's runtime, the entry's handed to the caller of `crymbleui_main_v1`)
//! and resumed once the library has returned.
#![allow(
    unsafe_code,
    reason = "the one module with `unsafe`: the extern symbol, the table calls, the trampolines' pointers"
)]

use crate::Error;
use crate::app::{App, Runtime};
use std::cell::Cell;
use std::ffi::{CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The table's header: checked before any table function is called (host/docs/dump_format.md, "The handshake"). `wire`
/// (the library's wire revision) sits where the header had its padding: 0 from a library older than it
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Header {
    pub(crate) table_size: u32,
    pub(crate) wire: u32,
    pub(crate) vocabulary: u64,
}

type Measure =
    extern "C" fn(user: *mut c_void, kind: u32, data: *const u8, len: usize, c: *const f64, size: *mut f64) -> i32;
type Paint = extern "C" fn(
    user: *mut c_void,
    kind: u32,
    data: *const u8,
    len: usize,
    bounds: *const f64,
    out: *mut *const u8,
    out_len: *mut usize,
) -> i32;
type GridAnswer =
    extern "C" fn(user: *mut c_void, lens: u32, row: i32, col: i32, out: *mut *const u8, out_len: *mut usize) -> i32;
type FnAnswer = extern "C" fn(
    user: *mut c_void,
    slot: u32,
    args: *const u8,
    len: usize,
    out: *mut *const u8,
    out_len: *mut usize,
) -> i32;

/// Rust's callbacks, copied by `start` / `run`; `user` valid until `drop` / `run` returns. `measure` and `paint` answer
/// custom widgets, `grid` matrices, `answer` the functions a build placed (`summary:`), `kinds` how many custom widget
/// kinds the registry holds.
#[repr(C)]
pub(crate) struct Callbacks {
    pub(crate) user: *mut c_void,
    pub(crate) build: extern "C" fn(user: *mut c_void, out: *mut *const u8, out_len: *mut usize) -> i32,
    pub(crate) event: extern "C" fn(user: *mut c_void, slot: u32, payload: *const u8, len: usize) -> i32,
    pub(crate) measure: Option<Measure>,
    pub(crate) paint: Option<Paint>,
    pub(crate) grid: Option<GridAnswer>,
    pub(crate) answer: Option<FnAnswer>,
    pub(crate) kinds: Option<extern "C" fn(user: *mut c_void) -> i32>,
}

// The callbacks the library reads are in the dump (its `callbacks` line, the fields of the host's struct; the hash the
// start compares covers it): this struct holds as many, or the crate does not compile
const _: () = assert!(
    size_of::<Callbacks>() == crate::CALLBACKS * size_of::<usize>(),
    "the library reads another number of callbacks than `Callbacks` holds (vocab.txt's `callbacks` line): change this \
     struct as the host's changed"
);

/// The library's seven functions
#[repr(C)]
pub(crate) struct Table {
    pub(crate) header: Header,
    pub(crate) start: unsafe extern "C" fn(cb: *const Callbacks) -> i32,
    pub(crate) run: unsafe extern "C" fn(cb: *const Callbacks) -> i32,
    pub(crate) drop: unsafe extern "C" fn(app: i32) -> i32,
    pub(crate) act:
        unsafe extern "C" fn(app: i32, act: u32, target: *const u8, tlen: usize, arg: *const u8, alen: usize) -> i32,
    pub(crate) query: unsafe extern "C" fn(
        app: i32,
        query: u32,
        target: *const u8,
        tlen: usize,
        out: *mut *const u8,
        n: *mut usize,
    ) -> i32,
    pub(crate) call:
        unsafe extern "C" fn(op: u32, args: *const u8, alen: usize, out: *mut *const u8, out_len: *mut usize) -> i32,
    pub(crate) last_error: unsafe extern "C" fn(out: *mut *const u8, out_len: *mut usize) -> i32,
}

/// The Rust entry the library calls inside its GUI thread, with the table
pub(crate) type Entry = extern "C" fn(table: *const Table, data: *mut c_void) -> i32;

unsafe extern "C" {
    /// The library's one symbol: `Crystal.main`, then `entry` inside `CrymbleUI.on_gui_thread`
    pub(crate) fn crymbleui_main_v1(argc: i32, argv: *const *const c_char, entry: Entry, data: *mut c_void) -> i32;
}

/// The run-time handshake (host/docs/dump_format.md, "The handshake", step 3), before any table function is called
pub(crate) fn check(header: &Header) -> Result<(), Error> {
    if (header.table_size as usize) < size_of::<Table>() {
        return Err(Error::Runtime(format!(
            "the library's table has {} bytes, this crate needs {}: a library of another boundary version",
            header.table_size,
            size_of::<Table>()
        )));
    }
    if header.vocabulary != crate::VOCABULARY_HASH {
        return Err(Error::Mismatch {
            crate_vocabulary: crate::VOCABULARY_HASH,
            library_vocabulary: header.vocabulary,
            crate_wire: crate::WIRE_REVISION,
            library_wire: header.wire,
        });
    }
    Ok(())
}

// What this thread knows of the library: its table while the entry runs here (the GUI thread), or the header the
// handshake refused
#[derive(Clone, Copy)]
enum Gui {
    None,
    Table(*const Table),
    Refused(Header),
}

thread_local! {
    static GUI: Cell<Gui> = const { Cell::new(Gui::None) };
}

// The library's runtime is started once per process (a second `Crystal.main` would initialise the GC again)
static STARTED: AtomicBool = AtomicBool::new(false);
// A callback came on a thread without the table: its app's runtime is not touched there, so its failure is this flag
static STRAY: AtomicBool = AtomicBool::new(false);

/// Whether this is crymbleui's GUI thread: the entry runs here (whatever the handshake's verdict)
pub(crate) fn on_gui_thread() -> bool {
    !matches!(GUI.get(), Gui::None)
}

/// The table, on the GUI thread; elsewhere `NotGuiThread`, and after a refused handshake its error
pub(crate) fn table() -> Result<&'static Table, Error> {
    match GUI.get() {
        // SAFETY: `enter` set it from the library's pointer after the handshake: the library's table is a static of
        // the library (it lives for the process), and the entry has not returned (it clears this when it does)
        Gui::Table(t) => Ok(unsafe { &*t }),
        Gui::Refused(h) => Err(check(&h).expect_err("a refused header")),
        Gui::None => Err(Error::NotGuiThread),
    }
}

/// Start crymbleui's runtime, once per process: `body` runs on its GUI thread with the handshake's verdict (the table
/// is reachable there when it is `Ok`); what it returns comes back here, and so does its panic
pub(crate) fn main<R: Send, F: FnOnce(Result<(), Error>) -> R + Send>(body: F) -> Result<R, Error> {
    if STARTED.swap(true, Ordering::SeqCst) {
        return Err(Error::Runtime(
            "crymbleui's runtime starts once per process and was started before (a second `run`, or `run` after \
             `testing::run`)"
                .into(),
        ));
    }
    let mut slot = Slot {
        body: Some(body),
        out: None,
    };
    let name = CString::new(std::env::args().next().unwrap_or_default()).unwrap_or_default();
    let argv = [name.as_ptr(), std::ptr::null()];
    let data = (&raw mut slot).cast::<c_void>();
    // SAFETY: the library's one symbol, called once (STARTED): `argv` is a null-terminated array of one C string
    // that outlives the call; `entry::<R, F>` reads `data` as the `Slot<R, F>` it is, which lives on this stack until
    // the call returns, and the library calls the entry before it returns (this thread waits meanwhile)
    let status = unsafe { crymbleui_main_v1(1, argv.as_ptr(), entry::<R, F>, data) };
    match slot.out {
        Some(Ok(r)) => Ok(r),
        Some(Err(p)) => resume_unwind(p),
        None => Err(Error::Runtime(format!(
            "the library returned {status} without calling the Rust entry"
        ))),
    }
}

struct Slot<R, F> {
    body: Option<F>,
    out: Option<std::thread::Result<R>>,
}

extern "C" fn entry<R, F: FnOnce(Result<(), Error>) -> R>(table: *const Table, data: *mut c_void) -> i32 {
    // SAFETY: `data` is the `Slot<R, F>` that `main` passed (see there); only this thread touches it until `main`
    // reads it after crymbleui_main_v1 returned
    let slot = unsafe { &mut *data.cast::<Slot<R, F>>() };
    if let Some(body) = slot.body.take() {
        // SAFETY: `table` is the library's: null or its static table
        slot.out = Some(unsafe { enter(table, body) });
    }
    0
}

/// The entry's body on this thread: the handshake, then `body` under `catch_unwind` with the table reachable here
/// while it runs (a refused handshake calls no table function).
///
/// # Safety
/// `table` is null or points to a table that lives at least until this returns, its header readable whatever its
/// size.
unsafe fn enter<R>(table: *const Table, body: impl FnOnce(Result<(), Error>) -> R) -> std::thread::Result<R> {
    catch_unwind(AssertUnwindSafe(|| {
        let verdict = if table.is_null() {
            Err(Error::Runtime("the library handed over no table".into()))
        } else {
            // SAFETY: the caller's contract: the header is readable
            let header = unsafe { (*table).header };
            let verdict = check(&header);
            GUI.set(if verdict.is_ok() {
                Gui::Table(table)
            } else {
                Gui::Refused(header)
            });
            verdict
        };
        let _gone = Leave;
        body(verdict)
    }))
}

// The entry left this thread: the table is no longer reachable from it
struct Leave;

impl Drop for Leave {
    fn drop(&mut self) {
        GUI.set(Gui::None)
    }
}

/// An app's runtime as the library's callbacks reach it: the pointer holds a count of the `Rc` of its own, released
/// when the library will call none of them again (`release`); never released (leaked) while it might
pub(crate) struct Link<A: App> {
    user: *const Runtime<A>,
}

impl<A: App> Link<A> {
    pub(crate) fn new(rt: &Rc<Runtime<A>>) -> Self {
        Link {
            user: Rc::into_raw(Rc::clone(rt)),
        }
    }

    fn callbacks(&self) -> Callbacks {
        Callbacks {
            user: self.user.cast_mut().cast(),
            build: build_cb::<A>,
            event: event_cb::<A>,
            measure: Some(measure_cb::<A>),
            paint: Some(paint_cb::<A>),
            grid: Some(grid_cb::<A>),
            answer: Some(answer_cb::<A>),
            kinds: Some(kinds_cb::<A>),
        }
    }

    /// The library calls none of the callbacks again: their count of the runtime is released
    pub(crate) fn release(self) {
        // SAFETY: `user` came from `Rc::into_raw` in `new`, and `self` is consumed: released once
        drop(unsafe { Rc::from_raw(self.user) })
    }
}

// A callback's Rust code: on the GUI thread only, under `catch_unwind` (the one layer: nothing unwinds into Crystal),
// its panic kept in the app's runtime
fn callback<A: App>(user: *mut c_void, f: impl FnOnce(&Runtime<A>) -> i32) -> i32 {
    if matches!(GUI.get(), Gui::None) {
        STRAY.store(true, Ordering::SeqCst);
        return -1;
    }
    // SAFETY: `user` is a `Link`'s pointer: the runtime lives while the library may call (the link is released only
    // when it may not), and this is the GUI thread, the one thread the runtime is used on
    let rt = unsafe { &*user.cast::<Runtime<A>>() };
    match catch_unwind(AssertUnwindSafe(|| f(rt))) {
        Ok(rc) => rc,
        Err(p) => {
            rt.keep(p);
            -1
        }
    }
}

extern "C" fn build_cb<A: App>(user: *mut c_void, out: *mut *const u8, out_len: *mut usize) -> i32 {
    callback::<A>(user, |rt| {
        let rc = rt.build();
        if rc == 0 {
            let b = rt.output();
            // SAFETY: the host passes two writable locals; the bytes stay valid until the next build (the runtime
            // keeps them), and the host replays them at once
            unsafe {
                *out = b.as_ptr();
                *out_len = b.len();
            }
        }
        rc
    })
}

// How many kinds the registry holds (the process's, not the app's: the host asks the app whose stream it checks)
extern "C" fn kinds_cb<A: App>(user: *mut c_void) -> i32 {
    callback::<A>(user, |_| {
        i32::try_from(crate::custom::kinds()).expect("crymbleui: 2^31 custom widget kinds")
    })
}

extern "C" fn event_cb<A: App>(user: *mut c_void, slot: u32, payload: *const u8, len: usize) -> i32 {
    callback::<A>(user, |rt| {
        // SAFETY: the host's payload, `len` readable bytes, borrowed for this call
        let p = unsafe { bytes(payload, len) };
        rt.event(slot, p)
    })
}

// A custom widget's size: the constraints are four f64 (min and max width, min and max height), the size two (width,
// height)
extern "C" fn measure_cb<A: App>(
    user: *mut c_void,
    kind: u32,
    data: *const u8,
    len: usize,
    c: *const f64,
    size: *mut f64,
) -> i32 {
    callback::<A>(user, |rt| {
        // SAFETY: the host's data, `len` readable bytes, borrowed for this call; its constraints, four f64
        let (d, c) = unsafe { (bytes(data, len), std::slice::from_raw_parts(c, 4)) };
        let c = crate::BoxConstraints {
            min_width: c[0],
            max_width: c[1],
            min_height: c[2],
            max_height: c[3],
        };
        let Some(s) = rt.measure(kind, d, c) else { return -1 };
        // SAFETY: the host's two writable f64
        unsafe {
            *size = s.width;
            *size.add(1) = s.height;
        }
        0
    })
}

// A custom widget's paint list: the bounds are four f64 (x, y, width, height); the list lives until the next paint
extern "C" fn paint_cb<A: App>(
    user: *mut c_void,
    kind: u32,
    data: *const u8,
    len: usize,
    bounds: *const f64,
    out: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    callback::<A>(user, |rt| {
        // SAFETY: the host's data, `len` readable bytes, borrowed for this call; its bounds, four f64
        let (d, b) = unsafe { (bytes(data, len), std::slice::from_raw_parts(bounds, 4)) };
        let b = crate::Rect {
            x: b[0],
            y: b[1],
            width: b[2],
            height: b[3],
        };
        let Some(list) = rt.paint(kind, d, b) else { return -1 };
        // SAFETY: the host passes two writable locals; the list stays valid until the next paint (the runtime keeps
        // it), and the host replays it at once
        unsafe {
            *out = list.as_ptr();
            *out_len = list.len();
        }
        0
    })
}

// A matrix's answer: its structure (row -1) or the cell at `row`, `col` (one element); valid until the next answer
extern "C" fn grid_cb<A: App>(
    user: *mut c_void,
    lens: u32,
    row: i32,
    col: i32,
    out: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    callback::<A>(user, |rt| {
        let Some(b) = rt.grid(lens, row, col) else { return -1 };
        // SAFETY: the host passes two writable locals; the answer stays valid until the next grid answer (the runtime
        // keeps it), and the host reads it at once
        unsafe {
            *out = b.as_ptr();
            *out_len = b.len();
        }
        0
    })
}

// A function's answer: the function of `slot` of the live build, run with its arguments; valid until the next answer
extern "C" fn answer_cb<A: App>(
    user: *mut c_void,
    slot: u32,
    args: *const u8,
    len: usize,
    out: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    callback::<A>(user, |rt| {
        // SAFETY: the host's arguments, `len` readable bytes, borrowed for this call
        let a = unsafe { bytes(args, len) };
        let Some(b) = rt.answer(slot, a) else { return -1 };
        // SAFETY: the host passes two writable locals; the answer stays valid until the next answer (the runtime keeps
        // it), and the host reads it at once
        unsafe {
            *out = b.as_ptr();
            *out_len = b.len();
        }
        0
    })
}

/// # Safety
/// `p` points to `n` readable bytes for the lifetime chosen (any pointer when `n` is 0)
unsafe fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] {
    if n == 0 || p.is_null() {
        &[]
    } else {
        // SAFETY: the caller's contract
        unsafe { std::slice::from_raw_parts(p, n) }
    }
}

/// Whether a callback came on a thread without the table since the last ask
pub(crate) fn stray_callback() -> bool {
    STRAY.swap(false, Ordering::SeqCst)
}

// ---- the table's functions, called on the GUI thread ----

/// The acts of `act` (host/docs/dump_format.md, "The boundary")
pub(crate) mod acts {
    pub(crate) const CLICK: u32 = 1;
    pub(crate) const TYPE: u32 = 2;
    pub(crate) const WHEEL: u32 = 3;
    pub(crate) const PRESS: u32 = 4;
    pub(crate) const ADVANCE: u32 = 5;
    pub(crate) const REBUILD: u32 = 6;
    pub(crate) const DRAG: u32 = 7;
    pub(crate) const SHIFT_WHEEL: u32 = 8;
    pub(crate) const RESIZE: u32 = 9;
    pub(crate) const WINDOW: u32 = 10;
    pub(crate) const CLOSE: u32 = 11;
    pub(crate) const CLOSE_PANEL: u32 = 12;
    pub(crate) const HOLD: u32 = 13;
    pub(crate) const RELEASE: u32 = 14;
    pub(crate) const HOVER: u32 = 15;
}

/// The queries of `query` (host/docs/dump_format.md, "The boundary")
pub(crate) mod queries {
    pub(crate) const TEXT: u32 = 1;
    pub(crate) const PRESENT: u32 = 2;
    pub(crate) const CHECKED: u32 = 3;
    pub(crate) const SCROLL_Y: u32 = 4;
    pub(crate) const PIXELS: u32 = 5;
    pub(crate) const TEXT_LOG: u32 = 6;
    pub(crate) const COUNTERS: u32 = 7;
    #[cfg(test)]
    pub(crate) const GC_LIVE: u32 = 8;
    pub(crate) const TREE: u32 = 9;
    pub(crate) const IMAGE_LOG: u32 = 10;
}

/// A headless app of these callbacks: its handle, or the library's message
pub(crate) fn start<A: App>(t: &Table, link: &Link<A>) -> Result<i32, String> {
    let cb = link.callbacks();
    // SAFETY: a table function, on the GUI thread (`t` is reachable only there); `cb` is read for the call (copied)
    let h = unsafe { (t.start)(&cb) };
    if h > 0 { Ok(h) } else { Err(last_error(t)) }
}

/// The window of these callbacks, until it closes: 0 closed, 1 a callback failed, -1 no window (`last_error`)
pub(crate) fn run<A: App>(t: &Table, link: &Link<A>) -> i32 {
    let cb = link.callbacks();
    // SAFETY: as `start`
    unsafe { (t.run)(&cb) }
}

/// End headless app `h`: 0, or -1 (from inside a callback: refused, the app ends when its act returns)
pub(crate) fn drop_app(t: &Table, h: i32) -> i32 {
    // SAFETY: a table function on the GUI thread, plain values
    unsafe { (t.drop)(h) }
}

/// Act `code` on app `h`: 0 done, 1 a callback failed, -1 refused (`last_error`)
pub(crate) fn act(t: &Table, h: i32, code: u32, target: &[u8], arg: &[u8]) -> i32 {
    // SAFETY: a table function on the GUI thread; both slices are borrowed for the call
    unsafe { (t.act)(h, code, target.as_ptr(), target.len(), arg.as_ptr(), arg.len()) }
}

/// Query `code` of app `h`: the status and the answer's bytes (copied: the library's buffer lives until its next call)
pub(crate) fn query(t: &Table, h: i32, code: u32, target: &[u8]) -> (i32, Vec<u8>) {
    let mut p = std::ptr::null();
    let mut n = 0;
    // SAFETY: a table function on the GUI thread; the target is borrowed for the call, the out-pointers are locals
    let rc = unsafe { (t.query)(h, code, target.as_ptr(), target.len(), &mut p, &mut n) };
    let out = if rc >= 0 {
        // SAFETY: on success the library's out-buffer, `n` bytes, valid until its next table call: copied before
        unsafe { bytes(p, n) }.to_vec()
    } else {
        Vec::new()
    };
    (rc, out)
}

/// The dump's call `op` (a query, a command, a value method) with its encoded arguments: its answer's bytes, read by
/// `read` while they are valid (until the next table call). Off the GUI thread, or refused by the library, a panic
/// naming why
pub(crate) fn call<R>(op: u32, name: &str, args: &[u8], read: impl FnOnce(&[u8]) -> R) -> R {
    let t = match table() {
        Ok(t) => t,
        Err(Error::NotGuiThread) => panic!(
            "crymbleui: `{name}` needs a running app on this thread, and none runs here (before `run`, or off its GUI \
             thread): call it in the app - in `App::start`, an action, a timer or another callback"
        ),
        Err(e) => panic!("{e}"),
    };
    let mut p = std::ptr::null();
    let mut n = 0;
    // SAFETY: a table function on the GUI thread; the arguments are borrowed for the call
    let rc = unsafe { (t.call)(op, args.as_ptr(), args.len(), &mut p, &mut n) };
    if rc < 0 {
        panic!("crymbleui: `{name}`: {}", last_error(t))
    }
    // SAFETY: the library's out-buffer, `n` bytes, valid until its next table call: `read` decodes it and makes none
    read(unsafe { bytes(p, n) })
}

/// The message of the library's last -1
pub(crate) fn last_error(t: &Table) -> String {
    let mut p = std::ptr::null();
    let mut n = 0;
    // SAFETY: a table function on the GUI thread; it never fails and points at its message
    unsafe { (t.last_error)(&mut p, &mut n) };
    // SAFETY: the message, `n` bytes, valid until the next table call: copied here
    String::from_utf8_lossy(unsafe { bytes(p, n) }).into_owned()
}

/// For the crate's tests: the runtime's callbacks as the library calls them (the trampolines, their `catch_unwind`, the
/// GUI-thread check), through a table of no library entered on the test's own thread. Its `start` answers app 7, its
/// `drop` counts, its `call` refuses (no library is there to answer)
#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// How many times the fake table's `drop` was called
    pub(crate) static DROPS: AtomicUsize = AtomicUsize::new(0);
    const NO_LIBRARY: &str = "no library: a table of the crate's tests";

    unsafe extern "C" fn start(_: *const Callbacks) -> i32 {
        7
    }
    unsafe extern "C" fn run(_: *const Callbacks) -> i32 {
        -1
    }
    unsafe extern "C" fn drop_fn(_: i32) -> i32 {
        DROPS.fetch_add(1, Ordering::SeqCst);
        0
    }
    unsafe extern "C" fn act(_: i32, _: u32, _: *const u8, _: usize, _: *const u8, _: usize) -> i32 {
        -1
    }
    unsafe extern "C" fn query(_: i32, _: u32, _: *const u8, _: usize, _: *mut *const u8, _: *mut usize) -> i32 {
        -1
    }
    thread_local! {
        /// The last call asked of the fake table: its op and its arguments' bytes (the cross-check writes them)
        pub(crate) static LAST_CALL: std::cell::RefCell<Option<(u32, Vec<u8>)>> = const { std::cell::RefCell::new(None) };
    }

    unsafe extern "C" fn call(op: u32, args: *const u8, len: usize, _: *mut *const u8, _: *mut usize) -> i32 {
        // SAFETY: the caller's encoder, `len` bytes, borrowed for the call: copied here
        let args = unsafe { bytes(args, len) }.to_vec();
        LAST_CALL.with(|c| *c.borrow_mut() = Some((op, args)));
        -1
    }
    unsafe extern "C" fn last_error(p: *mut *const u8, n: *mut usize) -> i32 {
        // SAFETY: the caller's locals; the message is a static
        unsafe {
            *p = NO_LIBRARY.as_ptr();
            *n = NO_LIBRARY.len();
        }
        0
    }

    pub(crate) static TABLE: Table = Table {
        header: Header {
            table_size: size_of::<Table>() as u32,
            wire: crate::WIRE_REVISION,
            vocabulary: crate::VOCABULARY_HASH,
        },
        start,
        run,
        drop: drop_fn,
        act,
        query,
        call,
        last_error,
    };

    /// `f` with this thread as the GUI thread of the fake table; its panic comes back
    pub(crate) fn on_gui<R>(f: impl FnOnce() -> R) -> R {
        // SAFETY: a static table, its header readable
        unsafe { enter(&raw const TABLE, |_| f()) }.unwrap_or_else(|p| resume_unwind(p))
    }

    fn user<A: App>(rt: &Runtime<A>) -> *mut c_void {
        std::ptr::from_ref(rt).cast_mut().cast()
    }

    /// The `build` callback of `rt`, as the library calls it
    pub(crate) fn build<A: App>(rt: &Runtime<A>) -> i32 {
        let (mut p, mut n) = (std::ptr::null(), 0);
        on_gui(|| build_cb::<A>(user(rt), &mut p, &mut n))
    }

    /// The `event` callback of `rt`, as the library calls it
    pub(crate) fn event<A: App>(rt: &Runtime<A>, slot: u32, payload: &[u8]) -> i32 {
        on_gui(|| event_cb::<A>(user(rt), slot, payload.as_ptr(), payload.len()))
    }

    /// The `kinds` callback of `rt`, as the library calls it
    pub(crate) fn kinds<A: App>(rt: &Runtime<A>) -> i32 {
        on_gui(|| kinds_cb::<A>(user(rt)))
    }

    /// The `measure` callback of `rt`, as the library calls it: the status and the size
    pub(crate) fn measure<A: App>(rt: &Runtime<A>, kind: u32, data: &[u8], c: [f64; 4]) -> (i32, [f64; 2]) {
        let mut size = [0.0; 2];
        let rc = on_gui(|| measure_cb::<A>(user(rt), kind, data.as_ptr(), data.len(), c.as_ptr(), size.as_mut_ptr()));
        (rc, size)
    }

    /// The `paint` callback of `rt`, as the library calls it: the status and the paint list (copied)
    pub(crate) fn paint<A: App>(rt: &Runtime<A>, kind: u32, data: &[u8], bounds: [f64; 4]) -> (i32, Vec<u8>) {
        let (mut p, mut n) = (std::ptr::null(), 0);
        let rc = on_gui(|| {
            paint_cb::<A>(
                user(rt),
                kind,
                data.as_ptr(),
                data.len(),
                bounds.as_ptr(),
                &mut p,
                &mut n,
            )
        });
        let list = if rc == 0 {
            // SAFETY: on success the runtime's paint list, `n` bytes, valid until its next paint: copied here
            unsafe { bytes(p, n) }.to_vec()
        } else {
            Vec::new()
        };
        (rc, list)
    }

    /// The `grid` callback of `rt`, as the library calls it: the status and the answer (copied)
    pub(crate) fn grid<A: App>(rt: &Runtime<A>, lens: u32, row: i32, col: i32) -> (i32, Vec<u8>) {
        let (mut p, mut n) = (std::ptr::null(), 0);
        let rc = on_gui(|| grid_cb::<A>(user(rt), lens, row, col, &mut p, &mut n));
        let answer = if rc == 0 {
            // SAFETY: on success the runtime's answer, `n` bytes, valid until its next grid answer: copied here
            unsafe { bytes(p, n) }.to_vec()
        } else {
            Vec::new()
        };
        (rc, answer)
    }

    /// The `answer` callback of `rt`, as the library calls it: the status and the answer (copied)
    pub(crate) fn answer<A: App>(rt: &Runtime<A>, slot: u32, args: &[u8]) -> (i32, Vec<u8>) {
        let (mut p, mut n) = (std::ptr::null(), 0);
        let rc = on_gui(|| answer_cb::<A>(user(rt), slot, args.as_ptr(), args.len(), &mut p, &mut n));
        let answer = if rc == 0 {
            // SAFETY: on success the runtime's answer, `n` bytes, valid until its next answer: copied here
            unsafe { bytes(p, n) }.to_vec()
        } else {
            Vec::new()
        };
        (rc, answer)
    }

    /// The `build` callback of `rt` called from the thread this runs on, whatever it is (an address: a pointer is
    /// not `Send`)
    pub(crate) fn build_here<A: App>(rt: usize) -> i32 {
        let (mut p, mut n) = (std::ptr::null(), 0);
        build_cb::<A>(rt as *mut c_void, &mut p, &mut n)
    }
}

/// The crate's tests count what each thread allocates: a counting allocator over the system's (the heap test of
/// 10,000 rebuilds reads the GUI thread's; not under Miri, which has its own and runs no library test)
#[cfg(all(test, not(miri)))]
pub(crate) mod heap {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        // bytes allocated, and live (allocated minus freed), by this thread; const: no allocation to set them up
        static ALLOCATED: Cell<u64> = const { Cell::new(0) };
        static LIVE: Cell<i64> = const { Cell::new(0) };
    }

    /// This thread's bytes allocated so far, and live now (freed elsewhere counts there)
    pub(crate) fn now() -> (u64, i64) {
        (ALLOCATED.get(), LIVE.get())
    }

    fn count(add: usize, sub: usize) {
        let _ = ALLOCATED.try_with(|a| a.set(a.get() + add as u64));
        let _ = LIVE.try_with(|l| l.set(l.get() + add as i64 - sub as i64));
    }

    struct Counting;

    // SAFETY: every method forwards to the system allocator with the caller's arguments unchanged, so its contract
    // is the system allocator's; the counting touches only const thread-locals (no allocation, no reentry)
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            count(l.size(), 0);
            // SAFETY: the caller's layout, as GlobalAlloc::alloc requires
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            count(0, l.size());
            // SAFETY: `p` was allocated by this allocator (the system's) with `l`
            unsafe { System.dealloc(p, l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
            count(new, l.size());
            // SAFETY: as `dealloc`, and `new` is the caller's valid size
            unsafe { System.realloc(p, l, new) }
        }
    }

    #[global_allocator]
    static COUNTING: Counting = Counting;
}

#[cfg(test)]
mod tests {
    // The entry's handshake against a table made here (no library): a refused one calls no table function, and the
    // table is reachable only on the entry's thread while it runs
    use super::*;
    use crate::{Ui, testing::Headless};
    use std::sync::atomic::AtomicUsize;

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    fn count() -> i32 {
        CALLS.fetch_add(1, Ordering::SeqCst);
        0
    }
    unsafe extern "C" fn start(_: *const Callbacks) -> i32 {
        count() + 7
    }
    unsafe extern "C" fn run(_: *const Callbacks) -> i32 {
        count()
    }
    unsafe extern "C" fn drop_fn(_: i32) -> i32 {
        count()
    }
    unsafe extern "C" fn act(_: i32, _: u32, _: *const u8, _: usize, _: *const u8, _: usize) -> i32 {
        count()
    }
    unsafe extern "C" fn query(_: i32, _: u32, _: *const u8, _: usize, _: *mut *const u8, _: *mut usize) -> i32 {
        count()
    }
    unsafe extern "C" fn call(_: u32, _: *const u8, _: usize, _: *mut *const u8, _: *mut usize) -> i32 {
        count()
    }
    unsafe extern "C" fn last_error(_: *mut *const u8, n: *mut usize) -> i32 {
        // SAFETY: the caller's local
        unsafe { *n = 0 };
        0
    }

    // A table of this vocabulary (statics: the library's table lives for the process too)
    const fn table_of(vocabulary: u64, wire: u32) -> Table {
        Table {
            header: Header {
                table_size: size_of::<Table>() as u32,
                wire,
                vocabulary,
            },
            start,
            run,
            drop: drop_fn,
            act,
            query,
            call,
            last_error,
        }
    }
    static OWN: Table = table_of(crate::VOCABULARY_HASH, crate::WIRE_REVISION);
    static OTHER: Table = table_of(crate::VOCABULARY_HASH ^ 1, crate::WIRE_REVISION);

    struct S;
    impl App for S {
        fn build(&self, _: &mut Ui<Self>) {}
    }

    // Both cases in one test: CALLS is the process's
    #[test]
    fn a_library_of_another_vocabulary_gets_mismatch_and_no_table_call() {
        let other = &raw const OTHER;
        // SAFETY: a table that lives for the process
        let (refused, err) = unsafe { enter(other, |v| (v.is_err(), Headless::new(S).err())) }.unwrap();
        assert!(refused);
        let Some(Error::Mismatch { library_vocabulary, .. }) = err else {
            panic!("a mismatch")
        };
        assert_eq!(library_vocabulary, crate::VOCABULARY_HASH ^ 1);
        assert_eq!(CALLS.load(Ordering::SeqCst), 0, "no table function called");
        assert!(matches!(table(), Err(Error::NotGuiThread)), "gone with the entry");

        // the control: the crate's own vocabulary reaches the table (start, then drop)
        let own = &raw const OWN;
        // SAFETY: as above
        let ok = unsafe { enter(own, |v| (v.is_ok(), Headless::new(S).is_ok())) }.unwrap();
        assert_eq!(ok, (true, true));
        assert_eq!(CALLS.load(Ordering::SeqCst), 2, "start and drop");
    }

    #[derive(Default)]
    struct Built(u32);
    impl App for Built {
        fn build(&self, ui: &mut Ui<Self>) {
            ui.text(format!("{}", self.0));
        }
    }

    #[test]
    fn a_callback_on_another_thread_is_refused_and_recorded_and_touches_nothing() {
        let rt = Runtime::new(Built(0));
        let at = std::ptr::from_ref(&rt) as usize;
        let rc = std::thread::spawn(move || fake::build_here::<Built>(at))
            .join()
            .unwrap();
        assert_eq!(rc, -1, "refused");
        assert!(stray_callback(), "recorded");
        assert!(!stray_callback(), "once");
        assert!(rt.output().is_empty() && !rt.poisoned(), "the runtime untouched");
        assert_eq!(fake::build(&rt), 0, "the control: on the GUI thread it builds");
        assert!(!rt.output().is_empty());
    }

    #[test]
    fn a_headless_app_that_outlives_the_runtime_calls_nothing_and_is_leaked() {
        let ui = fake::on_gui(|| Headless::new(Built(0)).unwrap());
        let runtime = Rc::downgrade(ui.parts().0);
        let drops = fake::DROPS.load(Ordering::SeqCst);
        let mut ui = ui;
        let p = catch_unwind(AssertUnwindSafe(|| ui.click("x"))).unwrap_err();
        let m = crate::tests::panic_text(&p);
        assert!(m.contains("this headless app outlived crymbleui's runtime"), "{m}");
        drop(ui);
        assert_eq!(fake::DROPS.load(Ordering::SeqCst), drops, "the library is not called");
        let leaked = runtime
            .upgrade()
            .expect("its runtime is leaked: the library might still hold its callbacks");
        // the test gives the leaked count back, so Miri finds no leak
        // SAFETY: the count `Link::new` took with `Rc::into_raw` for this very allocation, never released
        drop(unsafe { Rc::from_raw(Rc::as_ptr(&leaked)) });
    }

    // A library whose dump differs from the crate's in its wire revision alone (a static library built before the wire
    // changed): its hash differs, so the start refuses it before any table function, naming the fix
    #[test]
    fn a_library_of_another_wire_revision_is_refused_at_start() {
        let own = include_str!("../vocab.txt");
        let wire = own.lines().nth(1).unwrap();
        let n: u32 = wire.strip_prefix("wire ").unwrap().parse().unwrap();
        let older = own.replacen(wire, &format!("wire {}", n - 1), 1);
        assert_ne!(older, own, "the dump carries its wire revision");
        let hash = crate::generator::hash_of(&older);
        assert_ne!(hash, crate::VOCABULARY_HASH, "the hash covers it");
        let t = table_of(hash, n - 1);
        let calls = CALLS.load(Ordering::SeqCst);
        // SAFETY: a table on this stack, which outlives the call
        let err = unsafe { enter(&raw const t, |_| Headless::new(S).err()) }.unwrap();
        let Some(e @ Error::Mismatch { .. }) = err else {
            panic!("a mismatch, not {err:?}")
        };
        let m = e.to_string();
        assert!(
            m.contains("another vocabulary or wire revision") && m.contains("libcrymbleui.vocab"),
            "{m}"
        );
        // both revisions, in words, beside the hashes
        let named = format!("the library's wire revision is {}, this crate's {n}", n - 1);
        assert!(m.contains(&named) && m.contains(&format!("{hash:#018x}")), "{m}");
        assert_eq!(CALLS.load(Ordering::SeqCst), calls, "no table function called");
    }

    // The callbacks' shape is in the dump (its `callbacks` line, derived by the host from its own struct), so the hash
    // the start compares covers it: a struct that changes on the host's side changes the dump, and this crate's struct
    // must follow it - the names in order here, the size at compile time (`CALLBACKS`)
    #[test]
    fn the_dump_names_the_callbacks_this_crate_hands_over_in_order() {
        let dump = crate::generator::parse(include_str!("../vocab.txt")).unwrap();
        let ours = ["user", "build", "event", "measure", "paint", "grid", "answer", "kinds"];
        assert_eq!(
            dump.callbacks, ours,
            "the host's callbacks struct is not this crate's `Callbacks`: change both, raise the wire's revision, rerun \
             the dump into vocab.txt"
        );
        assert_eq!(size_of::<Callbacks>(), ours.len() * size_of::<usize>());
    }

    #[test]
    fn the_entry_hands_its_panic_back_and_leaves_no_table() {
        let own = &raw const OWN;
        // SAFETY: as above
        let p = unsafe { enter(own, |_| -> () { panic!("in the entry") }) }.unwrap_err();
        assert_eq!(p.downcast_ref::<&str>(), Some(&"in the entry"));
        assert!(matches!(table(), Err(Error::NotGuiThread)));
    }
}
