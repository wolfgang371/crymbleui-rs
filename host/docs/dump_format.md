# The dump and the streams

The dump is the vocabulary as text: `crystal run tools/dump.cr` prints it, `--hash` its FNV-1a 64 (lower-case hex).
`derive.cr` writes it from the owners' signatures; the Rust generator (`rust/crymbleui/generator.rs`) reads it,
checked in as `rust/crymbleui/vocab.txt`. No schema and no tags cross the boundary: both sides read the same dump,
and a value is written and read by its declared type alone. This file is the ONE normative place for the dump's
lines, the wire's bytes, the overload rule and the streams' framing, which both halves implement
(`derive.cr`/`replay.cr`; `generator.rs`/`src/rt.rs`) and `tools/crosscheck.sh` proves against each other. **D**
marks a rule that is chosen rather than read off the signatures.

## Lines

One item per line, fields separated by one space; a line starting `#` is a comment (the first line names the owners).
Indented lines belong to the line above them.

```
wire <n>                                       the wire's revision ("The wire's revision"), second line
callbacks <field> ...                          the callbacks the host reads, its struct's fields in order (the same),
                                               third line
version <v>                                    the crymbleui the dump was made from (`CrymbleUI::VERSION`), fourth line
struct <Name> <field>:<kind>[=<value>] ...     a value struct: its wire constructor's fields in order
  oneway <reason ...>                          it crosses toward the foreign side only ("The wire constructor"): why
  const <name> <value> ...                     a zero-argument class def returning it: its fields' values
enum <Name> <Member>=<i32> ...                 an enum: every constant, in declaration order
flags <Name> <Member>=<i32> ...                a @[Flags] enum: likewise, None and All included as Crystal adds them
call <set> <op> <name> <block> <return>        an offered def
skip <set> <op> <name> <block> <return> <reason ...>   a def not offered: the reason is the rest of the line
skip compose <name> <reason ...>               a block builder that is not composable ("Composites"): its third
                                               field a name, never an op number; the reason is the rest of the line
  arg <name> <kind> req                        a required parameter
  arg <name> <kind> opt <default ...>          an optional one; the default is Crystal source, the rest of the line
  omit <name> <type> req|opt <reason ...>      a parameter without a kind (on a call line: optional, never sent)
class <Name> <Parent|->                         a widget class a handle can be of (`-`: Widget, the root)
  prop <name> <setkind> [<getkind>]            its own property: a setter `<name>=`, and its getter's kind if read
  skip <name>= <reason ...>                    its own setter that is no property: the reason is the rest of the line
grid <form> <name> <kind> [req|opt] <arg>:<kind> ...   a def of the matrices' adapter ("The adapter"), in order, last
skip grid <name> <reason ...>                  an adapter def not offered: the reason is the rest of the line
const <Owner> <NAME> <kind> <value>            a constant of the adapter's owner with a kind ("The adapter"), last
```

- **Sets and op numbers (D).** `element` (BuilderMethods, then Host::Builders), `paint` (PrimitiveBuilder) number
  their ops from 0 each; `compose` (Host::Composites, "Composites") continues the element numbering after them: a
  composite is an element of a build. `query` (Host::Queries), `command` (Host::Commands) and `method` (value structs' defs) share
  one numbering, the boundary's `call` op. A def's op is its position in its owner's source among the owner's public
  defs, owners in the order above; a `skip` line takes its number too, so adding a kind renumbers nothing.
- **Names.** A def's Crystal name (`is_tight?`, `contains?`). A `method` line's name is `<Struct>.<def>`; an instance
  def's first parameter is `arg self struct:<Struct> req`, a class def has none. A `query` line named `<Owner>.<def>`
  is a class def of a query owner of crymbleui's process-wide state (Host::Global, "Globals": `Theme.set`), named by
  the owner's own name. A `Timer` a command answers adds its
  public defs as `method` lines too (`Timer.cancel`, its first parameter `arg self timer req`). A type's name in the dump is its
  Crystal name without `CrymbleUI::` (or `CrymbleUIHost::`) and without `::` (`Expanded::Fit` -> `ExpandedFit`).
- **Block field.** `none`; `children` (an untyped block: elements, or for paint emitters, built into the call);
  `cb(<kind>,...)` (a typed block returning Nil: an action whose payload has those kinds - on a statement, a hook: see
  "Hooks"); `ret:<kind>` (a typed block
  without inputs returning a value the stream carries: `recursive_grid`'s rows are `ret:arr:arr:el`, `unplaced`'s one
  element `ret:el`); `!` (no kind: the line is a `skip`).
- **Return field.** `element` and `compose`: the widget class (`VStack`, `ComposedVStack`), or, for `element`, `nil`
  for a STATEMENT - a host builder declared `: Nil` (`on_closed`): it places no widget, so it is never a build's root,
  a cell, or an `el` value (refused, naming it), and has neither children nor a value block - and never inside a
  composite's element (refused, naming it: what a composite's own build writes, and a crymbleui container class has no
  `on_closed`, the App has); `paint`: `nil`; the call
  sets: the answer's kind, `nil`
  for none, `!` for one without a kind; `-` where no return type is declared. On a `skip` line it can be a Crystal
  type with its spaces removed (`Tuple(Rect|Nil,Rect|Nil)`).
- **An `omit` line's type (D)** is the Crystal type as the compiler resolves it, without `CrymbleUI::` (or
  `CrymbleUIHost::`) and without spaces (`Source(Bool)`, `(Hash(Symbol,String)|Nil)`), `-` without a restriction:
  the overload rule (below) compares overloads by their parameters' types, skip lines included.
- **Defaults are documentation (D).** An `arg ... opt` default is the signature's source text; the Rust side never
  evaluates it: an unset optional is not sent and crymbleui's own default applies when the call is replayed. A
  struct field's default (`a:u8=255`) and a `const` are VALUES (evaluated when the dump is made), because Rust builds
  those natively.
- **Values (D).** Numbers as Crystal prints them: integers in decimal, a float with its point (`0.0`, `1.5e-7`,
  `Infinity`, `-Infinity`, `NaN`); `true`/`false`; `nil`. A field whose default is a number or a bool is no argument
  of the Rust struct's `new`; one whose default is `nil` is. Only these are values (what the foreign side reads as a
  literal): a field whose default is a string, a struct, an enum or bytes has no `=` (a struct's text would not be the
  value: `Color#to_s` drops the alpha), so it is an argument; a `const` is listed only when every field is a number or
  a bool, not nilable.
- **What is derived from where.** A value struct is listed when a signature (any set, any depth through unions,
  Arrays, Procs) names it; its defs then join the `method` set, which can name further structs. The signatures of
  what the foreign side ANSWERS (`CrymbleUIHost::Foreign`: a custom widget's measure takes a `BoxConstraints` and
  answers a `Size`, its paint takes a `Rect`; the comment line names it after `answers`) are read for the types they
  name only: no line is written for them. A struct's getters and
  setters of its wire fields, `initialize`, `new`, `allocate` and its constants are no `method` line (fields and
  constants are native in Rust).

## Kinds

