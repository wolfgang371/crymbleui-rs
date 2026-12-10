//! Matrices: crymbleui's VirtualMatrix over data the app holds. The matrix PULLS its cells one at a time when it makes
//! them (a cell coming into view), as crymbleui's own adapters answer it; each cell is ONE element written with the
//! builder, so a cell is an ordinary crymbleui widget (a text, an input, a button, a custom widget, an `hstack` of
//! them). The structure - the counts, and the scroll order and line sizes when the grid answers them - is asked each
//! time a build places the matrix; crymbleui hears of a change, and of nothing else.
#![forbid(unsafe_code)]

use crate::Wire;
use crate::app::{Action, Slab};
use crate::wire::{get_items, get_u32};
use crate::{Reader, Ui};
use std::any::TypeId;
use std::cell::Cell;

/// A matrix's data, pulled one cell at a time when crymbleui makes the cell (crymbleui's `MatrixAdapter`), placed with
/// `ui.virtual_matrix(|s| &s.table)`: the closure finds the grid in the state whenever a cell is asked.
///
/// ```
/// use crymbleui::{App, Grid, Ui};
/// struct Table { rows: Vec<[f64; 3]> }
/// impl<S: 'static> Grid<S> for Table {
///     fn row_count(&self) -> usize { self.rows.len() }
///     fn col_count(&self) -> usize { 3 }
///     fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<S>) {
///         ui.text(format!("{:.2}", self.rows[row][col])).padding(4.0);
///     }
/// }
/// struct Prices { table: Table }
/// impl App for Prices {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.window("Prices", 640, 480).children(|ui| {
///             ui.virtual_matrix(|s| &s.table).id("prices");
///         });
///     }
/// }
/// ```
///
/// A grid's answers change through the state alone: every action that writes the state rebuilds, and the build asks
/// the structure again (a grid that changes otherwise, through a `Cell` or an `Rc` shared elsewhere, shows the change
/// in the cells crymbleui makes from then on and at the next rebuild, or once announced - below; a cell asked past its
/// new counts panics, naming them). A question about a cell outside the counts the matrix last read never reaches the
/// grid: crymbleui asks one now and then (the cursor of an empty matrix at 0, 0), and its default answers it, where a
/// Crystal adapter would be asked.
///
/// **Edits typed into a cell.** A quick-entry input fires its action on every key. A write-back that writes the state
/// rebuilds, and the rebuild makes the cell again and restarts the edit - in crymbleui itself too. Keep such edits
/// inside the grid with interior mutability (a `RefCell` of the edits, written by the action through `&self`), as the
/// sticky example does.
///
/// **Merged cells.** A cell spans others through [`cell_get_bounding_box`](Self::cell_get_bounding_box), crymbleui's
/// own answer: every cell of a span answers the span, its top-left and bottom-right cell; a grid that does not write
/// it has every cell alone, and pays nothing for it. crymbleui asks a span several times a frame for each cell in view,
/// so the host asks a tile of 16 x 16 cells at once - only cells within the counts - and keeps the answers until the
/// state may have changed: after every action, command block or hook, and at every rebuild. A span changed otherwise
/// (through a `Cell`) shows after the next of those. A span that does not hold its cell or lies past the counts is
/// refused, naming the cell: the app fails, as with a cell the host refuses. Spans that overlap (a cell of one
/// answering another span) are drawn as crymbleui draws a Crystal adapter's: both, over one another.
///
/// ```
/// use crymbleui::{Grid, Ui};
/// /// One header row over 10 x 4 numbers, its first cell spanning all four columns
/// struct Table;
/// impl<S: 'static> Grid<S> for Table {
///     fn row_count(&self) -> usize { 11 }
///     fn col_count(&self) -> usize { 4 }
///     fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<S>) {
///         let text = if row == 0 { "Quarterly figures".to_string() } else { format!("{}", row * col) };
///         ui.text(text).padding(4.0);
///     }
///     fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
///         if row == 0 { ((0, 0), (0, 3)) } else { ((row, col), (row, col)) }
///     }
/// }
/// ```
///
/// **The whole adapter.** Every method is crymbleui's `MatrixAdapter` def of the same name (`get_` and `?` dropped:
/// `scrollorder`, `sizes`, `cell_has_content`), its types crymbleui's (an `Int32` index or count is a `usize`), each
/// generated from crymbleui's adapter itself. `row_count`, `col_count` and `cell_paint` are written by every grid; every
/// other method has crymbleui's default, and a grid writes only what it answers otherwise:
/// - the STRUCTURE - [`row_count`](Self::row_count) (below 2^31: the wire's counts; a larger one panics),
///   [`col_count`](Self::col_count), [`scrollorder`](Self::scrollorder) (the order in which the lines scroll out,
///   each line once: the tail that descends to 0 stays in view, `[2, 3, .., 1, 0]` makes the first two lines sticky;
///   crymbleui's own: every line in its place) and [`sizes`](Self::sizes) (in frame heights; crymbleui's own: rows
///   [`DEFAULT_ROW_HEIGHT`](crate::matrix_adapter::DEFAULT_ROW_HEIGHT), columns
///   [`DEFAULT_COLUMN_WIDTH`](crate::matrix_adapter::DEFAULT_COLUMN_WIDTH), a size the user dragged kept) - is asked
///   each time a build places the matrix;
/// - the SPANS (merged cells, above) and the drag's box are asked a tile at a time;
/// - the WRITES - [`cell_assign`](Self::cell_assign) (an edit committed: Enter, the cursor moved on, a press elsewhere)
///   and [`cell_move`](Self::cell_move) (a cell dropped on another) - take `&self`: they write through interior
///   mutability, as a Crystal adapter writes itself, and answer where the cursor goes; after one the matrix asks the
///   structure again (and shows a change) and every span anew. A write that should rebuild the app writes the state
///   in an action instead;
/// - every other answer ([`cell_has_content`](Self::cell_has_content), [`cell_get_name`](Self::cell_get_name),
///   [`cell_natural_size`](Self::cell_natural_size), ..) is asked when crymbleui asks it, one crossing each.
///
/// A method the grid does not write costs nothing: the first time crymbleui asks it, the default answers, and the
/// matrix keeps crymbleui's own answer for it until a build places the matrix again. That default is known by a mark
/// only the crate can set, naming the type whose default answered and the method, so an answer the grid writes is
/// never taken for it - one that calls another method the grid does not write (`self.cell_get_name(r, c)` inside
/// `cell_assign`) included: only the default of the method asked counts. A method that DELEGATES to another grid's
/// (`self.inner.cell_get_name(r, c)`, `Plain.cell_get_bounding_box(r, c)`) where that grid does not write it answers
/// crymbleui's default for THAT question (that tile of spans) only: the matrix asks the method again for the next one,
/// so the cells the grid answers itself keep their answers. A method that FORWARDS (a wrapper's
/// `self.inner.cell_read(r, c)`, a `Box<dyn Grid>`) is written, so it pays one crossing a question for good where the
/// inner grid does not write it: an idle frame one for each per-frame method it forwards, a scroll of 14 rows some 164
/// (`cell_read` of each visible cell), where the inner grid alone pays none. Called from the app's own code, a method the grid does not
/// write answers crymbleui's default for it (`cell_get_name` "3,4", `cell_has_content` true, `scrollorder` every line
/// in its place, ..), as each says; `sizes` without the sizes a user dragged (they are the matrix's), and
/// `cell_natural_size` its type's `Default` (crymbleui measures the widget it makes for the cell, which no grid can).
///
/// **A matrix that leaves** (a build leaves it out) with an edit open commits it as a Crystal matrix does: crymbleui
/// asks [`cell_assign`](Self::cell_assign) as it lets the matrix go, after the build that left it out went live (or as
/// the app ends), and the host asks the grid the matrix was placed with - its lens of the build that placed it, with the
/// state as it is then (a lens that cannot find its grid any more, an `unwrap` of a grid the state let go, fails the
/// app). From the next build on, nothing crosses for it; nor at the end of an app that failed (its code runs no more).
///
/// **Announcements.** A grid that changes outside a state write (through a `Cell`) tells the matrix on its handle, as a
/// Crystal adapter calls its own `invalidate_all!` / `invalidate_cell!`:
/// `s.find::<VirtualMatrix>("prices").map(|m| m.invalidate_all())` (crymbleui's names without the `!`). A change of
/// the state needs none, merges included: every build asks the structure, and crymbleui the spans of the cells anew
/// (where crymbleui's contract asks a Crystal adapter to announce them). A fade (`has_active_highlights`) brings no
/// frame of its own in a window: announce a cell of it on a timer while it lasts (`rust/ports/src/merged.rs`).
///
/// ```
/// use crymbleui::widget::VirtualMatrix;
/// use crymbleui::{App, Commands, Grid, TextInputMode, Ui};
/// use std::cell::{Cell, RefCell};
/// use std::collections::HashMap;
/// /// A ledger whose edits the grid keeps; a commit moves the cursor a row down, "+" at the end adds a row
/// struct Ledger { rows: Cell<usize>, edits: RefCell<HashMap<(usize, usize), String>> }
/// impl Grid<Book> for Ledger {
///     fn row_count(&self) -> usize { self.rows.get() }
///     fn col_count(&self) -> usize { 3 }
///     fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Book>) {
///         let v = self.edits.borrow().get(&(row, col)).cloned().unwrap_or_default();
///         ui.text_input().value(v).mode(TextInputMode::QuickEntry).action(|_, _| {});
///     }
///     fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
///         self.edits.borrow_mut().insert((row, col), value.to_string());
///         if value.ends_with('+') { self.rows.set(self.rows.get() + 1) } // shown: the write asks the structure
///         (row + 1, col)
///     }
/// }
/// struct Book { ledger: Ledger }
/// impl App for Book {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.window("Book", 640, 480).children(|ui| {
///             ui.button("Add a row").action(|s| {
///                 s.ledger.rows.set(s.ledger.rows.get() + 1); // no state write: announced
///                 s.find::<VirtualMatrix>("ledger").map(|m| m.invalidate_all());
///             });
///             ui.virtual_matrix(|s| &s.ledger).id("ledger");
///         });
///     }
/// }
/// ```
///
/// **Every frame.** Four methods are asked as crymbleui asks a Crystal adapter's in each frame it renders the matrix,
/// one crossing each while the grid writes them (a grid that writes none pays a flag's test a frame):
/// [`has_active_highlights`](Self::has_active_highlights) once in an idle frame, twice in one with matrix work (a
/// scroll, a rebuild, an announcement); in a frame with matrix work [`start_frame`](Self::start_frame) once and
/// [`cell_read`](Self::cell_read) once per visible cell (crymbleui's change poll: its value is not shown); while
/// `has_active_highlights` answers true, [`cell_highlight_alpha`](Self::cell_highlight_alpha) twice per visible cell
/// in EVERY frame (the highlight's digest and its paint), so a fade drawn from the time moves in each frame that comes:
/// each `advance` headless; in a window a frame comes with an event or an announcement (crymbleui's
/// `mark_cursor_overlay_dirty` is not offered). The time is crymbleui's clock: [`local_time`](crate::local_time),
/// which a headless test moves.
///
/// ```
/// use crymbleui::{App, Grid, Ui};
/// use std::cell::Cell;
/// /// A changed cell glows and fades over 3 s of crymbleui's clock
/// struct Glow { since: Cell<Option<u64>> }
/// fn now_ms() -> u64 { crymbleui::local_time("%s%L").parse().unwrap_or(0) }
/// impl Glow {
///     fn left(&self) -> u64 { self.since.get().map_or(0, |t| 3000u64.saturating_sub(now_ms() - t)) }
/// }
/// impl Grid<Sheet> for Glow {
///     fn row_count(&self) -> usize { 20 }
///     fn col_count(&self) -> usize { 4 }
///     fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Sheet>) { ui.text(format!("{row}.{col}")); }
///     fn has_active_highlights(&self) -> bool { self.left() > 0 }
///     fn cell_highlight_alpha(&self, row: usize, col: usize) -> u8 {
///         if (row, col) == (2, 1) { (255 * self.left() / 3000) as u8 } else { 0 }
///     }
/// }
/// struct Sheet { glow: Glow }
/// impl App for Sheet {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.window("Sheet", 640, 480).children(|ui| {
///             ui.button("Change").action(|s| s.glow.since.set(Some(now_ms())));
///             ui.virtual_matrix(|s| &s.glow).id("sheet");
///         });
///     }
/// }
/// ```
///
/// **Not yet:** copy and paste.
pub trait Grid<S>: 'static {
    crate::grid_defs!();

    /// The grid's type as a default body names it (`default`); not written by a grid (its argument is the crate's)
    #[doc(hidden)]
    fn __grid_type(&self, _: Sealed) -> TypeId {
        TypeId::of::<Self>()
    }
}

