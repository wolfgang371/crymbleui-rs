# crymbleui-rs: reference

What each part of the crate does, in detail: the rules, the limits, and what each costs. The [README](../README.md)
is the short version. Paths are relative to the repository's root.

## The vocabulary, the wire and the replay

The derivation of crymbleui's vocabulary and its dump, the wire, and the replay of an encoded build into
crymbleui's builders (`host/`, Crystal);

## The builder and the runtime

The generator of the typed builder from the dump, and the runtime core: builds, actions, commands and the failure
path (`rust/crymbleui`); the app's start (`fn start(s: &mut State<'_, Self>)`, crymbleui's `on_start`), after which
the app rebuilds only when it wrote the state, as after an action; a recursive grid's rows of cells
(`ui.recursive_grid().rows(|g| g.row(|ui| ..))`, each element of a row one cell);

## The cross-check

A cross-check that the two halves meet: Rust builds are replayed into crymbleui and compared, pixels and drawn
text, with the same UI written in crymbleui's Crystal DSL (`tools/crosscheck.sh`);

## The library, a window, and tests without one

The static library with its one entry, the boundary between the two (`host/docs/dump_format.md`, "The boundary"),
`crymbleui::run` for a real window, and `crymbleui::testing` for tests under `cargo test` without one: the todo app
above runs both ways and shows what its Crystal twin shows. Its port (`rust/ports`) has one field the app above
lacks, `drive`, what runs at its start: the self-driving window program sets it to act on the app through timers.
The OS window is resizable unless the build asks otherwise: `ui.window("Title", 400, 300).resizable(false)`
(crymbleui's `resizable:`) is read once, when the window opens - a later build's value is ignored, and the browser
build ignores it; headless it changes nothing but the tree's first line, which then says ` not resizable` (a test's own `resize` is
an instrument and still resizes; a test in a real window opens that window as the app's would be);

## Custom widgets

Custom widgets written in Rust (`CustomWidget`, `ui.custom(w)`): an ordinary crymbleui leaf whose data is one
reactive property, measured and painted by Rust (`measure_text` and the value structs' methods answer from
crymbleui inside both); the todo app's gauge, and a badge that measures its text (`rust/ports/src/badge.rs`). Where
it has no id, the tree names it by its type (`data!` writes the name), as crymbleui names a Crystal widget by its
class;

## Composites: containers of the app's own

Containers of the app's own (`Composite`, `ui.compose(InfoCard { .. })`, crymbleui's `class InfoCard < VStack`
with its `def build`): `build` writes ONE container into its `Slot` - `at.vstack()`, `at.hstack()`, `at.flow()`,
`at.tabs()` (the builders crymbleui writes as `X.new(..)`, `attach`, `with_container`: read from its code, nothing
listed; the dump says why each other one is not) or `at.decorated(d)` (crymbleui's `DecoratedContainer`: a
`Decoration` paints under and over the children) - with its children, whose `children(..)` answer the `Placed` that
`build` returns: no element (an empty `build`), a second element or another builder does not compile (a container
without children writes `.children(|_| {})`; a `Placed` kept from another build does not compile either). A
statement (`on_closed`) inside it panics, naming why: a crymbleui container class has no `on_closed` (it is the
App's), so the app writes it in its own build. A composite places widgets and cannot set the app's hooks: Crystal's
`@app.on_closed {..}` in a `def build` has no Rust form, and an app's closure run in a composite's build panics as
any statement there - `on_closed` belongs in the app's build. A panic that leaves an element begun - out of a composite's
`build` or out of any element's block - fails the build, also when the app catches it, naming the innermost element
it left open and the composite it is in. Crystal keeps a composite whose `def build` raised under a `rescue` around
`widget InfoCard.new(..)`, with what it wrote before the raise (crymbleui attaches a composite before it builds it);
a Rust build is sent whole or not at all, and carrying a half-built element is not worth its code for what no app
relies on. In the tree it is that builder's class named by the composite (`Window/HStack/InfoCard`), as the Crystal subclass is named by its class. An argument it does
not write takes the builder's default, where Crystal's `super(..)` takes the constructor's: write it. Two composite
types of one builder are one crymbleui class: one replacing the other at one place without an id is reconciled as
the same widget (a focus inside it stays), where two Crystal classes start fresh - give them ids where that
matters (tutorial 21, `rust/ports/src/tutorial_21.rs`). The host's classes for them cost every app a little, one
without composites too: crymbleui's `HStack`, `FlowLayout`, `Tabs` and `DecoratedContainer` have a subclass each,
so their calls dispatch by type: per rebuild and its frame of the todo app +334 instructions by callgrind (0.012 %)
on a release host library, where `perf stat` sees no difference; +1,947 by callgrind and +5.1 K to +5.5 K by `perf
stat` on a debug one; a build alone is within noise (101 and 201 samples);

## Timers and the clock

Timers and a clock: `s.after(delay, |s| ..)` runs a block once, `s.every(interval, |s| ..)` again and again until
the `Timer` it answers is cancelled (`t.cancel()`; `self.every(..)` in a build too, though a timer the first build
starts never runs - headless and in a window, as in crymbleui, whose first build comes before its scheduler: `start`
is where an app starts its timers);
`crymbleui::local_time("%H:%M:%S")`
reads crymbleui's clock - the real local time in a window, under `crymbleui::testing` a held one
(2000-01-15 12:00:00 at the start) that only `advance` and the acts move, so a test of a clock reads the same on any
machine;

## Drag and drop

Drag and drop (`ui.draggable(Some(DragData::text("Note A")))`, `ui.drop_zone(&["text"]).on_drop(|s, data, pos| ..)`):
a drag type of the app's own is a struct with `impl Drag` (its `DATA_TYPE`, its text), read back in `on_drop` as
itself (`data.get::<FileDragData>()`); a drag of a widget instance, as Crystal's
`WidgetDragData.new(Button.new("Item"))`: the widget is made by an unplaced element, placed nowhere and living as long
as its build (`let item = ui.unplaced(|ui| ui.button("Item").action(|_| {}).handle());
ui.draggable(Some(DragData::widget(item)))`), and the drop tells which widget it was and of which class
(`data.widget_as::<Button>() == Some(item)`; `None` for another class, or once its build was replaced - a rebuild
during the drag leaves crymbleui's drag the instance it took, whose label it still shows. An accepted limit: after
such a rebuild `widget_as` answers `None`, where a Crystal app still holds the instance and can compare it by
identity - a handle ends with its build); the testing API holds a
drag over a widget and releases it there (`hold("src", "zone")`, `release()`); a multi-select combo box's selection
is a `BTreeSet<i32>` (`ui.combo_box_items(&FRUITS, &self.picked).action(|s, set| ..)`);

## The port sweep

The port sweep: all of crymbleui's tutorials (01 to 30) and examples, ported to Rust
(`rust/ports/src/`, each a file that mirrors its Crystal original), the todo app, the badges app, the handles app and the three matrix
apps are played by scripted acts (`rust/ports/steps/`)
and compared, at every snapshot, with what their Crystal originals show, unchanged: the same widget tree, 0
differing pixels, the same text drawn and the same images drawn, and what they print (`cargo test -p ports --test
sweep`). The sweep runs headless, where an image is laid out but none of its pixels is drawn: what tells two images
apart there is crymbleui's record of each image draw (`Headless::image_log`: the key, the bytes' size and digest,
the rect, the tint), so a wrong key, wrong bytes or a wrong tint differs; how the image's pixels look is seen in a
real window only;

## The matrix

A matrix whose data Rust holds (`Grid`, `ui.virtual_matrix(|s| &s.table)`): crymbleui's own VirtualMatrix,
pulling a cell when it comes into view; each cell is ONE element written with the builder (a text, an input, a
button, a custom widget, an `hstack` of them), so it is an ordinary crymbleui widget, and its actions get the state
as every action does - the actions the cell wrote when it was shown, kept while crymbleui shows it, as a Crystal
cell's blocks are bound to its widget. Nothing crosses on a frame that makes no cell; the structure (counts, scroll order, sizes) is
asked once a build. A table of 10,000 x 100 numbers (`rust/ports/src/prices.rs`) and tutorial 22's sheet without
its merged headers (`rust/ports/src/sticky.rs`) play in the sweep against their Crystal twins. An input cell keeps
its edit inside the grid (a `RefCell`), not in a state write: a write-back that writes the state rebuilds, and the
rebuild restarts the edit - in crymbleui itself too (`rust/ports/src/sticky_write.rs` pins it against its twin).
Merged cells are crymbleui's own answer, `Grid::cell_get_bounding_box`: every cell of a span answers the span; the
host asks a tile of 16 x 16 cells at once and keeps the answers until an action, a command block, a hook, a bound
edit or a rebuild, and refuses a span that does not hold its cell or lies past the counts, naming the cell; spans that overlap
are drawn as crymbleui draws a Crystal adapter's (both), whatever was in view before. A grid whose type does not
write it crosses once a build; crymbleui's question to it then costs a release host about 12 instructions (callgrind,
146,726 questions in 30 row scrolls, 10 page scrolls and 10 rebuilds of the 10,000 x 100 prices table: +1.8 M), a
row's scroll or a rebuild below the counters' spread (+-10 K of 69.1 M and 76.0 M). Tutorial 22's merged headers, a
block, a merge across the pinned rows and an input inside a merge (`rust/ports/src/merged.rs`) play against their
twin, with a selection across a merge and the matrix emptied and filled again.
The rest of crymbleui's adapter is the same trait, derived from the dump (each `grid` line a method, its default
crymbleui's): a commit of an edit asks `cell_assign`, a cell dragged onto another `cell_move` (each answers where
the cursor goes; the structure is asked again after it), `cell_get_name`, `cell_has_content`, `cell_natural_size`,
`cell_get_header_info` one crossing a call, a def the grid does not write asked no more until the next build (a
question it hands on to another grid's default is crymbleui's for that question only, so a grid that delegates some
cells keeps answering the others; a grid that FORWARDS a def to an inner grid that does not write it, a wrapper or a
`Box<dyn Grid>`, writes it, and pays one crossing a question for good: an idle frame one for each per-frame def it
forwards, a 14-row scroll some 164 - `cell_read` of each visible cell - where the inner grid alone pays none); a
question about a cell outside the counts (the cursor of an empty matrix) is crymbleui's default, never asked; the announcements are methods of the matrix's handle (`m.invalidate_all()`, `m.invalidate_cell(row, col)`,
true when made); the constants are `crymbleui::matrix_adapter::{DEFAULT_ROW_HEIGHT, DEFAULT_COLUMN_WIDTH}`.
The defs crymbleui asks every frame it renders the matrix are answers too, asked as it asks a Crystal adapter's:
`has_active_highlights` once an idle frame; `start_frame` and `cell_read` of each visible cell in a frame with
matrix work; `cell_highlight_alpha` of each visible cell twice a frame while a highlight is active - a fade drawn
from crymbleui's clock (`crymbleui::local_time`) moves headless with each `advance` (the merged port's block
glows); in a window it moves with the frames events and announcements bring: a fade announces a cell of it on a
16 ms timer while it lasts, as the merged port and its twin do (crymbleui's own signal, `mark_cursor_overlay_dirty`,
is a widget method no handle offers: the handles' surface is derived from setters and the adapter's announcements).
A state write needs no announcement, merges included: the build places the matrix again, and crymbleui asks the
spans of its cells anew (a Crystal adapter announces them, `invalidate_all!`, as crymbleui's contract asks; an
announcement redraws every cell, so the merged port announces as its twin does).
virtual_matrix_demo (`rust/ports/src/virtual_matrix_demo.rs`, its adapter ported beside it) plays in the sweep;

## Two-way binding

Two-way binding, crymbleui's `bind:`: `let name = ui.bind(|s| &mut s.name);` names a field of the state, and a
widget given it (`ui.text_input().bind(name)`, `ui.checkbox("Done", done)`, `ui.combo_box_items(&items, pick)`)
shows the field and writes every edit into it at once - no action, and no rebuild: what the build computed from
the field shows at the next rebuild, as in a Crystal app that binds a `Source`. The host keeps the widget's
Source across builds (by the innermost container with an id, the widget's own id, its order among the id-less
bindings of its type there, and T), so a widget with an id, or a row of a list whose rows are containers with ids,
keeps its caret and edit when rows move (`rust/ports/src/bound_rows.rs` against its twin, which keeps its own
Sources); without ids, a binding that stops being built gives the id-less ones of its type after it new cells:
give bound widgets in lists ids. Bind a field once and pass the binding to every widget that shows it: two
bindings of one field are refused by name. A field the app writes shows at the next rebuild; a binding of another
build, or in a matrix's cell, panics by name. The field
is the one place to write: where a Crystal app writes its Source, a Rust app writes the field. A write through the
widget's handle to its bound property (`set_value`, `set_checked`, `set_selected_index`) while the app's code holds
the state - an action, a timer, a hook, a mailbox's post - panics naming the widget and the property
(`TextInput "in_c"'s value is bound to a field: write the field`); its other properties take handle writes as any
widget's do. In `build` such a write is not refused: the build's writes through its handles are applied once the
build is made, so each is the build's value and reaches the field. A lens is resolved at each edit against the state then; one that panics fails the app with a message
naming its widget and its type.