```
kind := str | i32 | u8 | bool | f64 | span | bytes | nil | enum:<Name> | struct:<Name>
      | opt:<kind> | arr:<kind> | set:<kind> | cb(<kind>,...) | fn(<kind>,...-><kind>) | el | foreign | decoration
      | grid | drag | timer | userdata | bind:<kind>
      | <kind>~<Dropped>|<Dropped>...
```
 `bytes` is crymbleui's `Bytes` (in Rust a `Cow<'static, [u8]>`: bytes the program carries cross without a copy of
their own; bytes read are owned); `opt:` a nilable; `arr:` an Array (at most three deep); `set:` a Set (in Rust a `BTreeSet`); `cb(...)` a Proc-typed parameter returning Nil (its inputs are
the payload; never inside an Array); `fn(...->...)` a Proc-typed parameter returning a value - a FUNCTION crymbleui
calls for it (multi-select `combo_box`'s `summary:`, `fn(set:i32->str)`): its inputs and its answer are values (no
`cb`, `fn`, `el`, `foreign` or `grid` among them), it is no value itself, never inside an Array and never a call's
parameter (a call answers at once; only a build keeps a function's slot); `el` an element built in place, only inside a `ret:` block (a Widget parameter has
no kind: the foreign side holds no Crystal widget); `~` marks union members the wire drops
(`opt:struct:Color~ThemeColorRef`: a `ThemeColor?` crosses as `Color?`). `enum:` covers a flags enum too: its `flags`
line says which. `foreign` is a custom widget written by the foreign side (`CrymbleUIHost::ForeignData`, the host
builder `custom`'s): its kind and its data, which the host keeps and hands back, never reads (see "Custom widgets").
`userdata` is crymbleui's user data (the type of `Widget#user_data`, read from that getter: `Hash(Symbol, String)`,
pairs crymbleui hangs on a widget and never reads): the foreign side's own, and NOTHING of it crosses - Crystal makes
no Symbol from a string at run time. It is an element's optional argument only (`arg user_data userdata opt nil`,
without `opt:`: no tag crosses either; anywhere else it has no kind), and the foreign side gives it by closing the
element with the handle slot `0xFD` (see "Handles"): the widget becomes a place of the build's table, and the foreign
side keeps the pairs under that place for the build - a handle of it (one `hovered_widget` or `find` answers for the
same widget has the same place) reads them there, without a call. Its own slot is refused, by name. An element with a
children or rows block that takes `user_data` (none in crymbleui today) has no such argument in the crate: the host
counts an element's place when it closes, after its children's; its builder's docs name the argument "not offered".
`bind:<k>` is a BINDING, crymbleui's `bind:` parameter (`Source(T)`, T a value of kind `<k>`: a scalar, an enum or a
value struct): on the wire a u32, the binding's PLACE in its build (0, 1, .. in the order the build first places its
bindings; a place given twice is one binding, of one kind). It is an element's argument only - never a call's, a
statement's, a value inside an Array or a Set, a payload or an answer - and, optional, `opt:bind:<k>` (a text input's
`bind`). See "Bindings".
`decoration` is a decorated container's paint written by the foreign side (`CrymbleUIHost::ForeignDecoration`, the
composite builder `decorated`'s): the kind of its background's paint and its data (see "Composites").
`grid` is a matrix's data held by the foreign side (`CrymbleUIHost::GridLens`, the host builder `virtual_matrix`'s
adapter): the foreign side's name of the build's lens to it (see "Matrices"). `drag` is crymbleui's
`DragData` (`draggable(data:)`, a drop zone's `on_drop`): crymbleui's `TextDragData` crosses as itself (its own tag:
told apart by the wire, never by the type a drag names); crymbleui's `WidgetDragData` (a drag of a widget instance)
by its widget's handle (see "Handles": into a build, a handle of the build being written, made before it in the
stream - an unplaced element's -; back in an action's payload, the widget's place in the live table, with its type and
text); any other drag by its type and text, and the bytes of a drag type of the foreign side's own, which the host
keeps in an ordinary `DragData` (`CrymbleUIHost::ForeignDragData`) and hands back, never reads; any other crymbleui
`DragData` crosses with none. `timer` is crymbleui's `Timer`, a running
timer of the app: what a command answers whose block runs again (`every`), and the receiver of its own defs
(`Timer.cancel`); nothing else carries one. It crosses as a handle of the host's own, under which the app keeps the
`Timer` it answered (its scheduler and its id stay in the host): a handle names a timer of that app alone - handles are
unique in the process - and a call on a handle the running app did not answer (an ended app's, one cancelled before)
is refused and stops nothing. A def that ends the timer (`cancel`: read from the def, whose body cancels it in its
scheduler) takes its handle out, so after it the handle is refused; a def that ends nothing keeps it. The app's end
cancels the timers it still keeps.

**The wire constructor (D):** the public `initialize` (no splat) each of whose parameters is EITHER a field - a
public getter of its name and of its declared type exists, and the type is wired: a scalar (`str`, `i32`, `u8`,
`bool`, `f64`), `bytes`, an enum or a value struct derived already, each also nilable - OR optional without a getter
of its name (omitted: its default applies); one field at least. Among several, the one whose parameters are all
scalar fields (`Rect(x, y, width, height)`, not `(position : Vec2, size : Size)`); still several, or none: the struct
has no kind, and a `skip` line says so. A struct line lists the fields in order; a value is written through the
getters it is read into (`Vec2(x, y : Float64)`, not `(x, y : Int32)`) and built BY NAME, so an omitted parameter
keeps its default. **A struct with an omitted parameter crosses toward the foreign side only** (crymbleui's
`ThemeData`, whose `all_colors` has no getter): built from the wire it would lose what that parameter held. So a
parameter, a block's value or a property that would carry one TO crymbleui has no kind there (an `omit`, a `skip`,
naming why), a def called on one too (its `self`); its answers and an action's payload carry it. A struct with a
field of such a struct is one too. Its struct line is followed by `  oneway <reason>`: the foreign side reads its
fields and builds none of its own (the crate: no constructor, and no struct literal outside the crate). Structs whose fields lead back to them (each waits for the next one's kind; a
field of the struct's own type too) have no kind, and each one's reason names the cycle from itself (`A -> B -> A`); a
struct with a field of a struct that has no kind has none either, and its reason names the field and why. A field is read and written through the getter of its parameter's NAME: the
rule sees names and types, not meaning, so a getter that answers other than what its parameter took (`value` returning
twice the `value` given) changes the value on every round trip.

## The wire

Little-endian. A value by its kind:

```
str        u32 byte length, then the UTF-8 bytes
i32 u8     4 / 1 bytes
bool       1 byte, 0 or 1
f64        8 bytes, IEEE 754
span       i64 nanoseconds (a Crystal Time::Span, a Rust Duration)
bytes      u32 length, then that many bytes (refused when the rest cannot hold them; the host keeps a copy: the stream
           is borrowed)
enum:<N>   the member's i32 value (a flags enum: the i32 of its bits)
struct:<N> its wire constructor's fields in order, each by its kind (an omitted parameter is not on the wire)
opt:<k>    u8 0 (nil), or u8 1 and the value
arr:<k>    u32 count, then each item
set:<k>    u32 count, then each member once, in any order (the foreign side writes them ascending, crymbleui in its
           set's insertion order: nothing crymbleui shows depends on it); a member read twice is refused
drag       u8 0 and its text as str: crymbleui's TextDragData (it crosses as one, both ways); or u8 1, its data_type as
           str, its display_text as opt:str, u32 length, then that many bytes (the foreign side's; none for
           crymbleui's other drags); or u8 2, a WidgetDragData: u32 generation, u32 index (its widget's handle), and
           from the host then its data_type as str and its display_text as opt:str. In a build the handle must be the
           build's own, made before it (refused otherwise, and in a matrix's cell or a call: no handle names a
           widget there)
cb(...)    u32 slot (see the streams); the payload crosses back by the block's input kinds
fn(...)    u32 slot in the build's function table (see the streams); asked through the `answer` callback
foreign    u32 kind, its label (what names it where it has no id: u8 0, none; u8 1 and a str, the widget's own; u8 2
           and a str, its kind's name, which the host keeps for the kind; u8 3, that name, sent before), u32 length,
           then that many bytes of data. The host writes 0 or 1
decoration u32 kind (its background's paint; kind + 1 paints its foreground), u32 length, then that many bytes of data
grid       u32 lens: the foreign side's name of it, handed back in each question (the crate: 0, 1, .. in the order its
           builds place matrices, a build's on from the last build's)
timer      u32: the handle the running app keeps the timer under
```

A Rust enum is `#[non_exhaustive]`, so a member crymbleui adds breaks no application's compile.

## The overload rule (D)

A Rust method stands for one or more overloads of a name. The rule looks at all of a name's overloads in the dump,
`skip` lines included, and at the names of all the owner's defs; source order never matters. **A name is a function of
the lines alone, a `skip` line counting as a `call` line:** a parameter's type is compared as the dump writes it (a
kind with the union members it drops, or an `omit` line's type), never by whether it has a kind. So a kind the host
adds later renames nothing and makes nothing collide that did not collide before: a published Rust name keeps its
meaning; the line only starts to generate its method.

1. **Same required parameters** (names, types, order): one method, its setters the union. When its arguments close,
   the Rust method picks the overload that covers the setters given (a block counts as a setter) and writes that
   overload's op and slots; the host replays plain ops and never chooses. An overload covers when its parameters
   include every setter given and every action block it requires is given (`children` never: an empty list is
   written). None covers: the build panics naming the signatures (the application's failure); the host refuses such
   a stream too. Two cover: the generator fails. A block with no empty value (`ret:el`: zero elements are no widget)
   is no setter but the method's last argument, so leaving it out does not compile (`ui.unplaced(|ui| ..)`); the
   generator takes it only on a method with no optional parameter and one overload, and fails naming it otherwise.
2. **Same count, same types but at one position, pairwise different there** (`Int32`/`UInt8`): one method generic
   over a generated sealed trait `<Element>Value`; the element type carries the variant, so a setter only one variant
   has exists only there. Their Rust types must differ too (`i32`/`u8`); two that are one Rust type (`Color?` and a
   `ThemeColor?` whose other member the wire drops) fail the generator. A string position takes `&str`, `String` and
   `&String` (`Array(String)`: `&[&str]`, `&[String]`), one impl each.
3. **Otherwise** the fewest required parameters keep the name (a tie fails the generator); each other overload is
   `<name>_<p>`, `p` its first required parameter the base lacks (at a rule-2 position with different names: those,
   sorted, joined by `_or_`). **When that is the name of another def of the owner** (any line, `call` or `skip`), the
   next required parameter the base lacks joins it, `<name>_<p>_<q>`, and so on: `BoxConstraints#constrain(width :
   Fixed, height : Fixed)` is `constrain_width_height`, since `constrain_width` is a def of its own. Rust keywords
   become raw identifiers; `self`, `Self`, `super` and `crate` take a trailing `_`.

**A collision fails the generator, naming both:** two covering overloads, a tie, two names alike (two derived ones, or
two defs alike in Rust), a derived name with no parameter left to join, two types of rule 2 that are one Rust type, an
optional parameter named as its block's setter (`children`, `rows`, `action`: the block's setter is known by the
block's kind, never by its name; this one fails naming the builder and the parameter). It
is checked over every line, `skip` lines included, so it fails the dump in which it first exists, never a later one in
which a kind is added: the one place a new crymbleui can need a human. A name all of whose overloads are `skip` lines
is reserved: it generates nothing yet.

**Two accepted limits:** besides that, a new crymbleui can change what an existing Rust call runs without a compile
error in two ways, stated here and not engineered around. (A) An integer overload added beside a float one under the
same name (`f(x : Float64)`, then `f(x : Int32)`) makes the method generic by rule 2. An integer argument, a literal
`ui.f(3)` included, then runs the new def, as a literal re-dispatches in Crystal. (B) A def removed or renamed whose
name a derived name had stepped over frees that name for the stepped def: with `f_b(x, y)` gone, `f(b, c)` is `f_b`
instead of `f_b_c`. An old call `ui.f_b("x", "y")` of the same arity and types then compiles against `f(b, c)`.

- **Classes and properties (D).** The classes: each one an `element` line returns, and each class above it up to
  `Widget`, in the order met (a class's number is its place among the `class` lines). A class's setters: its OWN public
  one-argument setters `x=(v : T)` (not an ancestor's) and those of the modules it includes itself (a name the class
  defines is the class's). Each is a property when its restriction resolves and has a value kind - no `cb`, `el`,
  `foreign`, `grid` or nil kind, so no Proc setter; the getter is `x`, else `x?` (`enabled?`), of the nearest of the
  class and the classes and modules above it that defines one (an override of a setter keeps the getter above), with its
  own kind (a theme colour is set as `opt:struct:Color~ThemeColorRef` and read as `struct:Color`). There is none when no
  class of the chain defines one, and none when that one, or one a subclass defines itself, is not public, has no return
  type that resolves outside its class, or (a subclass's) returns a type the nearest one's does not cover: a read calls
  whichever of them the widget's class reaches. Any other is a `skip` line with why: no restriction, one naming a type
  only its class's scope knows, a type without a value kind, two setters of the name (an overload: a handle's one
  `set_x` could not say which), or a setter of the name above the class that takes another type or a type only its
  class's scope knows (a Crystal overload too, as far as the dump can tell: the class's handle keeps the one above). A
  property's number is its place among all `prop` lines. Nothing is listed by hand: a setter crymbleui adds is a
  property or a `skip` of the next dump. The crate gives each class one set of methods over its whole chain, the nearest
  definition of a name winning, so no name and no redefinition in crymbleui's classes stops the generator.

## Handles (D)

A handle names one widget instance: (a generation, an index) - the live build's generation (each build that goes
live is one more) and a place in that build's table. A handle is valid while its generation is the live one AND
the widget lives: it is in the live tree (crymbleui's `dead?` and `in_live_tree?`: not a closed overlay, a released
tree, a cell a matrix let go), or it is one of that build's UNPLACED widgets (`unplaced`: made in a container that
adopts nothing, as Crystal's `Button.new(..)`, it lives as long as its build: the build's table holds it, handle or
not, until the next build's table replaces it - a drag in progress keeps what it took; a table's sweep keeps it; a
matrix's cell, made outside every build, refuses an unplaced element); a write or read
through an invalid one does nothing and answers so - so does one whose index
the table has not, or whose widget is not of the property's class (a handle the foreign side holds from another app:
the foreign side checks its own, the host never trusts it). A place is never given twice; `find` lets go of the
table's widgets that left the live tree whenever the table has doubled since it last looked, so the table holds at
most about twice the live widgets found, however many a matrix makes anew without a build. This rests on crymbleui's
model as it is: a widget that left the live tree (disposed, released, a cell a matrix let go) never comes back - a
reopened popup, a cell shown again, a rebuild all make new instances. Were crymbleui ever to bring one back (an adapter
that hands the same cell out again), a handle of it would answer as the table stands: valid again while its place is
listed, `false` and none once a sweep let go of it - so it would depend on unrelated finds; find it again instead.

- **A build's handles.** An element with the setter slot `0xFD` (no value; before its 0xFF) enters its widget into
  the build's table when its block is done (post-order: the order the elements close); a matrix's cell refuses it.
  A write through one of them in `build` (Crystal's `b.enabled = false` right after `b = button(..)`) is sent AFTER
  the build's root and the statements after it, behind u16 0xFFFF - u32 index, u32 property, the value by the
  setter's kind, in the order made - and replayed once
  the whole tree is made, before the build goes live, so it shows in the build's first frame. Where in the build it
  was made does not matter: no builder of crymbleui reads a property of a leaf widget it was handed but its id (the
  duplicate-id warning), so a write through such a handle changes nothing a later builder sees but that warning. An
  index the build has not made, and a property not of the handle's class, are refused.
- **The handle calls** (the boundary's `call`, ops reserved beside the dump's numbering): `0x8000_0000` find - str id,
  u32 class; answers u8 0, or u8 1, u32 generation, u32 index (the live tree's widget of the id when it is of the
  class; the LIVE table gains it once: found again, the same place). `0x8000_0001` set - u32 generation, u32 index,
  u32 property, the value by the setter's kind; answers u8 1 written, 0 not (an invalid handle). `0x8000_0002` get -
  the same head; answers u8 0 (invalid), or u8 1 and the value by the getter's kind; a property without a getter is
  refused. `0x8000_0003` root - no arguments; answers as find does: the live tree's root (crymbleui's `@root`; in
  `build` the last build's tree, as there), none before a build is live. `0x8000_0004` find_all - u32 generation, u32
  index, u32 class (find's head with a class in the property's place); answers u32 count, then each u32 index (of the
  receiver's generation): crymbleui's `Widget#find_all` on the handle's widget with the class test - the widget itself
  first when it is of the class, then its subtree depth first - each entered into the live table once (found again,
  the same place; the table's sweep bounds it as find's does); count 0 through an invalid handle. `0x8000_0005` is - find_all's head; answers
  u8 1 when the handle is valid and its widget of the class (crymbleui's `as?`: a drop's widget read as a class), else
  0. `0x8000_0006` hovered_widget - no arguments; answers as find does: crymbleui's `App#hovered_widget`, the live
  tree's widget under the pointer (in `build` the last build's, as there), entered into the live table once - an
  element the build entered (its handle slot: `.handle()`, user data) answers the place the build gave it -, none when
  the pointer is over nothing or nowhere yet. `0x8000_0007` announce - an announcement on a matrix ("The adapter"). A call needs the
  running app (an action, a command block, `build`). The crate answers false, none and no widgets itself, without a
  call, for a handle outside a callback of the app that made it (another app's, an ended app's), and for a read or a
  find_all through a handle of the build being written.

## The streams

Every value by its kind as "The wire" has it. **Every stream is checked whole before anything of it runs:** a
stream that does not decode is refused with a message naming the byte, and nothing is built.

- **An element (D):** u16 op; its required parameters' values in order; then setters - u8 slot (the parameter's
  0-based index in the call line; a `cb` block's slot is the parameter count) and the value by the parameter's kind -
  until u8 0xFF; then its block: `children` - elements until u16 0xFFFF (always written, empty or not); `ret:` - the
  value. A setter of an `opt:` parameter carries the nil tag like any `opt:` value (u8 1 + value, or u8 0 for an
  explicit nil); so does an optional `opt:cb(...)`: u8 1 + u32 slot. A `cb` block or parameter is a u32 slot in the
  build's handler table (bit 31 set: a slot outside every build, a command block's). A setter given twice:
  the last applies (D: a Rust builder's `.id(a).id(b)`). Refused: a slot the op has not (a required parameter's
  included), a required `cb` block not given (a `children` block is never missing: its list is written, empty or
  not), blocks nested deeper than 1,000. A `fn` parameter is a u32 slot in the build's FUNCTION table, an index space
  of its own (0, 1, .. as the build registers them); refused in a matrix's cell (a cell keeps actions only).
- **A statement (D):** written as an element, in place among its block's elements; it places no widget and answers no
  handle. Its `cb` block is a HOOK, a slot in the hook space (bits 31 and 30 set: `0xC000_0000 | i`), see "Hooks".
- **Plain ops (D).** The stream names the overload it replays. A Rust method that merges overloads (the overload
  rule's case 1) writes the op and slots of the one that covers the setters given; the replay never chooses.
- **A build:** statements (the app's, as Crystal's `App#build` may write `on_closed` before and after its window)
  and unplaced elements (a `ret:el` op: as Crystal's `item = Button.new(..)` there, placed nowhere and no root)
  around ONE root element (a second is refused, naming its builder; statements alone are refused): Crystal compiles a
  build that makes a second window and keeps the one the build answers, dropping the other; a foreign build answers
  no element, so it has no element to drop. Then, only when the build writes through its handles, u16 0xFFFF and
  those writes ("Handles") until the stream ends; the marker with no write after it is refused. Before them, only when
  the build placed bindings, u16 0xFFFE, a u32 count and each binding's value by its kind, in place order
  ("Bindings"). No element or emitter op reaches 0xFFFE (the derivation refuses one), so the markers, like a block's
  END, are never ops.
- **A paint list:** emitter ops until the list ends (no END marker at the top; a `children` block inside, `clipped`,
  ends with u16 0xFFFF).
- **A call's arguments (D):** as an element's, without the op (the op is the `call` function's): required values (a
  method's receiver `self` first), setters until 0xFF; then nothing else. The Rust side sends no optional parameter
  of a call (it offers none: crymbleui's defaults apply) but a command's block. **Its answer:** the return kind's
  value; nothing for `nil`.
- **A command's block, once or again (D):** a command with a block that answers nothing runs it once (`after`); one
  that answers a `timer` may run it again, until that timer is cancelled (`every`). The answer tells them apart, not the
  name: a block that may run again must be kept until its timer stops, and only the timer can stop it. crymbleui's
  `App#after` answers a `Timer` too; the host's `after` answers nothing (an `after` block is not cancelled from the
  foreign side), and the day it answers the timer this rule must change with it. A timer cancelled from inside another
  command block may still run in the same pass of crymbleui's scheduler (it takes the due timers off its queue before
  it runs any): the foreign side keeps such a block until a callback that is no command block comes. In a headless
  session `local_time` (Host::Queries) answers a held local wall time, 2000-01-15 12:00:00 in the machine's zone at
  the session's start, moved by crymbleui's clock alone; in a window the real one.
- **An action's payload:** the block's input kinds in order, no terminator. The event answers "rebuild"; the host
  refuses an action of an older build before it reaches the foreign side (`GenApp#fire_slot`'s generation check), a
  command block (bit 31) belongs to no build and fires once (FnOnce in Rust, freed when it fires), or, a repeating one,
  until its timer is cancelled (FnMut in Rust, freed by the cancel). The slot
  `0xFFFF_FFFF` is the app's start (crymbleui's `App#on_start`: once, before the first frame, no payload), where the
  foreign side's `start` runs and can ask for its first timers; no command block has it. A command block's slot is
  `0x8000_0000 | i` with `i` below 2^30 (bit 30 clear): the hook space is beside it.
- **A function's answer (D):** crymbleui calls a function whenever it needs the value (a layout of the closed box);
  the host asks the foreign side through the `answer` callback with the function's slot and its inputs encoded by
  their kinds, no terminator, and reads the answer as the output kind - an answer that does not decode, or has bytes
  after the value, is refused naming the slot, and poisons the app. Only the live build's functions are asked: one of
  an older build is refused (`GenApp#answer_slot`'s generation check; crymbleui carries no `summary` across a
  rebuild). A function gets its inputs alone: no state is lent, and no action runs inside it; a call it makes into
  crymbleui (a handle's `find` or setter) lands as it would from a Crystal proc during layout, and the Rust side
  refuses a command with a block inside it (`after`, `every`: a function keeps nothing).

## Bindings (D)

A binding is crymbleui's `bind:` - a `Source(T)` the widget adopts as its value cell and writes at each edit - across
the boundary. The foreign side keeps the value (a field of its state); the HOST keeps the Source:

- **The build** names each bound element's binding by its place (`bind:<k>`, a u32) and sends the values after its
  root and statements: u16 0xFFFE, u32 n, n values by their places' kinds - only when it placed one. Refused, naming
  it: a place that skips one (the places are numbered as first placed), a place at or past 2^29 (what the event slot
  carries), one place of two kinds, a count that is not the number of places, values with no binding, bindings with
  no values, a second section, and a binding in a matrix's cell (a cell is made when crymbleui asks, outside its
  build: no Source is kept for it).
- **The Source** of a binding is crymbleui's own plain `Source(T)` (no subclass: crymbleui's Sources stay one type),
  kept across builds by its KEY: the id of the innermost container with an id around the element that first places it
  in the build, the element's own id, the binding's ordinal among the build's bindings of that container, own id and
  T placed before it, and T. The build's value is written into it WITHOUT an event (crymbleui's `set`, its equal write
  telling nobody: a widget shows a changed value at once, and the caret, selection and edit of an unchanged one stay);
  a key the build places anew gets a new Source; a key the live build no longer places is dropped when that build goes
  live, and every key when the app ends. An element with an id keeps its Source wherever it moves in its container,
  and a list whose rows have ids keeps each row's Sources when rows are inserted, removed or moved. An id-less
  element's binding is keyed by its order: one that disappears shifts the ordinals of the id-less ones of its T after
  it under the same container (not those of another T, nor any with an id): they get new Sources, with their build's
  values (crymbleui's guard warns when that repeats on two rebuilds). Ids avoid it.
- **A bound write** - any changed `set` of a kept Source: a keystroke, a click, a pick, a write through the widget's
  handle - is seen by a watch of the host's (a crymbleui `Cached(Bool)` that reads the Source, its `on_dirty` hook)
  and is an EVENT at slot `0x6000_0000 | place` (bits 30 and 29: beside the cells' `0x4000_0000 | i` and the hooks'
  `0xC000_0000 | i`), the place the binding has in the build that placed it last, its payload the value by its kind.
  The foreign side writes the value into its field and answers 0: the widget shows it already, so nothing rebuilds;
  the event ran the app's code (it wrote the state), so a matrix's span tiles are dropped as after an action. A
  write that lands while the foreign side's own code holds its state (a write through the widget's handle in an
  action, a timer, a hook, a post or the build) is the foreign side's to refuse: its field is the one place to write
  (the Rust crate panics naming the widget and the property). A Source no live build keeps tells nothing.

## Hooks (D)

A statement's block is a hook: crymbleui keeps it, not the build, so it can run after its build was replaced. The host
learns whose it is from what crymbleui did with it, not from crymbleui's rule: when a field of the app now holds the
Proc the replay handed over (`App#on_closed` outside a panel: `@close_callback`) it is the APP's, kept until that
field is set again - the hook it held before is left at once; otherwise a widget's (`on_closed` directly inside a
`window_panel`'s block: the panel's), left when the next build goes live (crymbleui carries no panel's block across a
rebuild). The host fires a hook with no generation check: crymbleui runs only what it holds. A hook the host let go
that crymbleui runs anyway is refused, naming the hook and its statement, and poisons the app: crymbleui then keeps that
statement's block somewhere the host does not look (a field of another type, a wrapper around the block), and the host
filed it as its build's widgets'. When a build goes live,
the hooks left since the last tell go to the foreign side in ONE event, slot `0x4000_0002`, payload `u32 count`, then
that many hook slots; the foreign side drops their blocks (it answers 0: no rebuild) - a hook running when it is told
is dropped once it returns. A build that leaves nothing sends no event: an app without statements never sees one. The
app's end drops every hook on both sides. `on_hover_change` is such a statement (`App#on_hover_change`:
`@hover_change_callback`, the app's): crymbleui runs it whenever it derives the hover - every move of the pointer, and
the first frame after something under a still pointer moved (a rebuild, a layout, a scroll, the wheel reporting the
pointer elsewhere) -, not only when the hovered widget changes; its payload is empty, and `hovered_widget` tells which
widget it is.