/// The argument only the crate can write (`Grid::__grid_type`)
pub struct Sealed(());

thread_local! {
    /// The question the host asks now: the asked grid's type and the def (its place among the dump's `grid` lines)
    static ASKED: Cell<Option<(TypeId, u32)>> = const { Cell::new(None) };
    /// Set by a default body as it returns: the type whose default answered, and its def. Only a mark naming the def
    /// asked counts (a written def may call another def of its grid that is not written, as crymbleui's own defaults
    /// call others); cleared before each answer
    static MARK: Cell<Option<(TypeId, u32)>> = const { Cell::new(None) };
}

/// A default body (generated) of def `def` of grid type `G`: crymbleui's default for it (`value`), marked as that type's
/// default's as it returns, so the host answers with crymbleui's own. When the host asks this very def of this very
/// type, the mark is the answer and the value is not used: it is not made. Crate-private, so no answer the app writes
/// is taken for "not answered"
pub(crate) fn default<G: ?Sized + 'static, T: Default>(def: u32, value: impl FnOnce() -> T) -> T {
    let me = Some((TypeId::of::<G>(), def));
    let v = if ASKED.get() == me { T::default() } else { value() };
    MARK.set(me);
    v
}

/// Ask `f` (`g`'s def `def`) as the host asks it: the mark cleared first, the question named while it runs (and the
/// outer one again after: a question asked inside an answer); then who answered: None the grid; `Some(true)` its
/// type's own default (the def is not written: crymbleui's for every cell); `Some(false)` the default of another grid
/// it handed the question on to (crymbleui's for that question only)
fn asked<S: 'static, T>(g: &dyn Grid<S>, def: u32, f: impl FnOnce() -> T) -> (T, Option<bool>) {
    let me = g.__grid_type(Sealed(()));
    MARK.set(None);
    let outer = ASKED.replace(Some((me, def)));
    let v = f();
    ASKED.set(outer);
    let by = match MARK.take() {
        Some((t, d)) if d == def => Some(t == me),
        _ => None,
    };
    (v, by)
}