## Handles

Handles to the widgets crymbleui made (`Handle<Button>`): a build's own (`let b = ui.button("B").action(..).handle();
b.set_enabled(false);`, as Crystal's `b = button(..)`) and the live tree's (`s.find::<Button>("id")`). A write
(`set_text`, `set_background_color`, every property crymbleui's classes declare, derived from its setters) takes
effect without a rebuild as a Crystal app's write of the same setter: a visual property shows in the next frame; a
read (`text()`) answers the live widget. A handle names its instance: after a rebuild, once
the widget left the live tree, or outside a callback of the app that made it, it writes nothing and reads `None`
(`rust/ports/src/handles.rs` against its twin). It is not `Send`. The tree shown is read as Crystal reads `@root`:
`self.root()` (in `build` the last build's tree, `None` in the first) and every widget of a class below a handle,
`r.find_all::<WindowPanel>()` - panels_demo counts its open panels so,
`r.find_all::<WindowPanel>().iter().filter(|p| p.closed() == Some(false)).count()` (a read answers an `Option`). The
testing API closes the window (`close()`: the app's close request) and a panel by its close button
(`close_panel("tools_panel")`).

## Closing: `on_closed`

The window's and a panel's close asked for (`ui.on_closed(|s| ..)`, crymbleui's `on_closed`): written in the
window's block, before or after the window, it runs instead of the quit (the last written wins, as in Crystal);
directly in a `window_panel`'s, instead of the panel's close (not inside a composite: see above). It is a
statement - it places no widget, and its block lives as long as crymbleui keeps it: the window's until a build sets
it again (one set by the first build only still runs after later builds, as in Crystal), a panel's until its build
is replaced. The Rust closures follow: each is dropped once crymbleui let it go, never while it runs. A build has
ONE root element among its statements: Crystal compiles a build that makes a second window and keeps the one the
build answers, dropping the other; a Rust build answers no element, so a second root is refused, naming its builder.
An unplaced element written beside the root (`let item = ui.unplaced(..)` before or after the window, as Crystal's
`item = Button.new("Item")` in `App#build`) is no second root: it places nothing, and the window stays the root.
Nor is it a root: a build of unplaced elements only is refused (a build needs a root; an unplaced element is
none), where Crystal's `def build; Button.new("Only"); end` answers that button as its root.