## Globals (D)

crymbleui keeps some state for the whole process, which a Crystal app reads and sets through class defs of
crymbleui's modules from anywhere: its THEME (`Theme.current`, `Theme.set(:dark)`). Each such module is a query owner
of the host under `Host::Global` (`Global::Theme`): its class defs are `query` lines named `<Owner>.<def>`, and the
crate makes them associated functions of a type of the owner's name, which nothing constructs (`Theme::set`). They
are answered outside every callback too (on the GUI thread: between a test's acts). A name of the
owner's that a value type has is refused by the generator.

- **`Theme.current`** answers `struct:ThemeData`: crymbleui's own struct, derived as every value struct is - its name,
  then every colour and constant crymbleui lists (`ThemeData::COLOR_FIELDS`, `CONSTANT_FIELDS`), in order: a colour
  crymbleui adds is a field of the crate after the dump alone. It crosses toward the foreign side only (its
  constructor's `all_colors` has no getter): a foreign app registers no theme of its own.
- **`Theme.set`** takes `enum:ThemeName`: a name of crymbleui's theme registry (`Theme.available`), which crosses as
  its place there. Crystal names a theme by its Symbol and makes no Symbol from a string at run time, so the dump lists
  the registry when it is made, `enum ThemeName light=0 dark=1`; a place past it is refused (`2 is no ThemeName
  (light=0, dark=1)`). The switch is crymbleui's, at once and for the process: a widget whose colour follows the
  theme repaints at the next frame, a colour a build read from `Theme.current` keeps its value until the next build
  reads it again. Inside a build it is refused, naming it (`Theme.set belongs in a callback or in start, not in
  build: ...`): crymbleui replays a build after the foreign side returns it, so a switch written inside it would reach
  the elements written before it (a builder default that reads the theme, `cpu_monitor`'s `text_color`, is evaluated
  at the replay), where in a Crystal build it would not; no example or tutorial of crymbleui switches it in a build.
  The Rust crate refuses every Globals def that answers nothing (a write of the process's state) inside a build before
  it crosses, with a panic in the same words naming its Rust name (`Theme::set`). A headless start resets the theme to
  light (crymbleui's fresh globals); `run` keeps it.

## The background (D)

crymbleui asks an app its window's background every frame (`App#app_background_color : Color?`, nil: crymbleui's -
the theme's `app_background` in a window, white headless). The host asks the foreign side through the `answer`
callback at the reserved slot 0xFFFF_FFFF (`Host::BACKGROUND`), no arguments; the answer is an `opt:struct:Color`
(refused when it does not decode or has bytes after it, as a function's), or NO bytes: the foreign app does not answer
it - it keeps crymbleui's default and the host asks it no more. Callbacks without an answer function answer none, and
an ended or a failed app is asked nothing (none). It is not a function's answer (the `answers` counter does not count
it). The Rust crate answers always (`None` crosses as nil): its app is asked every frame, as crymbleui asks a Crystal
app, so an answer may turn from crymbleui's own to a colour at any frame.

## Merged cells (D)

crymbleui asks a VirtualMatrix's adapter the span of a cell - the cells it merges with, `{ {r0, c0}, {r1, c1} }` -
several times a frame for each cell in view (800-2,700 calls a frame while it scrolls, none idle). Which adapter
defs are such a question is derived, not listed ("The adapter"): each `grid span` line; a def's number is its place
among them.

The host asks a TILE at a time: the `answer` callback at the reserved slot 0xFFFF_FFFE (`Host::SPANS`; the crate
hands out no function slot at it), its arguments u32 lens (the grid's, as a cell's), u32 def, i32 row, col, rows,
cols - the tile's first cell and its size, 16 x 16 cells clipped to the counts (`spansask`), so no cell past them is
asked; a cell outside the counts (crymbleui asks the cursor's, 0, 0, of an empty matrix) is crymbleui's default,
never asked. The answer is u8 0: the foreign grid's TYPE does not write the def (`spansnone`: crymbleui's default for
every cell of the matrix until a build places it again; whether a def is written is the same for every cell, unlike
an answer); or u8 1 and each cell's box row by row, four i32 r0, c0, r1, c1, a cell the grid hands on to another
grid's default -1 0 0 0 (`spansanswer`: crymbleui's default for that cell). The host keeps the tiles (at most 256 a
def) until the state may have changed - after every event that runs the app's code, a bound write's included ("Bindings": it
writes a field of the state; an event the foreign side answers
2, none of the app's code ran - a worker's mailbox tick that found nothing queued -, keeps them), and when a build places the
matrix - and answers crymbleui from them. Each tile is checked whole before it is used, and refused (the app fails,
as for a refused cell) when it does not decode, or when a box does not hold its cell or lies past the counts; the
refusal names the cell and its box. Spans that overlap are answered as given, as crymbleui takes a Crystal
adapter's: it draws both (a check could see only the tiles kept, so whether it refused would depend on what was in
view before). The `spans` counter counts the tiles asked. The Rust crate generates a `Grid` method per line, whose
default body marks the question answered by its grid type's default.

## The adapter (D)

crymbleui's matrix adapter - `HeaderlessMatrixAdapter` and the `MatrixAdapter` it includes, the first def of a name
in that order - is offered whole, each public def by its shape (`GridAdapter.adapter_defs` in matrix.cr), one `grid`
line each in the defs' order: `<form> <name> <answer kind>`, a structure def's `req` (abstract: the app must write
it) or `opt`, then each argument `<name>:<kind>`. The kinds: `i32`, `u8`, `f64`, `bool`, `str`, `arr:<kind>`,
`opt:<kind>` (a nil tag), a tuple `(<kind>,..)` (a Tuple's or a NamedTuple's members in order), `el` (the cell's
element), `nil` (none). Forms:

- not offered (a `skip grid` line with why): a `_`-prefixed def (crymbleui's own) and a property (`x` with `x=`:
  the matrix's state);
- `announce`: a def ending in `!` (`invalidate_cell!`, `invalidate_all!`). The foreign app makes it on a matrix's
  handle: the handle call 0x8000_0007 `announce(generation, index, def, args..)` (`announce`: the head of a set, the
  def's number among the `announce` lines in the property's place, then the arguments), answering u8 1, or 0 when the
  handle is not valid or its widget is no matrix over a foreign grid (nothing announced). The host drops the matrix's
  spans, marks its structure stale for a def without arguments (asked again when crymbleui next reads it, outside the
  callback that announced), and calls the def;
- `cell`: a def answering a widget (`cell_paint`, the `grid` callback, "Matrices");
- `structure`: a def without arguments that answers a value and is no predicate (`row_count`, `col_count`,
  `get_scrollorder`, `get_sizes`): the structure answer ("Matrices") holds them in this order, an `opt` one behind a
  tag (0: crymbleui's own). A predicate (`?`) or a def without a value is an `answer`: crymbleui may ask it every
  frame (`has_active_highlights?`, `start_frame`), and asking per call is right for any def;
- `span`: `(row, col)` whose default answers the cell alone, `{ {row, col}, {row, col} }`, or calls such a def with
  its arguments (`cell_get_drag_bounding_box`): asked a tile at a time ("Merged cells");
- `write`: a def whose default answers two of its arguments, `{row, col}` (where the cursor goes: `cell_assign`,
  `cell_move`): an answer as below, after which the host drops the matrix's spans and asks its structure again,
  announcing (`invalidate_all!`) when it changed;
- `answer`: every other def, one crossing a call. Four are asked per frame crymbleui renders the matrix: an idle
  frame asks `has_active_highlights?` once; a frame with matrix work (a scroll, a rebuild, an announcement) asks it
  twice, `start_frame` once and `cell_read` once per visible cell (its value only the adapter's change poll); while
  `has_active_highlights?` answers true every frame asks `cell_highlight_alpha` twice per visible cell (crymbleui's
  highlight digest and the cursor overlay's paint), `start_frame` not. A `nil` answer is u8 1 alone.

An `answer` or `write` def is asked at the `answer` callback's reserved slot 0xFFFF_FFFD (`Host::ADAPTER`; `adapter`):
its arguments u32 lens, u32 def (its place among the `answer` and `write` lines), then the def's arguments by their
kinds (`adapterask`). The answer is u8 0: the foreign grid's TYPE does not write the def (`adapternone`) - the host
answers crymbleui's default and asks that def of that matrix no more until a build places it again; u8 2: the grid
hands THIS question on to another grid's default (`adapterhanded`) - crymbleui's default for it, the def asked again
next time; or u8 1 and the value by its kind (`adapteranswer`), refused (the app fails) when it does not decode or
bytes follow it. A question about a cell outside the counts (an argument named `row`, `*_row` past the rows, `col`,
`*_col` past the columns) is crymbleui's default, never asked. The `grid_answers` counter
counts the answers asked. The adapter's constants with a kind (today `f64`) are `const` lines after the `grid` lines:
the crate makes each a `pub const` of a module named for its owner (`matrix_adapter::DEFAULT_ROW_HEIGHT`).

## The hash, and what makes the dump

`hash_of` is FNV-1a 64 over the dump's bytes, the comment line included (`rust/crymbleui/vocab.txt` holds exactly
those bytes; its `VOCABULARY_HASH` is the same). **The dump is the vocabulary of the program that prints it (D):**
crymbleui's testing files reopen `Color` (`src/testing/test_only_api.cr`: `red`, `green`, `blue`,
`add_brightness`), so the program that writes the `.vocab` and the static library must require the same files, in
the same place: before the derivation. `src/crymbleui_host/owners.cr` requires them, so every program that derives - the
dump tool, the specs, the static entry (not yet written) - has this list:

```
require "crymble-ui"
require "crymble-ui/testing/test_font"          # the headless app's font
require "crymble-ui/testing/test_clipboard"     # its clipboard
require "crymble-ui/testing/test_renderer"      # its renderer with pixels (requires test_only_api.cr)
require "crymble-ui/testing/driver"             # the acts and reads of the testing API
require "crymble-ui/testing/gui_test_helpers"   # `click_on`, the real mouse path of a click
require "crymble-ui/testing/perf_counters"      # the counters query
```

A library with another list is another vocabulary: its `.vocab` differs, and `cargo build` says so (the handshake).

## The wire's revision (D)

The dump's second line is `wire <n>`: the revision of what its other lines do not say - the bytes of each kind, the
framing of the streams, the callbacks and their answers, this file's "The wire", "The streams", "The boundary" and
"Matrices" - as the host implements it (`derive.cr`'s `WIRE_REVISION`, the one place the number is kept). Every
change of them raises it, so the dump's hash, which the start compares (the handshake, step 3), differs between a
library and a crate of different wire formats even where every `call` line is alike. A NEW act or query code (or
an act a library newly allows where it refused one) changes nothing an older pair could misread: a library without it
answers -1 (an unknown code, or refused), so it needs no revision; nor did the header's `wire` field ("The
boundary"), made in the header's padding and read only when the hashes differ; a changed meaning of an answer does. The generator refuses a dump of
no revision, naming the fix; it does not refuse a dump of another revision than the crate's code writes (the crate
keeps no copy of the number): that is the tests' to catch, below - a crate whose `vocab.txt` was dumped again builds,
and fails `cargo test` until its code and `wire.samples` follow.

`rust/crymbleui/wire.samples` records, under the revision, the bytes of one sample of each kind form the dump uses,
the head of a cell action's payload (`cellaction`: `id, k`, "Matrices"), the payload of cells that left
(`cellsleft`), the payload of hooks that left (`hooksleft`, "Hooks"), the background's slot (`background`, "The background"), the span forms ("Merged cells"), the head of a cell's answer (`cellanswer`: `id`), and the handles' forms ("Handles"): the handle slot
(`handle`), the head of a set and a get (`handlecall`), find's answer (`found`) and find_all's (`foundall`), and the
drag kind's widget form both ways (`dragwidget` as the host writes it, `dragmade` as a build carries it). A test on each side compares its own encoding
with it (the side that READS a payload decodes the recorded bytes: the crate `cellaction`, `cellsleft`, `hooksleft`, `found`, `foundall` and `dragwidget`, the
host `cellanswer`, `handle`, `handlecall`, `dragmade`, `background`, `spans`, `spansanswer`, `spansnone`, `adapter`,
`adapteranswer`, `adapternone`, `adapterhanded` and `announce`; the crate `spansask` and `adapterask`) and
fails when the bytes change and the revision does not, when the dump uses a form without a sample, or when the
dump's revision is another. It records the streams' markers too (`endargs`, `end`, `writes`: an element's setters
end, a block's children end, a build's writes begin). So a forgotten revision is caught for a kind's bytes, for
those payloads and for the markers' values; a change of the streams' framing otherwise (where a marker or a
statement may stand) or of another payload is not: it is the reviewer's.

The callbacks need no reviewer: the dump's third line, `callbacks <field> ...`, names the fields of the struct the
host reads them from (`LibCrymbleUI::Callbacks`, read from the struct itself), in order, so the hash covers their
shape - a callback added or moved is another vocabulary, refused at build time and at start, whatever the revision
says. The crate checks its own struct against that line when it compiles (`CALLBACKS`, the line's field count, times
a pointer is the size of its `Callbacks`; and a test compares the names), and the generator refuses a dump without
it. A changed MEANING of a callback (its arguments, its answer) is still a revision.

The revisions: 1, custom widgets; 2, a custom widget's label; 3, matrices; 4, a cell's action carries its cell's
action count; 5, a cell's actions are the ones it wrote when it was shown (a cell's answer carries their id, its
action names it, cells that left are told; a fifteenth counter); and, made beside that 5, another 5: the set and drag
kinds; 6, the two in one; 7, the tree's first line (query 9) says the window's size now and whether the app is in a
real window; 8, handles: the `class` and `prop` lines, the handle slot 0xFD, a build's writes after its root, the handle calls;
and, made beside that 8, another 8: the `timer` kind (a repeating command's answer, its methods' receiver); 9, the two
in one; 10, the live-tree read: the handle calls root and find_all, find_all's answer (`foundall`); and, made
beside that 10, another 10: the `bytes` kind, and value structs whose fields are bytes, enums, structs and nilables,
built by name; 11, the two in one; 12, the `fn` kind and the `answer` callback, statements, the hook space and the
event of hooks that left; and, made beside that 12, another 12: composites, the `compose` set and the `skip compose`
lines, the `decoration` kind, a decoration's foreground painted by the kind after its background's, a custom
widget's label by its kind's name (the `foreign` label's tags 2 and 3); 13, the two in one; 14, the `kinds` callback
(the foreign side's registry bounds the kinds), statements after the build's root, its writes behind u16 0xFFFF,
and the dump's `callbacks` line; and, made beside that 14, another 14: a drag of a widget instance (the `drag` kind's
tag 2, by handle; the handle call `is`), the `ret:el` block (`unplaced`); and a third 14: the
`version` line, "Globals" (a query owner's class defs, `enum ThemeName` from the registry), the background at the
`answer` callback's reserved slot (`background`); 15, the three in one; 16, hover and user data: the `userdata` kind (an element's
user data closes it with the handle slot and never crosses), the handle call `hovered_widget` (`0x8000_0006`); and,
made beside that 16, another line: 16, merged cells: the `span` lines, a tile of a matrix's spans at the `answer`
callback's second reserved slot (`spans`, `spansask`, `spansanswer`, `spansnone`), the seventeenth counter (`spans`);
17, taken by the first line; 18, the matrix adapter derived whole ("The adapter"): the `grid` and adapter `const` lines
in place of the `span` lines, an adapter def's answer at the `answer` callback's third reserved slot (`adapter`,
`adapterask`, `adapteranswer`, `adapternone`), the handle call `announce`, the eighteenth counter (`grid_answers`); 19,
taken by the first line; 20, a default named by its grid's type: an adapter answer handed on to another grid's default
(`adapterhanded`), a span tile of none only from a grid whose type does not write the def, overlapping spans answered
as given, the per-frame defs answers (kinds `u8` and `nil`), a lens the foreign side's name of it (the crate's numbered
on across builds) and a matrix a build left out asked with its own until the next build; 21, the two lines in one -
the handle call `announce` after `hovered_widget` (`0x8000_0007`) - and the `event` callback's third answer, 2: the
event ran none of the app's code (a worker's mailbox tick that found nothing queued), so a matrix's span memo is kept;
and, made on the first line beside that 21, its 19, bindings: the `bind:` kind, the build's values behind u16 0xFFFE,
the event slots of bound writes (`0x6000_0000 | place`); 22, the two in one: a bound write's event is one that ran the
app's code, so it drops a matrix's span memo; 23, the tree's first line (query 9) says ` not resizable` when the
build's window asked for an OS window the user cannot resize.

## The handshake (D)

A crate generated from one dump never talks to a library derived from another:

1. **Build time:** `rust/crymbleui/build.rs` compares the library's `.vocab` file with `vocab.txt` and fails, naming
   the fix (copy the file and review the diff) and the first line that differs as each side has it (`wire 14`
   against `wire 15`: the two wire revisions), when they differ.
2. **Link time:** the library's one symbol carries the boundary's major version (`crymbleui_main_v1`); a crate of
   another major version does not link.
3. **Run time,** first in the Rust entry, before any table function is called: the table's header must be at least
   as large as the crate's table, and its vocabulary hash must equal the crate's `VOCABULARY_HASH`; otherwise the
   entry returns `Error::Mismatch`, its message naming both hashes and, when they differ, both wire revisions (the
   header's `wire`: 0 from a library built before the header carried it, which the message calls unknown).


## The boundary (version 1)

The static library has one symbol, `crymbleui_main_v1(argc, argv, entry, data)`: it starts the Crystal runtime
(`Crystal.main`), then calls `entry(table, data)` inside `CrymbleUI.on_gui_thread`, so the entry, every table call and
every callback run on crymbleui's one pinned GUI thread while the calling thread waits; it returns when the entry
does. The table is a header and seven function pointers; the foreign side passes a struct of callbacks.

```c
struct crymbleui_header { uint32_t table_size; uint32_t wire; uint64_t vocabulary; };
    /* wire: the dump's wire revision, in what was the header's padding (an older library leaves it 0); vocabulary:
       the dump's FNV-1a 64 */
struct crymbleui_callbacks {          /* copied by start/run; `user` valid until drop/run returns */
    void *user;
    int32_t (*build)(void *user, const uint8_t **out, size_t *out_len);           /* 0: the build's bytes */
    int32_t (*event)(void *user, uint32_t slot, const uint8_t *payload, size_t len);  /* 0 done, 1 rebuild, 2 ran none of the app's code */
    int32_t (*measure)(void *user, uint32_t kind, const uint8_t *data, size_t len,
                       const double constraints[4], double size[2]);              /* 0: the size written */
    int32_t (*paint)(void *user, uint32_t kind, const uint8_t *data, size_t len, const double bounds[4],
                     const uint8_t **out, size_t *out_len);                       /* 0: the paint list */
    int32_t (*grid)(void *user, uint32_t lens, int32_t row, int32_t col,
                    const uint8_t **out, size_t *out_len);  /* 0: a matrix's structure (row -1) or cell */
    int32_t (*answer)(void *user, uint32_t slot, const uint8_t *args, size_t len,
                      const uint8_t **out, size_t *out_len);  /* 0: a function's answer, by its output kind */
    int32_t (*kinds)(void *user);  /* how many custom widget kinds the foreign side's registry holds */
};
struct crymbleui_table {
    struct crymbleui_header header;
    int32_t (*start)(const struct crymbleui_callbacks *cb);   /* a headless app: its handle > 0 */
    int32_t (*run)(const struct crymbleui_callbacks *cb);     /* a window, until it closes */
    int32_t (*drop)(int32_t app);
    int32_t (*act)(int32_t app, uint32_t act, const uint8_t *target, size_t tlen, const uint8_t *arg, size_t alen);
    int32_t (*query)(int32_t app, uint32_t query, const uint8_t *target, size_t tlen, const uint8_t **out, size_t *n);
    int32_t (*call)(uint32_t op, const uint8_t *args, size_t alen, const uint8_t **out, size_t *out_len);
    int32_t (*last_error)(const uint8_t **out, size_t *out_len);
};
```

**Conventions.** Lengths are `size_t`; strings UTF-8, not NUL terminated. A status is 0 or a documented positive
answer; -1 is an error whose message `last_error` gives. Arguments are borrowed for the call; a table out-buffer lives
until the next table call, a callback's until its next call; the receiver copies what it keeps. Unknown act and
query codes answer -1. From inside a callback only `call` and `last_error` are allowed; the others answer -1 ("not from
a callback"), and a `drop` asked there ends the app when the act it runs in returns. A `query` op of `call` is
answered only from inside a callback (what it answers, the font, is the running app's); outside every callback it
answers -1 - but a "Globals" op (`Theme.current`, `Theme.set`), answered anywhere on the GUI thread, as Crystal's.

| Function | Does | Answers |
|---|---|---|
| `start` | a headless app: fresh crymbleui globals, the clock held, the first build (its `window(...)` gives the size), a testing Driver with pixels; at most one is live | the handle; -1: the start failed (the app is ended: none of its callbacks is called, even by a timer its start asked for), or one is live |
| `run` | `CrymbleUI.run` of the app: its window and loop | 0 when it closes; 1 a callback failed (the window quit); -1 no display; once it returns, none of the callbacks is called again |
| `drop` | ends a headless app: its command timers cancelled, its tree released; none of its callbacks is called again | 0; -1 unknown handle, or from a callback |
| `act` | 1 click (the target's centre through the real mouse path, or with arg two f64, x and y, that point from the target's top left corner - a place inside it, as a checkbox in a matrix's cell; refused when the point lies outside the target or shows another widget), 2 type (arg: the text; clicks the target first), 3 wheel (arg: f64 notches), 4 press (arg: a chord, no target), 5 advance (arg: f64 seconds of crymbleui's clock), 6 rebuild (no target), 7 drag (the target: the source - the draggable at or above it -, arg: the drop target - at or above it -, as crymbleui's testing Driver drags: refused when either lies in a VirtualMatrix or the source does not act (disabled, not shown); the press's dismissals, focus and bring-to-front at the source's centre, then dropped at the drop target's centre; refused, with crymbleui's reason, when the drop target refuses the drag), 8 shift wheel (arg: f64 notches; the wheel with Shift held, sideways), 9 resize (arg: two i32, width and height, each at least 1: the window made that size, as a user's resize), 10 window (no target: the app shown in a real window from then on - its frames drawn and its pixels read there, text, lines, circles and triangles drawn as the headless backend draws them; of the window system's events only a resize reaches the app; 2 type goes through the window's keyboard dispatch (a handler that raises fails it, as headless), 5 advance runs the timers as headless and settles there, 4 press is refused there; refused when `DISPLAY` is not set - a `DISPLAY` naming no server aborts in SFML), 11 close (no target, refused with one: the window's close button - crymbleui's close request, `App#handle_close_request`: the app's `on_closed`, else it quits), 12 close a panel (the target, refused when empty: the close button of the window panel it names, pressed as crymbleui's testing Driver presses it (`Driver#close_panel`, which finds the panel by its id): refused when the target is no window panel, has no id or its id finds another widget first, in a real window, and with crymbleui's reason when the panel has no close button or it is covered), 13 hold (the target: the source - the draggable at or above it -, arg: another target, any widget: the press at the draggable's centre and the mouse moved to that target's centre, through the real mouse path, leaving the drag in progress; refused as 7 is when either end lies in a VirtualMatrix or the draggable does not act, when the draggable's centre shows another widget, and while a drag is held), 14 release (no target: the held drag let go where the mouse is, through the real mouse path - a drop target there that accepts it takes it, else nothing is dropped; refused when no drag is held), 15 hover (the target, no arg: the pointer moved onto its centre - crymbleui's `App#update_hover`, the real hover path: the hovered widget's exit and enter, the app's `on_hover_change` -, as crymbleui's testing Driver hovers (`Driver#hover`, which finds by id), also while a drag is held (13): it derives the hover there, where a user's move during a held drag goes to the pressed widget and derives none; refused when the target lies in a VirtualMatrix (the grid takes the hover) and when its centre shows another widget); every act settles | 0; 1 a callback failed (once; later acts -1); -1 refused |
| `query` | 1 text, 2 present, 3 checked, 4 scroll_y (f64), by widget id; 5 the window's pixels (RGBA rows; in a real window the frame it showed last, read from its back buffer as it was handed to the window system; refused when it showed none or its last frame raised, and when the back buffer does not read back two probe colours it was cleared to), 6 the text drawn since the last ask (u32 count, then each string and its f64 size; kept until asked), 7 counters (eighteen i64 since the start: builds, actions, custom widgets measured, painted, matrix cells made (grid crossings for a cell), the GUI thread's instructions, those of them in builds, the bytes it asked the GC for; crymbleui's widgets laid out (`Widget::Counters.full_layouts`) and primitives drawn (the test renderer's: in a real window it stays at its count when the window opened); the calls the app's callbacks made into `call`; the instructions in custom widgets' measures, in their paints (the crossing and the foreign side's work, a paint list's replay included); matrix structures asked (grid crossings for a structure); the events that told matrix cells left (each a crossing); the functions' answers asked (each a crossing, as
often as crymbleui calls a Crystal proc in its place); the tiles of matrix spans asked (each a crossing, "Merged
cells"); the matrix adapter defs' answers asked (each a crossing, "The adapter"); -1 where not counted), 8 the GC's live bytes after a full collection (an i64; it collects, so it is no counter), 9 the widget tree (UTF-8: `window <width>x<height> <title> quits <n>`, the window's size now (after a resize, the resize's; the build's `window(...)` keeps its own), the title quoted, `<n>` the quits the app asked for (headless a quit closes nothing; crymbleui's quit callback counts it; the quit of the app's failure is not counted), then ` not resizable` when the build's window asked for an OS window the user cannot resize (crymbleui's `Window#resizable`, the last build's; the OS window reads it once, when it opens), then ` in a real window` when the app is shown in one (act 10: the window open, and no headless frame drawn since); then every widget's path id, one a line, in tree order: the window tree, then its overlays), 10 the images drawn since the last ask (u32 count, then each image's identity as a string - its source's key, for a source with bytes the key followed by ` (<n> bytes, fnv1a64 <16 hex digits>)`, their size and FNV-1a 64 digest -, the rect it was drawn into as four f64 x, y, width, height, and its tint as four u8 r, g, b, a: crymbleui's test backend's image log, kept until asked; headless no image pixel is drawn; in a real window the window draws them and logs none) | 0, or 1/0 for present and checked; -1 unknown id |
| `call` | the dump's `query`, `command` or `method` op with its arguments (see "The streams"); a command acts on the app whose callback runs | 0 and the answer; -1 unknown op, arguments that do not decode, a command without an app |
| `last_error` | the message of the last -1 | never fails |

The act codes are not part of the handshake (the hash covers the dump): an act the library does not know is refused
(-1), its `last_error` naming the code and the acts it knows.

**A target** (act) is one string naming one widget as crymbleui names it: its path-id segment (`Widget#path_id` without
its parent's: its id, else its label, else its class), then `#n` for the n-th widget with that segment in tree order
(the window tree, then its overlays). A key that several widgets share is refused, naming the ordinals; a key that
itself ends in `#<digits>` is written in double quotes (`"Item #3"#2`).

**Custom widgets.** The host builder `custom(widget : ForeignData, id : String? = nil, &block : -> Nil)` (and its
overload without a block) places a `ForeignWidget`: an ordinary crymbleui leaf whose data is ONE reactive property, the
`foreign` value's bytes, and whose `kind` says which of the foreign side's widget types answers for it (the foreign side
numbers its types; the host never reads the data, and keeps a copy of it: the build's bytes are borrowed), and whose
`label` is the `foreign` value's label: where it has no id, its path-id segment, as any crymbleui widget's `label` is
(nil: its class, `ForeignWidget`). A label that is the foreign type's own name crosses ONCE (tag 2, with the app's
first widget of the kind; the host keeps it for the kind, for the process: the foreign side numbers its kinds once per
process) and names every later widget of the kind by the kind alone (tag 3; one whose name the host was never sent is
refused); any other label crosses with each widget (tag 1). The host keeps a name when it READS the stream, so only
once the check has accepted the stream whole (a refused stream names nothing; a later widget of the stream may name
the kind by tag 3 after its tag 2), and a widget of tag 3 takes the kept name when the stream is read. **The
foreign side's registry bounds the kinds:** the foreign side numbers its kinds 0, 1, 2, .. in the order it first uses
them, once for the process, and never gives one back (a decoration takes two, its background's and its foreground's);
the `kinds` callback answers how many its registry holds. The host asks it only when a stream's check meets a kind
(a widget of any label tag, a decoration and the kind after it) at or past the count it answered last, so an app
without custom widgets never crosses for it, and an app with them once per batch of new kinds; a kind at or past the
answer is refused, naming it, and so is an answer above 65,536 (the count is the foreign side's word, and it bounds
the host's table of names, which is indexed by kind). Kinds first used by a stream that never reached the host (a
build that panicked) are in the answer: no later app of the process is refused for them. A null `kinds` numbers
none. crymbleui's own rule applies: a changed data re-asks the measure and
repaints, and lays out again only when the size it answers changed; an equal data is no write. (The Rust crate's
default label is the type's name, `Wire::NAME`, as a Crystal widget without a label is named by its class.) The `measure` callback
gets the kind, the data and the constraints as four f64 (`min_width`, `max_width`, `min_height`, `max_height`) and
writes the size as two (`width`, `height`); the `paint` callback gets the bounds as four f64 (`x`, `y`, `width`,
`height`) and answers a paint list ("The streams"), which the host checks whole and replays into the widget's
`PrimitiveBuilder` at once; it stays valid until the next paint. A click runs the block. Inside both callbacks the
foreign side may `call` (queries, value-struct methods). A start whose first frame failed in one of them (crymbleui
recovers from a frame's exception and draws on) fails: `start` answers -1. A foreign side that places a custom widget
and passes a null `measure` or `paint` fails at the widget's first layout or paint.

**Functions.** The `answer` callback answers a function a build placed (a `fn` parameter: "The streams"): its slot
in the live build's function table and its inputs, its answer the output kind's value, valid until the next answer.
A foreign side that places a function and passes a null `answer` fails (poisoned) the first time crymbleui asks it;
a failed answer (-1) or one the host refuses poisons the app as a failed build does.

**Composites (D).** A container of the foreign app's own - crymbleui's `class InfoCard < VStack` with a `def build`,
`class FancyCard < DecoratedContainer` - is placed by a `compose` line: the owner `CrymbleUIHost::Composites`, its ops
numbered among the elements (a composite is an element of a build). Its defs are DERIVED (`composites.cr`): for each
builder of `DSL::BuilderMethods` whose body is exactly `x = X.new(<each parameter by its own name>); attach(x);
with_container(x, &block); x` (today `vstack`, `hstack`, `flow`, `tabs`) the host defines `ComposedX < X`, whose
`label` is X's own, else the composite's name (as a Crystal subclass is named: its class's `label`, else its class),
and a twin builder of the same name: the same parameters after `named : String`, the same body with `ComposedX.new(..)`
(made as the builder makes X - X's own `self.new` included - then named). A default that names a constant of the
builder's owner is evaluated in the twin as in the builder. So the widget is the builder's own class (reconciled, laid
out and painted as any), named in its path id as the Crystal subclass is (`Window/HStack/InfoCard`), and its children
are the twin's block, replayed as any container's. Every other block builder of the owner (a public def with a block)
is a `skip compose <name> <reason>` line: the first part of the shape it fails (`expanded attaches by
current_container.add_child(exp), not attach(exp)`, `menu passes a positional argument to Menu.new`, ...); a block
builder declared `: Nil` (a statement: it places no widget) is one whatever its body (`is a statement (declared :
Nil): it places no widget`), and so is one whose block answers a widget (its block answers a widget, `ret:el`: the
one element it makes, not children - the element's `ret:el` reading and a composite's children would read one def
two ways; none of crymbleui's builders has that shape, a spec's owner shows it). Nothing is
listed: a builder crymbleui adds in that shape is composable at the next dump, a renamed parameter or a changed default
is the twin's too (the foreign side's setter follows; a renamed one fails an application's compile, a changed default
changes what an unwritten argument takes), and a builder whose body changes shape leaves the set for a `skip compose`
line (its foreign method goes: a compile error of the application, not of the host). An unwritten argument takes the
BUILDER's default, where a Crystal `super(..)` takes the constructor's (`vstack`'s `spacing` 10.0, `VStack.new`'s
0.0). `decorated(named, decoration, <DecoratedContainer#initialize's parameters>)` places a `ForeignDecorated <
DecoratedContainer`, its data a plain field (written once, when the build makes it): its `draw_background` is the
`paint` callback of the decoration's kind, its `draw_foreground` that of the kind after it (both answered by the
foreign side's paint, as a custom widget's). A `compose` line's first parameter is `named` (the generator refuses
another); the foreign side writes the composite's type name there, or, for a type without one, the class the line
returns (`ComposedVStack`, crymbleui's name of a widget without a label). **The class limit:** every composite of one
builder is ONE class, so two composite types of one builder at one id-less position, one replacing the other in a
rebuild, are paired by crymbleui's reconcile (`App#rebuild`: id-less children by position and class) - their state
and their children's (a focus, a tab's `active`) carried - where two Crystal classes start fresh. The host cannot make
a class per foreign type (it is compiled before any foreign type exists); `host/spec/composites_spec.cr` pins what
happens. **The hook limit:** a composite places widgets and cannot set the app's hooks - a
statement inside it is refused, naming it, and Crystal's `@app.on_closed {..}` (a receiver) in a `def build` has no
foreign form: `on_closed` belongs in the app's build.

**Matrices.** The host builder `virtual_matrix(adapter : GridLens, ...)` places crymbleui's own `VirtualMatrix`; its
parameters after `adapter` are those of the `VirtualMatrix` constructor that takes an adapter, read from it. Its
adapter is the host's, one per matrix, kept across builds by the matrix's id and its place among the matrices of that
id in the build (an id-less matrix by its place among the id-less ones); a build re-points it at that build's lens.
A matrix a build leaves out is asked with the lens of the build that placed it while crymbleui lets it go - it commits
the matrix's open edit through its adapter as it disposes the old tree, or as the app ends -, so the foreign side
answers the lenses of the build before the live one too; the next build unbinds the adapter (every question
crymbleui's default, a cell an empty one, nothing crossing), and the foreign side drops them as it writes that build.
A failed app is asked nothing: as it ends, a commit is crymbleui's default (its code runs no more).
The foreign side's `grid` callback answers two questions, each answer valid until its next answer:

- **The structure** (`row` = `col` = -1), asked once each time a build places the matrix (while the build replays):
  `i32 rows, i32 cols`, then the scroll order - u8 0 (not answered: every line in its place), or u8 1, then the rows'
  and the columns' orders, each `u32 count` and that many i32, each line exactly once - then the sizes - u8 0 (not
  answered: crymbleui's defaults, a dragged size kept), or u8 1 and the rows' and the columns' sizes in frame heights,
  each `u32 count` and that many f64, finite and not below 0; the stream ends there. Checked whole; an answer that
  differs from the last one of that matrix is announced to crymbleui (`invalidate_all!`), an equal one is not.
- **A cell** (`row`, `col` >= 0, within the counts last answered), asked when crymbleui makes the cell (a cell coming
  into view, every active cell again after a rebuild, which makes a new matrix): `u32 id`, then ONE element, framed as
  a build's root (u16 op, arguments, setters, block). The id names the cell's actions, which the foreign side keeps
  under it while the cell is shown: above 0 when the element has action slots, 0 when it has none (nothing kept).
  Checked whole, then replayed into crymbleui's real builder; no element, more than one, or an id that disagrees with
  the element's action slots is refused naming the cell. A `virtual_matrix` inside a cell is refused. Nothing else
  crosses: every per-frame question of the matrix (`cell_read`, `start_frame`, highlights, bounding boxes, names) is
  answered by crymbleui's default in the host.

**A cell's action** fires as the event slot `0x4000_0000`, its payload `u32 id, u32 k` - the id the cell's answer
carried, `k` the action's slot in the cell's element, 0, 1, .. in the order the cell wrote its blocks - then the
block's payload. The foreign side runs the action the cell wrote when it was SHOWN, as a Crystal cell's block is bound
to its widget: what the grid answers for that place since (an edit kept in a `RefCell`, rows inserted without a state
write) changes the cells made from then on, never the action of a cell shown. A cell's action fires only while the
build it was made under is live (the generation check) and while the cell is shown: one that left is refused by the
host, naming the cell, before it reaches the foreign side.

**Cells that left** are told in the event slot `0x4000_0001`, its payload `u32 count`, then that many ids; the foreign
side frees their actions (it answers 0: no rebuild). The host keeps each cell with actions it hands to the matrix; when
those have doubled since its last look (at least 64), at the matrix's next `start_frame` - between the matrix's cell
updates, called only in a frame that does matrix work - it looks: a cell without a parent left (crymbleui detaches a
cell it lets go, MATRIX_LAWS "Cells"), and all of them go in one event. So no event comes in an idle frame, and at most
one a matrix in a frame; a matrix's ids kept are at most twice those it still held at its last look (at least 64) plus
one update's cells made. A build drops every cell of the last one on both sides, without an event.

**Failures.** A callback that answers -1 (a foreign panic, kept by the foreign side), a build the replay refuses and a
build crymbleui raises on all poison the app (so does a paint list the replay refuses): no callback of it is called again, the act that caused it answers 1, and
a window quits (`App#quit`) and `run` answers 1. The foreign side resumes its kept panic, or reports `last_error`.
A failed app runs none of its code, by one rule: what crymbleui ASKS it is answered by crymbleui's default without a
crossing (a matrix adapter's defs, the window's background), what would RUN its code is refused - an action, a
command block, a hook, a bound edit (its widget's change reaches no field: the act that made it answers -1) - and its
rebuild returns at once, building nothing (so the frame goes on and crymbleui's input barrier lifts); the Sources of
its bindings are forgotten when it ends.