/// A structure answer of `g`'s def `def` by `f` into `out`: u8 0 when a default answered (crymbleui's own then), else u8
/// 1 and its value
pub(crate) fn answered<S: 'static, T: Cross>(g: &dyn Grid<S>, def: u32, f: impl FnOnce() -> T, out: &mut Vec<u8>) {
    match asked(g, def, f) {
        (_, Some(_)) => out.push(0),
        (v, None) => {
            out.push(1);
            v.put(out);
        }
    }
}

/// An adapter def's answer of `g`'s def `def` by `f` into `out` (host/docs/dump_format.md, "The adapter"): u8 0 when
/// its type's default answered (the def is crymbleui's until the next place), u8 2 when another grid's default did
/// (crymbleui's for this question), else u8 1 and its value
pub(crate) fn answered_by<S: 'static, T: Cross>(g: &dyn Grid<S>, def: u32, f: impl FnOnce() -> T, out: &mut Vec<u8>) {
    match asked(g, def, f) {
        (_, Some(true)) => out.push(0),
        (_, Some(false)) => out.push(2),
        (v, None) => {
            out.push(1);
            v.put(out);
        }
    }
}

/// A matrix adapter value as it crosses (host/docs/dump_format.md, "The adapter"): a `usize` as an `i32`, a `Vec` its
/// length and items, an `Option` a tag, a tuple its members in order
pub(crate) trait Cross: Sized {
    fn put(&self, o: &mut Vec<u8>);
    fn get(r: &mut Reader<'_>) -> Self;
}

impl Cross for usize {
    fn put(&self, o: &mut Vec<u8>) {
        o.extend(count(*self, "index or count").to_le_bytes())
    }
    fn get(r: &mut Reader<'_>) -> Self {
        let v = i32::get(r);
        usize::try_from(v).unwrap_or_else(|_| panic!("crymbleui: a matrix asked about index {v} (a host's error)"))
    }
}

macro_rules! cross_wire {
    ($($t:ty),*) => {$(
        impl Cross for $t {
            fn put(&self, o: &mut Vec<u8>) {
                Wire::put(self, o)
            }
            fn get(r: &mut Reader<'_>) -> Self {
                Wire::get(r)
            }
        }
    )*};
}
cross_wire!(u8, f64, bool, String);

// A def without a value (`start_frame`): its answer is the tag alone
impl Cross for () {
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut Reader<'_>) -> Self {}
}

impl<T: Cross> Cross for Vec<T> {
    fn put(&self, o: &mut Vec<u8>) {
        crate::wire::put_len(o, self.len());
        self.iter().for_each(|x| x.put(o))
    }
    fn get(r: &mut Reader<'_>) -> Self {
        get_items(r, T::get)
    }
}

impl<T: Cross> Cross for Option<T> {
    fn put(&self, o: &mut Vec<u8>) {
        o.push(u8::from(self.is_some()));
        if let Some(v) = self {
            v.put(o)
        }
    }
    fn get(r: &mut Reader<'_>) -> Self {
        <bool as Wire>::get(r).then(|| T::get(r))
    }
}

macro_rules! cross_tuple {
    ($($n:ident),*) => {
        #[allow(non_snake_case)]
        impl<$($n: Cross),*> Cross for ($($n,)*) {
            fn put(&self, o: &mut Vec<u8>) {
                let ($($n,)*) = self;
                $($n.put(o);)*
            }
            fn get(r: &mut Reader<'_>) -> Self {
                ($($n::get(r),)*)
            }
        }
    };
}
cross_tuple!(A, B);
cross_tuple!(A, B, C);

/// The span question (host/docs/dump_format.md, "Merged cells"; a line of wire.samples): the lens, the span def, the
/// tile's first row and column, its rows and columns
pub(crate) fn question(args: &[u8]) -> (u32, u32, (i32, i32), (i32, i32)) {
    assert!(
        args.len() == 24,
        "crymbleui: the span question is 24 bytes, not {}",
        args.len()
    );
    let r = &mut Reader::new(args);
    let (lens, k) = (get_u32(r), get_u32(r));
    let [row, col, rows, cols] = [(); 4].map(|()| get_u32(r) as i32);
    (lens, k, (row, col), (rows, cols))
}

/// The span answer of def `k` for the `size` cells (rows, columns) from `at` into `out` (host/docs/dump_format.md,
/// "Merged cells"; a line of wire.samples): u8 0 when the grid's type does not write the def (its own default answers,
/// for every cell: no other cell is asked), else u8 1 and each cell's box row by row, a cell another grid's default
/// answered (handed on) -1 0 0 0. A cell past the counts is a panic naming them, as a cell's is
pub(crate) fn spans<S: 'static>(g: &dyn Grid<S>, k: u32, at: (i32, i32), size: (i32, i32), out: &mut Vec<u8>) {
    let (rows, cols) = (g.row_count(), g.col_count());
    let defs = crate::SPAN_DEFS;
    assert!(k < defs, "crymbleui: span def {k} asked: the dump has {defs}");
    let (Ok(r0), Ok(c0), Ok(nr), Ok(nc)) = (
        usize::try_from(at.0),
        usize::try_from(at.1),
        usize::try_from(size.0),
        usize::try_from(size.1),
    ) else {
        panic!(
            "crymbleui: the spans of cells from ({}, {}) asked: no cell has a negative index",
            at.0, at.1
        )
    };
    let (r1, c1) = (r0 + nr.max(1) - 1, c0 + nc.max(1) - 1);
    if r1 >= rows || c1 >= cols {
        panic!(
            "crymbleui: the spans of cells ({r0}, {c0}) to ({r1}, {c1}) of a {rows} x {cols} grid asked: its counts \
             changed without a state write or an announcement (a grid changes through the state, and the matrix \
             follows at the next rebuild, or announces it on the matrix's handle: `invalidate_all`)"
        )
    }
    out.clear();
    out.push(1);
    let def = crate::SPAN_DEF_IDS[k as usize];
    for row in r0..r0 + nr {
        for col in c0..c0 + nc {
            let (((a, b), (c, d)), by) = asked(g, def, || {
                crate::span_of(g, k, row, col).expect("k checked against the span defs")
            });
            match by {
                Some(true) => {
                    out.clear();
                    out.push(0);
                    return;
                }
                Some(false) => out.extend([-1i32, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes())),
                None => {
                    for v in [a, b, c, d] {
                        out.extend(count(v, "span's cell").to_le_bytes());
                    }
                }
            }
        }
    }
}