## The hover

The hover (`ui.on_hover_change(|s| ..)`, crymbleui's `on_hover_change`): a statement like `on_closed`, the app's
until a build sets it again, run whenever crymbleui derives the hover - every move of the pointer, and the frame after
something moved under a still pointer (a rebuild) -, not only when the hovered widget changes. `s.hovered_widget()`
answers the widget under the pointer as a handle; an element given user data (`ui.button("Save").user_data(&[
("hover_text", "Save the file")])`, crymbleui's `user_data:`) is a handle of its build, and its
`w.user_data("hover_text")` reads the pairs back in Rust - nothing of them crosses (`rust/ports/src/statusbar_demo.rs`
against its original). An app without user data pays one flag test a build. The testing API moves the pointer onto
a widget (`hover("Save")`, the steps' `hover <target>`).

## Functions crymbleui calls

A function a build hands crymbleui, which crymbleui calls for a value: a multi-select combo box's text when closed
(`.summary(|set| format!("{} of 5", set.len()))`). It gets its arguments alone, borrowed (no state: it runs while
crymbleui lays out), and only the live build's is asked (`rust/ports/src/multi_combo_box_demo.rs`). A call that
reaches crymbleui from inside it (`find`, a handle's setter) lands as it would from a Crystal proc during layout;
`after` or `every` inside it panics, naming why (a function keeps nothing).

## Themes

Themes: `Theme::set(ThemeName::Dark)` switches crymbleui's theme from `App::start`, an action, a menu item or a
timer, at once and for the whole process, as Crystal's `Theme.set(:dark)`; `Theme::current()` answers it, every
colour and constant crymbleui's `ThemeData` lists (`Theme::current().panel_background`; read only: the crate builds
no `ThemeData`). A widget whose colour follows the theme repaints at the next frame; a colour the build read keeps
its value until the next rebuild reads it again, as in Crystal (`rust/ports/src/tutorial_23.rs`, `menubar_demo.rs`).
Inside `build` the switch panics, naming why: crymbleui replays the build after it returns, so the switch would
reach the elements written before it (`cpu_monitor`'s default text colour), where in Crystal it would not. Where no
app runs (before `run`) it panics naming `App::start`, the place for an app's first theme. A headless app
(`crymbleui::testing`) starts in the light theme, whatever the app before it left; `run`'s app starts in it too
(one `run` per process). The window's background is the app's `fn app_background_color(&self) -> Option<Color>`,
read every frame as crymbleui reads a Crystal app's (`None`: the theme's), also of an app that does not write it.
`crymbleui::CRYMBLEUI_VERSION` is the version of the crymbleui the crate was made from. Not yet: a theme of the
app's own (crymbleui's `Theme.register`). The cost: the background is one crossing every frame of every app, as
crymbleui asks a Crystal app (the todo app, which does not answer it: +701 instructions per rebuild and its frame by
callgrind on a debug host library, 0.005 %, the Rust side's 99 of them; on a release host library not measured);
the theme's two calls shifted the op numbers after them, which a debug host library's linear op dispatch pays,
+174 instructions per frame of the todo app, a release host library's jump table nothing.

## Worker threads

Worker threads: `s.spawn(move |mb: Mailbox<Prices>| { let rows = fetch(); mb.post(move |s| s.table.rows = rows); })`
starts a thread (std's; its `JoinHandle` comes back) from an action, `App::start`, a timer, a hook or a post; the
`Mailbox` is `Send + Clone`, and `mb.post(|s| ..)` hands a closure over the state to the GUI thread, where it runs as
an action does - a write rebuilds, `s.quit()` quits, a panic fails the app -, the posts in their order, each once.
What a worker may touch: what it was given, and its mailbox. Nothing else of the app crosses into it - the state, a
handle, a `Timer`, the `Ui` are not `Send` or are borrowed, so moving one in is a compile error -, and crymbleui
refuses a worker: a call into it (`local_time`, `Theme::current`, `quit`) and a command with a block (`after`,
`every`) panic on the worker, naming the thread, and the reads that answer an `Option` (`find`, `root`,
`hovered_widget`) answer `None` there - crymbleui's runtime belongs to its GUI thread (a thread it did not make must
not run its code). Nothing wakes crymbleui's window loop from another thread, so while any mailbox of the app lives
the GUI thread looks into it every 10 ms (crymbleui's own timer, as a Crystal app would poll a channel): the window
loop then sleeps until the next look instead of waiting for input, so the process wakes 100 times a second and a
post, like input, waits up to 10 ms plus the loop's pass; a look that finds nothing draws no frame (about 4,000
instructions on a debug host library) and keeps what the host remembers of a matrix's merged cells (it ran none of
the app's code), and the next look after the last mailbox dropped stops looking - an app with
no worker pays nothing, one whose worker keeps a mailbox for good pays 100 looks a second for good. The queue has no
bound: a worker that posts faster than the GUI thread runs the posts grows it (post progress coalesced). A post that
panics fails the app as an action's panic does, and the posts after it in that look are dropped, never run. After
the app ended a post is dropped and never runs. A worker's panic stays its own (`join` answers it). Headless (`crymbleui::testing`), a post waits for an
`advance` of crymbleui's clock: join the worker, then `ui.advance(Duration::from_millis(10))`.

## Not yet

Not yet for handles: closing an overlay through one, a
handle in a matrix's cell, a build's own handle to a container (`.handle()` is offered on elements without a children
block: give the container an id and `find` it), a drag of a widget in a matrix's cell (no handle names a widget
there; `ui.unplaced(..)` in a cell panics by name, as `.handle()` does). A write through a build's own handle in `build` is applied after the
whole build is made, before its first frame.

Not yet in a matrix: copy and paste, a function, `on_closed`, `on_hover_change` or user data in a cell, a cell drag in
the steps language and `Headless`. Not yet elsewhere: Windows support (the release builds the showcase for Windows,
but building on Windows from a checkout is not described, and the Windows build is not checked as Linux is). A
custom widget written in Rust answers a click only, not yet:

- focus and keys, hover (enter and exit), a cursor of its own;
- theme colours: it paints with plain colours, so it does not follow a theme change;
- a natural width inside an auto-sizing matrix column (it never widens the column).