/// The adapter question's answer (host/docs/dump_format.md, "The adapter"; a line of wire.samples): def `k`'s, to the
/// arguments in `r`. A def the dump lacks, or arguments that do not end where the def's do, is the host's error
pub(crate) fn answer<S: 'static>(g: &dyn Grid<S>, k: u32, r: &mut Reader<'_>, out: &mut Vec<u8>) {
    let defs = crate::ANSWER_DEFS;
    assert!(
        crate::grid_answer(g, k, r, out),
        "crymbleui: adapter def {k} asked: the dump has {defs}"
    );
    assert!(
        r.rest() == 0,
        "crymbleui: the question of adapter def {k} holds more than its arguments (a host's error)"
    );
}

/// How a build finds a grid in the state: one per matrix it places, asked whenever crymbleui asks the matrix
pub(crate) type Lens<S> = Box<dyn Fn(&S) -> &dyn Grid<S>>;

/// The event slots of the matrices' cells (host/docs/dump_format.md, "Matrices"): a cell's action, its payload the id
/// its cell's answer carried and the action's place in the cell, then the block's; and the cells that left, its
/// payload their ids
pub(crate) const CELL: u32 = 1 << 30;
pub(crate) const CELLS_LEFT: u32 = CELL | 1;

/// The actions of the cells crymbleui shows, each cell's kept under the id its answer carried (its index + 1; 0: a cell
/// without any, nothing kept) until the host says the cell left, or the next build: a cell's action is the closure the
/// cell wrote when it was shown
pub(crate) type Shown<S> = Slab<Vec<Action<S>>>;

impl<S> Shown<S> {
    /// Keep a shown cell's actions: their id, 0 when it has none
    pub(crate) fn keep(&mut self, actions: Vec<Action<S>>) -> u32 {
        if actions.is_empty() {
            return 0;
        }
        u32::try_from(self.insert(actions) + 1).expect("crymbleui: 2^32 cells with actions shown at once")
    }

    /// The action at `k` of the cell kept under `id`. One no shown cell holds, or past its cell's actions, is the
    /// host's error: it frees an id only once its cell left, and refuses an action of a cell that left (or of an older
    /// build) before it reaches Rust
    pub(crate) fn action(&mut self, id: u32, k: usize) -> &mut Action<S> {
        match id.checked_sub(1).and_then(|i| self.get_mut(i as usize)) {
            Some(actions) if k < actions.len() => &mut actions[k],
            held => {
                let why = match held {
                    None => "which no shown cell holds".to_string(),
                    Some(actions) => format!("but its cell has only {}", actions.len()),
                };
                panic!("crymbleui: action {k} of cell id {id} fired, {why} (a host's error)")
            }
        }
    }

    /// The cells that left (the payload's ids): their actions dropped, their ids free
    pub(crate) fn left(&mut self, r: &mut Reader<'_>) {
        for id in get_items(r, get_u32) {
            if id.checked_sub(1).and_then(|i| self.take(i as usize)).is_none() {
                panic!("crymbleui: a cell left under cell id {id}, which no shown cell holds (a host's error)")
            }
        }
    }
}

/// Register a matrix's lens with this build: its number, the matrices the app's builds placed before it
pub(crate) fn lens<S: 'static>(ui: &mut Ui<S>, f: impl (Fn(&S) -> &dyn Grid<S>) + 'static) -> u32 {
    let slot = u32::try_from(ui.grids.len()).expect("crymbleui: more than 2^32 matrices in one build");
    ui.grids.push(Box::new(f));
    ui.lenses_from.wrapping_add(slot)
}

/// THE LENSES of the live build and of the one before it, each with the number of its first (host/docs/dump_format.md,
/// "Matrices"): a lens is numbered by the matrices the app's builds placed before it, so it names the build it was made
/// in and is found in that build's table, never by its place in another's. crymbleui asks a matrix the live build left
/// out while it lets it go (it commits the matrix's open edit, through its adapter, as it disposes the old tree): the
/// table before stays until the next build, after which the host asks those matrices nothing
pub(crate) struct Lenses<S> {
    live: (u32, Vec<Lens<S>>),
    before: (u32, Vec<Lens<S>>),
}

impl<S> Lenses<S> {
    pub(crate) fn new() -> Self {
        Lenses {
            live: (0, Vec::new()),
            before: (0, Vec::new()),
        }
    }

    /// The number of the next build's first lens
    pub(crate) fn next(&self) -> u32 {
        self.live.0.wrapping_add(self.live.1.len() as u32)
    }

    /// A build went live with `lenses` from `first`: the live ones are the ones before it, those before them dropped
    pub(crate) fn went_live(&mut self, first: u32, lenses: Vec<Lens<S>>) {
        self.before = std::mem::replace(&mut self.live, (first, lenses));
    }

    /// The lens numbered `lens`. One of neither table is the host's error
    pub(crate) fn get(&self, lens: u32) -> &Lens<S> {
        fn found<S>((first, t): &(u32, Vec<Lens<S>>), lens: u32) -> Option<&Lens<S>> {
            t.get(lens.wrapping_sub(*first) as usize)
        }
        found(&self.live, lens).or_else(|| found(&self.before, lens)).unwrap_or_else(|| {
            let span = |(first, t): &(u32, Vec<Lens<S>>)| format!("{first}..{}", first.wrapping_add(t.len() as u32));
            panic!(
                "crymbleui: matrix lens {lens} is of neither the live build (lenses {}) nor the one before it ({}) (a \
                 host's error)",
                span(&self.live),
                span(&self.before)
            )
        })
    }
}

// A count as the wire carries it
pub(crate) fn count(n: usize, what: &str) -> i32 {
    i32::try_from(n).unwrap_or_else(|_| panic!("crymbleui: a grid's {what} of {n}: the wire's counts are below 2^31"))
}

/// The structure answer into `out`: each structure def in the dump's order (`grid_structure`), the counts first
pub(crate) fn structure<S: 'static>(g: &dyn Grid<S>, out: &mut Vec<u8>) {
    out.clear();
    crate::grid_structure(g, out);
}

/// The cell's answer at `row`, `col` into `out`: the id `keep` gives its actions (in the order they were written; a
/// line of wire.samples), then its element; `named` (the kinds whose name the app has sent) handed back, with what the
/// cell sent. A cell past the counts is a panic naming them: the host asks only cells of the counts it was given, so
/// the grid's counts changed without a state write or an announcement
pub(crate) fn cell<S: 'static>(
    g: &dyn Grid<S>,
    row: i32,
    col: i32,
    out: &mut Vec<u8>,
    named: Vec<bool>,
    keep: impl FnOnce(Vec<Action<S>>) -> u32,
) -> Vec<bool> {
    let (rows, cols) = (g.row_count(), g.col_count());
    let (Ok(r), Ok(c)) = (usize::try_from(row), usize::try_from(col)) else {
        panic!("crymbleui: cell ({row}, {col}) asked: no cell has a negative index")
    };
    if r >= rows || c >= cols {
        panic!(
            "crymbleui: cell ({r}, {c}) of a {rows} x {cols} grid asked: its counts changed without a state write or \
             an announcement (a grid changes through the state, and the matrix follows at the next rebuild, or announces \
             it on the matrix's handle: `invalidate_all`)"
        )
    }
    let mut ui = Ui::new(std::mem::take(out), named);
    let head = ui.enc.reserve();
    g.cell_paint(r, c, &mut ui);
    if let Some(why) = ui.failed {
        panic!("{why}")
    }
    assert!(
        ui.answers.is_empty(),
        "crymbleui: cell ({r}, {c}) placed a function argument (`summary:`): a cell keeps actions only"
    );
    ui.enc.patch(head, keep(ui.actions));
    *out = ui.enc.buf;
    ui.enc.named
}
