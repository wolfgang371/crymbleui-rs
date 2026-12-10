// The generator: crymbleui's vocabulary dump in, the typed Rust builder API out, as one string of Rust.
// It knows the wire kinds and the overload rule (host/docs/dump_format.md), nothing of any element: every element,
// argument, enum, value struct, emitter, command and query comes from the dump. Pure text processing, no I/O:
// `build.rs` reads the dump and writes the result, the crate's unit tests include this file to test it directly (and
// under Miri). The dump format and the stream framing are `host/docs/dump_format.md`'s.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// A wire kind, as a dump line names it (`str`, `opt:struct:Color`, `cb(i32,str)`, ...)
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Str,
    I32,
    U8,
    Bool,
    F64,
    Span,
    /// A byte string (crymbleui's `Bytes`): `Cow<'static, [u8]>` in Rust, so bytes the program carries
    /// (`include_bytes!`) cross without a copy
    Bytes,
    /// An enum, `@[Flags]` or not (its `enum`/`flags` line says which)
    Enum(String),
    Struct(String),
    Opt(Box<Kind>),
    Array(Box<Kind>),
    /// A set of members (crymbleui's `Set(T)`): a `BTreeSet` in Rust
    Set(Box<Kind>),
    Cb(Vec<Kind>),
    /// A function crymbleui calls for a value (`summary:`): its inputs and its answer, a slot of the build's answer table
    Fn(Vec<Kind>, Box<Kind>),
    /// An element built in place (only inside a `ret:` block)
    El,
    /// A custom widget: its kind and its data (the host builder `custom`'s widget)
    Foreign,
    /// A decoration: the kind of its two paints and its data (the composite builder `decorated`'s)
    Decoration,
    /// A matrix's data: the slot of the build's lens to it (the host builder `virtual_matrix`'s adapter)
    Grid,
    /// A drag's data (crymbleui's `DragData`): its type, the text its ghost shows, the foreign side's own bytes
    Drag,
    /// A running timer (crymbleui's `Timer`): the answer of a command whose block repeats, the receiver of its methods
    Timer,
    /// crymbleui's user data (`Widget#user_data`): an element's string pairs, kept in Rust by the element's place in its
    /// build's handle table (the element closes with the handle slot); nothing of it crosses
    UserData,
    /// A binding (crymbleui's `bind:`, a `Source` of the value's kind): a `Binding` of the state's field in Rust, its
    /// place in the build on the wire; the build's values follow its root
    Bind(Box<Kind>),
}

/// A parameter's type: a wire kind, or (an `omit` line) the Crystal type that has none
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ty {
    Wired(Kind),
    Omitted(String),
}

/// One parameter of an overload, in declaration order (its index is its setter slot on the wire)
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: Ty,
    /// The token as the dump wrote it (for the docs)
    pub token: String,
    pub required: bool,
    pub default: String,
}

/// What an overload's block is
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    None,
    Children,
    Cb(Vec<Kind>),
    /// A block returning a value the stream carries (`recursive_grid`'s rows: elements as values)
    Ret(Kind),
    /// A block whose type has no wire kind (`!`, a `skip` line only)
    Unwired,
}

/// Which owner an op comes from, and so which op space it numbers
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Set {
    /// `DSL::BuilderMethods` and `Host::Builders`: the elements of a build
    Element,
    /// `Host::Composites`: the composable builders' twins, numbered among the elements, offered by `Slot`
    Compose,
    /// `PrimitiveBuilder`'s emitters: a paint list
    Paint,
    /// `Host::Commands`: methods on the state
    Command,
    /// `Host::Queries`: free functions
    Query,
    /// A query owner's class def (`Theme.set`, crymbleui's process-wide state): an associated function of a type of the
    /// owner's name, which nothing constructs
    Global(String),
    /// A value struct's public def (`Struct.def`): a method or an associated function of the generated struct
    Method(String),
}

/// One `call` or `skip` line with its parameter lines
#[derive(Clone, Debug)]
pub struct Op {
    pub set: Set,
    pub op: u32,
    pub name: String,
    pub block: Block,
    pub returns: String,
    pub params: Vec<Param>,
    /// A `call` line (false: a `skip` line, kept for the naming only)
    pub live: bool,
    /// Why a `skip` line is not offered (the host's words)
    pub reason: String,
    pub line: usize,
}

/// A value struct: its wire constructor's fields in order, its constants, and why it crosses toward Rust only (its
/// `oneway` line; None: both ways)
#[derive(Clone, Debug)]
pub struct Struct {
    pub name: String,
    pub fields: Vec<(String, Kind, Option<String>)>,
    pub consts: Vec<(String, Vec<String>)>,
    pub oneway: Option<String>,
}

/// An enum (`flags`: an `@[Flags]` enum) and its members' values
#[derive(Clone, Debug)]
pub struct Enum {
    pub name: String,
    pub flags: bool,
    pub members: Vec<(String, i64)>,
}

/// A property of a widget class (a `prop` line): its setter's kind, its getter's (none: written, not read), its number
/// among the dump's `prop` lines
#[derive(Clone, Debug)]
pub struct Prop {
    pub name: String,
    pub set: Kind,
    pub set_token: String,
    pub get: Option<Kind>,
    pub get_token: String,
    pub number: u32,
}

/// A widget class (a `class` line): its parent (none: the root, `Widget`), its own properties
#[derive(Clone, Debug)]
pub struct Class {
    pub name: String,
    pub parent: Option<String>,
    pub props: Vec<Prop>,
}

/// The whole dump, parsed
#[derive(Clone, Debug, Default)]
pub struct Dump {
    /// The wire's revision of its `wire` line (`None`: the dump has none)
    pub wire: Option<u32>,
    /// The fields of the host's callbacks struct, in order (its `callbacks` line; empty: the dump has none)
    pub callbacks: Vec<String>,
    /// The version of the crymbleui the dump was made from (its `version` line)
    pub version: Option<String>,
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    pub ops: Vec<Op>,
    /// The widget classes, in the dump's order (a class's number is its place)
    pub classes: Vec<Class>,
    /// The matrices' adapter defs (its `grid` lines, in order), each by its form
    pub grid: Vec<GridDef>,
    /// crymbleui's constants of an owner with a kind (top-level `const` lines): owner, name, kind, value
    pub consts: Vec<(String, String, String, String)>,
}

/// A value of a matrix adapter def (host/docs/dump_format.md, "The adapter"): `i32` (a `usize` in Rust: an index or a
/// count), `u8`, `f64`, `bool`, `str`, `arr:`, `opt:`, a tuple `(..,..)`; `el` the cell's element, `nil` none
#[derive(Clone, Debug, PartialEq)]
pub enum GridKind {
    I32,
    U8,
    F64,
    Bool,
    Str,
    Nil,
    El,
    Arr(Box<GridKind>),
    Opt(Box<GridKind>),
    Tuple(Vec<GridKind>),
}

/// A matrix adapter def (a `grid` line): its form (`structure`, `cell`, `span`, `answer`, `write`, `announce`), its
/// crymbleui name, its answer's kind, whether the app must write it (a `structure` line's `req`), its arguments
#[derive(Clone, Debug)]
pub struct GridDef {
    pub form: String,
    pub name: String,
    pub ret: GridKind,
    pub required: bool,
    pub args: Vec<(String, GridKind)>,
}

pub fn parse_grid_kind(t: &str) -> Result<GridKind, String> {
    Ok(match t {
        "i32" => GridKind::I32,
        "u8" => GridKind::U8,
        "f64" => GridKind::F64,
        "bool" => GridKind::Bool,
        "str" => GridKind::Str,
        "nil" => GridKind::Nil,
        "el" => GridKind::El,
        _ if t.starts_with("arr:") => GridKind::Arr(Box::new(parse_grid_kind(&t[4..])?)),
        _ if t.starts_with("opt:") => GridKind::Opt(Box::new(parse_grid_kind(&t[4..])?)),
        _ if t.starts_with('(') && t.ends_with(')') => {
            // the members, split at the commas outside an inner tuple
            let inner = &t[1..t.len() - 1];
            let (mut depth, mut from, mut members) = (0, 0, Vec::new());
            for (i, c) in inner.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    ',' if depth == 0 => {
                        members.push(parse_grid_kind(&inner[from..i])?);
                        from = i + 1;
                    }
                    _ => {}
                }
            }
            members.push(parse_grid_kind(&inner[from..])?);
            GridKind::Tuple(members)
        }
        _ => return Err(format!("no matrix value kind `{t}`")),
    })
}

/// The FNV-1a 64 hash of the dump's text (the host's `hash_of`): the vocabulary handshake
pub fn hash_of(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The build-time handshake (host/docs/dump_format.md, "The handshake", step 1): the library's `.vocab` must be the
/// dump this crate was generated from
pub fn compare_library_vocab(library: &str, crate_dump: &str, library_path: &str) -> Result<(), String> {
    if library == crate_dump {
        return Ok(());
    }
    let line = library.lines().zip(crate_dump.lines()).position(|(a, b)| a != b);
    let at = line.unwrap_or_else(|| library.lines().count().min(crate_dump.lines().count()));
    // the differing line as each side has it (`wire 14` against `wire 15`: the two wire revisions), none past its end
    let quoted = |l: Option<&str>| l.map_or("none".to_string(), |l| format!("`{l}`"));
    let first = |text: &str| quoted(text.lines().nth(at));
    // the two wire revisions first when they differ and the first differing line is another
    fn wire(text: &str) -> Option<&str> {
        text.lines().find(|l| l.starts_with("wire "))
    }
    let revisions = if wire(library) != wire(crate_dump) && wire(crate_dump) != crate_dump.lines().nth(at) {
        format!(
            "the library's {}, this crate's {}; ",
            quoted(wire(library)),
            quoted(wire(crate_dump))
        )
    } else {
        String::new()
    };
    Err(format!(
        "crymbleui: the crymbleui library's vocabulary {library_path} differs from the dump this crate is generated from \
         ({revisions}first at line {}: the library's {}, this crate's {}): copy it to rust/crymbleui/vocab.txt and review \
         the diff",
        at + 1,
        first(library),
        first(crate_dump)
    ))
}

// ---------------------------------------------------------------------------------------------------------------
// Parsing

pub fn parse_kind(t: &str) -> Result<Kind, String> {
    Ok(match t {
        "str" => Kind::Str,
        "i32" => Kind::I32,
        "u8" => Kind::U8,
        "bool" => Kind::Bool,
        "f64" => Kind::F64,
        "span" => Kind::Span,
        "bytes" => Kind::Bytes,
        "el" => Kind::El,
        "foreign" => Kind::Foreign,
        "decoration" => Kind::Decoration,
        "grid" => Kind::Grid,
        "drag" => Kind::Drag,
        "timer" => Kind::Timer,
        "userdata" => Kind::UserData,
        _ => {
            // `struct:Color~ThemeColorRef`: the union members after `~` have no kind and are not sent
            let t = t.split('~').next().unwrap_or(t);
            if let Some(n) = t.strip_prefix("enum:") {
                Kind::Enum(n.into())
            } else if let Some(n) = t.strip_prefix("struct:") {
                Kind::Struct(n.into())
            } else if let Some(k) = t.strip_prefix("opt:") {
                Kind::Opt(Box::new(parse_kind(k)?))
            } else if let Some(k) = t.strip_prefix("arr:") {
                Kind::Array(Box::new(parse_kind(k)?))
            } else if let Some(k) = t.strip_prefix("bind:") {
                Kind::Bind(Box::new(parse_kind(k)?))
            } else if let Some(k) = t.strip_prefix("set:") {
                Kind::Set(Box::new(parse_kind(k)?))
            } else if let Some(inner) = t.strip_prefix("cb(").and_then(|r| r.strip_suffix(')')) {
                let ks: Result<Vec<Kind>, String> =
                    inner.split(',').filter(|s| !s.is_empty()).map(parse_kind).collect();
                Kind::Cb(ks?)
            } else if let Some(inner) = t.strip_prefix("fn(").and_then(|r| r.strip_suffix(')')) {
                let Some((ins, out)) = inner.rsplit_once("->") else {
                    return Err(format!("a function `{t}` without its answer"));
                };
                let ks: Result<Vec<Kind>, String> = ins.split(',').filter(|s| !s.is_empty()).map(parse_kind).collect();
                Kind::Fn(ks?, Box::new(parse_kind(out)?))
            } else {
                return Err(format!("no wire kind `{t}`"));
            }
        }
    })
}

// A kind a value struct's field can have (host/docs/dump_format.md, "The wire constructor")
fn field_kind(k: &Kind) -> bool {
    match k {
        Kind::Opt(i) => !matches!(**i, Kind::Opt(_)) && field_kind(i),
        k => matches!(
            k,
            Kind::Str | Kind::I32 | Kind::U8 | Kind::Bool | Kind::F64 | Kind::Bytes | Kind::Enum(_) | Kind::Struct(_)
        ),
    }
}

// The set and the def's name: a `method` line's name is `Struct.def`
fn parse_set(t: &str, name: &str) -> Result<(Set, String), String> {
    let set = match t {
        "element" => Set::Element,
        "compose" => Set::Compose,
        "paint" => Set::Paint,
        "command" => Set::Command,
        "query" => match name.split_once('.') {
            Some((s, n)) => return Ok((Set::Global(s.into()), n.into())),
            None => Set::Query,
        },
        "method" => match name.split_once('.') {
            Some((s, n)) => return Ok((Set::Method(s.into()), n.into())),
            None => return Err(format!("a method `{name}` without its struct")),
        },
        _ => return Err(format!("no set `{t}`")),
    };
    Ok((set, name.into()))
}

fn parse_block(t: &str) -> Result<Block, String> {
    Ok(match t {
        "none" => Block::None,
        "children" => Block::Children,
        "!" => Block::Unwired,
        _ => match (t.strip_prefix("ret:"), parse_kind(t)) {
            (Some(k), _) => Block::Ret(parse_kind(k)?),
            (None, Ok(Kind::Cb(p))) => Block::Cb(p),
            _ => return Err(format!("no block `{t}`")),
        },
    })
}

/// Parse the dump; an error names the line
pub fn parse(text: &str) -> Result<Dump, String> {
    let mut d = Dump::default();
    let mut in_struct = false;
    let mut in_class = false;
    let mut wire = None;
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let err = |m: String| format!("dump line {line}: {m}: `{raw}`");
        let w: Vec<&str> = raw.split_whitespace().collect();
        let Some(&head) = w.first() else { continue };
        if head.starts_with('#') {
            continue;
        }
        let indented = raw.starts_with(' ');
        if !indented {
            in_class = head == "class";
        }
        match head {
            "wire" if !indented && w.len() == 2 && wire.is_none() => {
                wire = Some(w[1].parse().map_err(|_| err("a wire revision is a number".into()))?);
                continue;
            }
            "callbacks" if !indented && w.len() >= 2 && d.callbacks.is_empty() => {
                d.callbacks = w[1..].iter().map(|f| f.to_string()).collect();
                continue;
            }
            "version" if !indented && w.len() == 2 => {
                if d.version.is_some() {
                    return Err(err("a dump has one version line".into()));
                }
                d.version = Some(w[1].into());
                continue;
            }
            "struct" if !indented && w.len() >= 2 => {
                let mut fields = Vec::new();
                for f in &w[2..] {
                    let (n, rest) = f
                        .split_once(':')
                        .ok_or_else(|| err(format!("field `{f}` has no kind")))?;
                    let (k, def) = match rest.split_once('=') {
                        Some((k, d)) => (k, Some(d.to_string())),
                        None => (rest, None),
                    };
                    let k = parse_kind(k).map_err(err)?;
                    if !field_kind(&k) {
                        return Err(err(
                            "a value struct's field is a scalar, bytes, an enum or a value struct, each also nilable"
                                .into(),
                        ));
                    }
                    fields.push((n.to_string(), k, def));
                }
                d.structs.push(Struct {
                    name: w[1].into(),
                    fields,
                    consts: Vec::new(),
                    oneway: None,
                });
                in_struct = true;
            }
            "const" if indented && in_struct => {
                let s = d
                    .structs
                    .last_mut()
                    .ok_or_else(|| err("a const outside a struct".into()))?;
                if w.len() != 2 + s.fields.len() {
                    return Err(err(format!("{} has {} fields", s.name, s.fields.len())));
                }
                s.consts
                    .push((w[1].into(), w[2..].iter().map(|v| v.to_string()).collect()));
            }
            "oneway" if indented && in_struct && w.len() >= 2 => {
                let s = d.structs.last_mut().expect("in_struct: a struct line came first");
                s.oneway = Some(w[1..].join(" "));
            }
            "enum" | "flags" if !indented && w.len() >= 2 => {
                let mut members = Vec::new();
                for m in &w[2..] {
                    let (n, v) = m
                        .split_once('=')
                        .ok_or_else(|| err(format!("member `{m}` has no value")))?;
                    let v: i64 = v.parse().map_err(|_| err(format!("member `{m}`'s value")))?;
                    members.push((n.to_string(), v));
                }
                d.enums.push(Enum {
                    name: w[1].into(),
                    flags: head == "flags",
                    members,
                });
                in_struct = false;
            }
            // a block builder that is not composable, with why (its third field a name, never an op number): nothing
            // to generate
            "skip" if !indented && w.len() >= 4 && w[1] == "compose" && w[2].parse::<u32>().is_err() => {
                in_struct = false;
            }
            "call" | "skip" if !indented && w.len() >= 6 && w[1] != "grid" && (head == "skip" || w.len() == 6) => {
                in_struct = false;
                let op = w[2].parse().map_err(|_| err("its op".into()))?;
                let (set, name) = parse_set(w[1], w[3]).map_err(err)?;
                d.ops.push(Op {
                    set,
                    op,
                    name,
                    block: parse_block(w[4]).map_err(err)?,
                    returns: w[5].into(),
                    params: Vec::new(),
                    live: head == "call",
                    reason: w[6..].join(" "),
                    line,
                });
            }
            "class" if !indented && w.len() == 3 => {
                in_struct = false;
                d.classes.push(Class {
                    name: w[1].into(),
                    parent: (w[2] != "-").then(|| w[2].to_string()),
                    props: Vec::new(),
                });
            }
            // a def of the matrices' adapter: a `Grid` method, or an announcement on a matrix's handle
            "grid" if !indented && w.len() >= 4 => {
                in_struct = false;
                let form = w[1];
                if !["structure", "cell", "span", "answer", "write", "announce"].contains(&form) {
                    return Err(err(format!("no adapter def form `{form}`")));
                }
                let required = form == "structure" && w.get(4) == Some(&"req");
                let from = if form == "structure" { 5 } else { 4 };
                if form == "structure" && !matches!(w.get(4), Some(&"req" | &"opt")) {
                    return Err(err("a structure def is `req` or `opt`".into()));
                }
                let mut args = Vec::new();
                for a in w.iter().skip(from) {
                    let (n, k) = a
                        .split_once(':')
                        .ok_or_else(|| err(format!("argument `{a}` has no kind")))?;
                    args.push((n.to_string(), parse_grid_kind(k).map_err(err)?));
                }
                d.grid.push(GridDef {
                    form: form.into(),
                    name: w[2].into(),
                    ret: parse_grid_kind(w[3]).map_err(err)?,
                    required,
                    args,
                });
            }
            // an adapter def that is not offered, with why: nothing to generate
            "skip" if !indented && w.len() >= 3 && w[1] == "grid" => {
                in_struct = false;
            }
            // a constant of crymbleui's: a `pub const` of its owner's module
            "const" if !indented && w.len() == 5 => {
                in_struct = false;
                d.consts.push((w[1].into(), w[2].into(), w[3].into(), w[4].into()));
            }
            // a class's setter that is no property, with why (host/docs/dump_format.md): nothing to generate
            "skip" if indented && w.len() >= 3 && in_class => {}
            "prop" if indented && (w.len() == 3 || w.len() == 4) && in_class => {
                let number = d.classes.iter().map(|c| c.props.len()).sum::<usize>() as u32;
                let c = d
                    .classes
                    .last_mut()
                    .ok_or_else(|| err("a prop outside a class".into()))?;
                c.props.push(Prop {
                    name: w[1].into(),
                    set: parse_kind(w[2]).map_err(err)?,
                    set_token: w[2].into(),
                    get: w.get(3).map(|k| parse_kind(k)).transpose().map_err(err)?,
                    get_token: w.get(3).map(|k| k.to_string()).unwrap_or_default(),
                    number,
                });
            }
            "arg" | "omit" if indented && w.len() >= 4 => {
                let o = d
                    .ops
                    .last_mut()
                    .ok_or_else(|| err("a parameter outside a call".into()))?;
                let required = match w[3] {
                    "req" => true,
                    "opt" => false,
                    _ => return Err(err("`req` or `opt`".into())),
                };
                let ty = if head == "arg" {
                    Ty::Wired(parse_kind(w[2]).map_err(err)?)
                } else {
                    Ty::Omitted(w[2].into())
                };
                let default = if required || head == "omit" {
                    String::new()
                } else {
                    w[4..].join(" ")
                };
                o.params.push(Param {
                    name: w[1].into(),
                    ty,
                    token: w[2].into(),
                    required,
                    default,
                });
            }
            _ => return Err(err("not a dump line".into())),
        }
    }
    d.wire = wire;
    Ok(d)
}

// ---------------------------------------------------------------------------------------------------------------
// Names (the overload rule, host/docs/dump_format.md)

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "false", "fn", "for", "gen",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct",
    "trait", "true", "try", "type", "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final",
    "macro", "override", "priv", "typeof", "unsized", "virtual", "yield",
];

/// A Crystal name as a Rust identifier: a predicate's `?` dropped (`contains?` is `contains`), keywords raw, the four
/// that cannot be raw with a trailing `_`
pub fn ident(s: &str) -> String {
    let s = s.strip_suffix('?').unwrap_or(s);
    match s {
        "self" | "Self" | "super" | "crate" => format!("{s}_"),
        _ if KEYWORDS.contains(&s) => format!("r#{s}"),
        _ => s.to_string(),
    }
}

fn camel(s: &str) -> String {
    s.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn screaming(camel_name: &str) -> String {
    let mut o = String::new();
    for (i, c) in camel_name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            o.push('_');
        }
        o.extend(c.to_uppercase());
    }
    o
}

/// One setter of a builder: an optional parameter, or the block (`action`, `children`)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setter {
    pub name: String,
    /// `None` for a tail block (`children`, `rows`) and for a block without a wire kind
    pub kind: Option<Kind>,
    pub token: String,
    pub default: String,
    pub block: bool,
    /// The block whose value the stream always carries after the arguments, known by the block's kind
    pub tail: Option<Tail>,
}

/// A tail block: `children` (`&block` of elements) or `rows` (a block returning rows of elements)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tail {
    Children,
    Rows,
}

impl Setter {
    // A block whose value the stream always carries after the arguments (`children`, `rows`): written empty when it is
    // not given (`ui.vstack()` is an empty stack)
    fn tail(&self) -> bool {
        self.tail.is_some()
    }

    // A block the overload cannot do without: an action (the host refuses a stream without it); a tail is not
    fn required_block(&self) -> bool {
        self.block && !self.tail()
    }
}

// A block's value that is rows of elements (`ret:arr:arr:el`: `recursive_grid`'s `Array(Array(Widget))`), one `ret:`
// form generated: the setter `rows`, each row a list of cells, each cell one element
fn rows_kind(k: &Kind) -> bool {
    matches!(k, Kind::Array(r) if matches!(&**r, Kind::Array(c) if **c == Kind::El))
}

// A block's value that is one element (`ret:el`: `unplaced`'s `Widget`), the other `ret:` form generated. It has no
// empty value (zero elements are not a widget), so the overload cannot do without it: the block is no setter but the
// method's last argument, a closure writing that one element and answering what it likes (the element's `.handle()`)
fn element_kind(k: &Kind) -> bool {
    *k == Kind::El
}

fn setters_of(o: &Op) -> Vec<Setter> {
    let mut v: Vec<Setter> = o
        .params
        .iter()
        .filter(|p| !p.required)
        .filter_map(|p| match &p.ty {
            Ty::Wired(k) => Some(Setter {
                name: p.name.clone(),
                kind: Some(k.clone()),
                token: p.token.clone(),
                default: p.default.clone(),
                block: false,
                tail: None,
            }),
            Ty::Omitted(_) => None,
        })
        .collect();
    match &o.block {
        Block::Children => v.push(Setter {
            name: "children".into(),
            kind: None,
            token: "&block".into(),
            default: String::new(),
            block: true,
            tail: Some(Tail::Children),
        }),
        Block::Cb(p) => v.push(Setter {
            name: "action".into(),
            kind: Some(Kind::Cb(p.clone())),
            token: "&block".into(),
            default: String::new(),
            block: true,
            tail: None,
        }),
        Block::Ret(k) if rows_kind(k) => v.push(Setter {
            name: "rows".into(),
            kind: None,
            token: "&block".into(),
            default: String::new(),
            block: true,
            tail: Some(Tail::Rows),
        }),
        Block::Ret(k) if element_kind(k) => {} // the method's argument (`element_kind`)
        Block::Unwired | Block::Ret(_) => v.push(Setter {
            name: "action".into(),
            kind: None,
            token: "&block (no wire kind)".into(),
            default: String::new(),
            block: true,
            tail: None,
        }),
        Block::None => {}
    }
    v
}

// The required parameters as the rules compare them: (name, the Crystal type as the dump writes it - a kind with the
// union members it drops, or an `omit` line's type: the same identity whether the line is `call` or `skip`)
fn required_key(o: &Op) -> Vec<(String, String)> {
    o.params
        .iter()
        .filter(|p| p.required)
        .map(|p| (p.name.clone(), p.token.clone()))
        .collect()
}

// The Rust type a parameter of this type takes: two types are "Rust-different" (rule 2) when these differ
fn rust_key(t: &Ty) -> String {
    match t {
        Ty::Wired(k) => param_ty(k, "S").unwrap_or_else(|_| format!("{k:?}")),
        Ty::Omitted(s) => format!("?{s}"),
    }
}

/// A rule-1 group: the overloads with the same required parameters, merged into one method
#[derive(Clone, Debug)]
pub struct Group {
    /// Canonical order (by signature text, never by the dump's order)
    pub members: Vec<Op>,
    pub setters: Vec<Setter>,
}

/// One generated method: a rule-1 group, or a rule-2 set of groups that differ at one required position
#[derive(Clone, Debug)]
pub struct Unit {
    pub crystal: String,
    pub rust: String,
    pub groups: Vec<Group>,
    /// The rule-2 position (into the required parameters), with the parameter name it takes in Rust
    pub varying: Option<(usize, String)>,
    pub rule: u8,
}

// The setters of several overloads, one per name (a block without a wire kind joins any); a name of two types fails
fn union(name: &str, all: impl IntoIterator<Item = Setter>) -> Result<Vec<Setter>, String> {
    let mut setters: Vec<Setter> = Vec::new();
    for s in all {
        match setters.iter().find(|x| x.name == s.name) {
            None => setters.push(s),
            Some(x) if x.kind == s.kind || x.kind.is_none() || s.kind.is_none() => {}
            Some(x) => {
                return Err(format!(
                    "{name}: two overloads give `{}` two types ({} and {}): rename one in crymbleui",
                    s.name, x.token, s.token
                ));
            }
        }
    }
    Ok(setters)
}

// The groups of ONE Rust method (a rule-1 group alone, or a rule-2 unit's), each its members in canonical order: the
// place where their setters meet, so where a block's setter and a parameter of its name collide - an optional
// parameter of any of the method's lines (kind or not) named as a block's setter of any of them
fn method(name: &str, groups: Vec<Vec<Op>>) -> Result<Vec<Group>, String> {
    let members = || groups.iter().flatten();
    for b in members().flat_map(setters_of).filter(|s| s.block) {
        if members()
            .flat_map(|m| &m.params)
            .any(|p| !p.required && p.name == b.name)
        {
            return Err(format!(
                "{name}: the parameter `{0}` has the name of its block's setter `{0}`: rename the parameter in crymbleui",
                b.name
            ));
        }
    }
    groups.into_iter().map(|members| group(name, members)).collect()
}

fn group(name: &str, members: Vec<Op>) -> Result<Group, String> {
    let setters = union(name, members.iter().flat_map(setters_of))?;
    if setters.len() > 64 {
        return Err(format!("{name}: more than 64 setters"));
    }
    // Rule 1's collision: a combination of setters two overloads both cover
    for (i, a) in members.iter().enumerate() {
        for b in &members[i + 1..] {
            let (sa, sb) = (setters_of(a), setters_of(b));
            let has = |v: &[Setter], n: &str| v.iter().any(|s| s.name == n);
            let needs: Vec<&str> = sa
                .iter()
                .chain(&sb)
                .filter(|s| s.required_block())
                .map(|s| s.name.as_str())
                .collect();
            if needs.iter().all(|n| has(&sa, n) && has(&sb, n)) {
                return Err(format!(
                    "{name}: overloads {} (line {}) and {} (line {}) both take the same setters: no setter tells \
                     them apart; rename one in crymbleui",
                    a.op, a.line, b.op, b.line
                ));
            }
        }
    }
    Ok(Group { members, setters })
}

/// The overloads of one owner, named by the overload rule; a collision or a tie is an error naming both
pub fn units(d: &Dump, set: &Set) -> Result<Vec<Unit>, String> {
    let mut by_name: BTreeMap<&str, Vec<&Op>> = BTreeMap::new();
    for o in d.ops.iter().filter(|o| &o.set == set) {
        by_name.entry(&o.name).or_default().push(o);
    }
    // Every def's own name in Rust, from every line of the owner (`call` and `skip` alike)
    let own: BTreeSet<String> = by_name.keys().map(|n| ident(n)).collect();
    let mut out = Vec::new();
    for (name, ops) in &by_name {
        // Rule 1
        let mut keyed: BTreeMap<Vec<(String, String)>, Vec<Op>> = BTreeMap::new();
        for o in ops {
            keyed.entry(required_key(o)).or_default().push((*o).clone());
        }
        let groups: Vec<_> = keyed
            .into_iter()
            .map(|(k, mut members)| {
                members.sort_by_key(crystal_sig); // canonical: by signature, never by the dump's order
                (k, members)
            })
            .collect();
        // Rule 2: groups of the same count, equal types but at one position, pairwise Rust-different there
        let mut buckets: BTreeMap<(usize, usize, Vec<String>), Vec<usize>> = BTreeMap::new();
        for (gi, (k, _)) in groups.iter().enumerate() {
            for p in 0..k.len() {
                let rest: Vec<String> = k
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != p)
                    .map(|(_, x)| x.1.clone())
                    .collect();
                buckets.entry((k.len(), p, rest)).or_default().push(gi);
            }
        }
        let mut taken: BTreeMap<usize, (usize, usize)> = BTreeMap::new(); // group -> (bucket position, bucket id)
        let mut clusters: Vec<(usize, Vec<usize>)> = Vec::new();
        for ((_, p, _), gs) in buckets.iter().filter(|(_, g)| g.len() > 1) {
            // pairwise different as Crystal types (the dump's token: known whether a line is `call` or `skip`, so a
            // kind added later changes no grouping); their Rust types must differ too, or rule 2 cannot dispatch: the
            // generator then fails, it never falls back to another rule
            let at = |g: &usize| groups[*g].1[0].params.iter().filter(|x| x.required).nth(*p).unwrap();
            let crystal: BTreeSet<&str> = gs.iter().map(|g| at(g).token.as_str()).collect();
            if crystal.len() != gs.len() {
                continue;
            }
            let rust: BTreeSet<String> = gs.iter().map(|g| rust_key(&at(g).ty)).collect();
            if rust.len() != gs.len() {
                let tokens: Vec<&str> = crystal.into_iter().collect();
                return Err(format!(
                    "{name}: overloads differ at one position by Crystal types that are one Rust type ({}): rule 2 \
                     cannot tell them apart; rename one in crymbleui",
                    tokens.join(", ")
                ));
            }
            for g in gs {
                if let Some((q, _)) = taken.get(g) {
                    return Err(format!(
                        "{name}: an overload differs from two others at two positions ({q} and {p}): rule 2 cannot \
                         choose; rename one in crymbleui"
                    ));
                }
                taken.insert(*g, (*p, clusters.len()));
            }
            clusters.push((*p, gs.clone()));
        }
        let mut cand: Vec<Unit> = Vec::new();
        for (p, gs) in &clusters {
            let mut names: Vec<String> = gs
                .iter()
                .map(|g| groups[*g].0[*p].0.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            names.sort();
            let mut grs = method(name, gs.iter().map(|g| groups[*g].1.clone()).collect())?;
            grs.sort_by_key(|g| {
                g.members[0]
                    .params
                    .iter()
                    .filter(|x| x.required)
                    .nth(*p)
                    .unwrap()
                    .token
                    .clone()
            });
            cand.push(Unit {
                crystal: name.to_string(),
                rust: String::new(),
                groups: grs,
                varying: Some((*p, names.join("_or_"))),
                rule: 2,
            });
        }
        for (gi, (_, g)) in groups.iter().enumerate() {
            if !taken.contains_key(&gi) {
                let rule = if g.len() > 1 { 1 } else { 0 };
                cand.push(Unit {
                    crystal: name.to_string(),
                    rust: String::new(),
                    groups: method(name, vec![g.clone()])?,
                    varying: None,
                    rule,
                });
            }
        }
        // Rule 3
        let count = |u: &Unit| u.groups[0].members[0].params.iter().filter(|p| p.required).count();
        let fewest = cand.iter().map(count).min().unwrap_or(0);
        let base: Vec<usize> = (0..cand.len()).filter(|i| count(&cand[*i]) == fewest).collect();
        if base.len() > 1 {
            let lines: Vec<String> = base
                .iter()
                .map(|i| format!("line {}", cand[*i].groups[0].members[0].line))
                .collect();
            return Err(format!(
                "{name}: two overloads tie for the name with {fewest} required parameters ({}): rename one in crymbleui",
                lines.join(", ")
            ));
        }
        // what the base has: every required name of every group (at a rule-2 position, each variant's)
        let base_names: BTreeSet<String> = cand[base[0]]
            .groups
            .iter()
            .flat_map(|g| {
                g.members[0]
                    .params
                    .iter()
                    .filter(|p| p.required)
                    .map(|p| p.name.clone())
            })
            .collect();
        for (i, u) in cand.iter_mut().enumerate() {
            if i == base[0] {
                u.rust = ident(name);
                continue;
            }
            u.rule = 3;
            let req: Vec<&Param> = u.groups[0].members[0].params.iter().filter(|p| p.required).collect();
            // the required parameters the base lacks, in order (at a rule-2 position: its names, joined by `_or_`)
            let lacks: Vec<String> = (0..req.len())
                .filter(|j| match &u.varying {
                    Some((p, _)) if p == j => u.groups.iter().any(|g| {
                        !base_names.contains(&g.members[0].params.iter().filter(|p| p.required).nth(*j).unwrap().name)
                    }),
                    _ => !base_names.contains(&req[*j].name),
                })
                .map(|j| match &u.varying {
                    Some((vp, vn)) if *vp == j => vn.clone(),
                    _ => req[j].name.clone(),
                })
                .collect();
            if lacks.is_empty() {
                return Err(format!(
                    "{name}: the overload at line {} has no required parameter the base overload lacks: rename one in crymbleui",
                    u.groups[0].members[0].line
                ));
            }
            // `<name>_<p>`; while that is another def's own name (a line of the owner, `call` or `skip`), the next
            // parameter the base lacks joins it
            let taken = (1..=lacks.len())
                .map(|n| ident(&format!("{name}_{}", lacks[..n].join("_"))))
                .find(|n| !own.contains(n));
            let Some(rust) = taken else {
                return Err(format!(
                    "{name}: the overload at line {} would be named by its parameters `{}`, and every such name is \
                     another def's: rename one in crymbleui",
                    u.groups[0].members[0].line,
                    lacks.join(", ")
                ));
            };
            u.rust = rust;
        }
        out.extend(cand);
    }
    // A name twice (two rule-3 names alike, two defs alike in Rust): over every unit, one of `skip` lines only
    // included - its name is reserved, so a kind added later makes nothing collide that did not collide before
    let mut seen: BTreeMap<String, &Unit> = BTreeMap::new();
    // an operator (`[]`, `[]?`, `==`) is no Rust name: nothing is ever generated for it, it reserves none
    for u in out
        .iter()
        .filter(|u| u.crystal.starts_with(|c: char| c.is_alphabetic() || c == '_'))
    {
        for n in [u.rust.clone(), camel(&u.rust)] {
            if let Some(o) = seen.insert(n.clone(), u)
                && !std::ptr::eq(o, u)
            {
                return Err(format!(
                    "`{n}` names both {} (line {}) and {} (line {}): rename one in crymbleui",
                    o.crystal, o.groups[0].members[0].line, u.crystal, u.groups[0].members[0].line
                ));
            }
        }
    }
    out.sort_by(|a, b| a.rust.cmp(&b.rust));
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------
// Rust types and the code that writes a value

// The owned Rust type of a value (a payload's, a field's, a query's result)
fn owned(k: &Kind) -> Result<String, String> {
    Ok(match k {
        Kind::Str => "String".into(),
        Kind::I32 => "i32".into(),
        Kind::U8 => "u8".into(),
        Kind::Bool => "bool".into(),
        Kind::F64 => "f64".into(),
        Kind::Span => "std::time::Duration".into(),
        Kind::Bytes => "std::borrow::Cow<'static, [u8]>".into(),
        Kind::Enum(n) | Kind::Struct(n) => format!("crate::{n}"),
        Kind::Opt(k) => format!("Option<{}>", owned(k)?),
        Kind::Array(k) => format!("Vec<{}>", owned(k)?),
        // a BTreeSet's members are `Ord`: a float is not
        Kind::Set(k) if **k == Kind::F64 => return Err("a set of f64 has no Rust set (f64 is not Ord)".into()),
        Kind::Set(k) => format!("std::collections::BTreeSet<{}>", owned(k)?),
        Kind::Drag => "crate::DragData".into(),
        Kind::Cb(_) | Kind::Fn(..) | Kind::El | Kind::Foreign | Kind::Decoration | Kind::Grid => {
            return Err(format!("{k:?} is not a value"));
        }
        Kind::Timer => {
            return Err("a timer is no value: it is a repeating command's answer and its methods' receiver".into());
        }
        Kind::UserData => return Err("user data is no value: an element's own, kept in Rust".into()),
        Kind::Bind(_) => return Err("a binding is no value: a field of the state, its place in the build".into()),
    })
}

// The type a method takes for a value of this kind (`s`: the state type, for a callback)
fn param_ty(k: &Kind, s: &str) -> Result<String, String> {
    Ok(match k {
        Kind::Str => "impl AsRef<str>".into(),
        Kind::F64 => "impl Into<f64>".into(),
        Kind::Bytes => "&[u8]".into(),
        Kind::Array(e) if **e == Kind::Str => "&[impl AsRef<str>]".into(),
        Kind::Array(e) => format!("&[{}]", owned(e)?),
        Kind::Set(_) => format!("&{}", owned(k)?),
        Kind::Opt(e) => format!(
            "Option<{}>",
            match &**e {
                Kind::Str => "&str".into(),
                Kind::Bytes => "&[u8]".into(),
                Kind::Array(a) if **a == Kind::Str => "&[&str]".into(),
                Kind::Array(a) => format!("&[{}]", owned(a)?),
                Kind::Set(_) => format!("&{}", owned(e)?),
                e => owned(e)?,
            }
        ),
        Kind::Foreign => "impl crate::CustomWidget".into(),
        Kind::Decoration => "&impl crate::Decoration".into(),
        Kind::Grid if !s.is_empty() => format!("impl (Fn(&{s}) -> &dyn crate::Grid<{s}>) + 'static"),
        Kind::Bind(v) if !s.is_empty() => format!("crate::Binding<{s}, {}>", owned(v)?),
        Kind::Bind(_) => return Err("a binding outside a build".into()),
        Kind::Cb(p) => {
            let mut t = format!("impl FnMut(&mut crate::State<'_, {s}>");
            for k in p {
                write!(t, ", {}", owned(k)?).unwrap();
            }
            t + ") + 'static"
        }
        // a function of its inputs alone, borrowed (a string as `&str`): crymbleui asks it during layout, where no
        // state is lent
        Kind::Fn(ins, out) => {
            let ins: Vec<String> = ins
                .iter()
                .map(|k| {
                    if *k == Kind::Str {
                        Ok("&str".into())
                    } else {
                        owned(k).map(|t| format!("&{t}"))
                    }
                })
                .collect::<Result<_, String>>()?;
            format!("impl Fn({}) -> {} + 'static", ins.join(", "), owned(out)?)
        }
        k => owned(k)?,
    })
}

// The statements that write `x` (a value of the type `param_ty` gives) into the encoder `e`; `ui` reaches the action
// table, for a callback; `shape` is the element's shape, for a binding (it names the widget a binding is placed with)
fn encode(k: &Kind, x: &str, e: &str, ui: &str, shape: &str) -> Result<String, String> {
    Ok(match k {
        Kind::Str => format!("{e}.str({x}.as_ref());"),
        Kind::F64 => format!("{e}.f64({x}.into());"),
        Kind::Bytes => format!("crate::wire::put_bytes(&mut {e}.buf, {x});"),
        Kind::Array(a) if **a == Kind::Str => format!("{e}.strs({x});"),
        Kind::Array(_) => format!("{e}.slice({x});"),
        Kind::Set(_) => format!("{e}.put({x});"),
        Kind::Foreign => format!("crate::custom::put(&mut {e}, &{x});"),
        Kind::Decoration => format!("crate::custom::put_decoration(&mut {e}, {x});"),
        Kind::Grid if !ui.is_empty() => format!("let h = crate::grid::lens({ui}, {x}); {e}.u32(h);"),
        Kind::Grid => return Err("a matrix's grid outside a build".into()),
        Kind::Bind(_) if !shape.is_empty() => format!("crate::binding::place(&mut {e}, {x}, {shape});"),
        Kind::Bind(_) => return Err("a binding outside an element".into()),
        // `Option<f64>`: the value itself (no `impl Into<f64>` inside an Option)
        Kind::Opt(inner) => {
            let some = match &**inner {
                Kind::F64 => format!("{e}.f64(v);"),
                inner => encode(inner, "v", e, ui, shape)?,
            };
            format!("match {x} {{ None => {e}.tag(0), Some(v) => {{ {e}.tag(1); {some} }} }}")
        }
        Kind::Cb(p) => {
            if ui.is_empty() {
                return Err("a callback outside a build".into());
            }
            let mut reads = String::new();
            let mut args = String::new();
            for (i, k) in p.iter().enumerate() {
                write!(reads, "let a{i} = <{} as crate::Wire>::get(r); ", owned(k)?).unwrap();
                write!(args, ", a{i}").unwrap();
            }
            let r = if p.is_empty() { "_r" } else { "r" };
            format!(
                "let mut f = {x}; let h = crate::rt::action({ui}, move |s, {r}| {{ {reads}f(s{args}) }}); {e}.u32(h);"
            )
        }
        Kind::Fn(ins, _) => {
            if ui.is_empty() {
                return Err("a function argument outside a build".into());
            }
            let mut reads = String::new();
            let mut args = Vec::new();
            for (i, k) in ins.iter().enumerate() {
                write!(reads, "let a{i} = <{} as crate::Wire>::get(r); ", owned(k)?).unwrap();
                args.push(if *k == Kind::Str {
                    format!("a{i}.as_str()")
                } else {
                    format!("&a{i}")
                });
            }
            let r = if ins.is_empty() { "_r" } else { "r" };
            format!(
                "let f = {x}; let h = crate::rt::answer_fn({ui}, move |{r}, o| {{ {reads}crate::Wire::put(&f({}), o) }}); {e}.u32(h);",
                args.join(", ")
            )
        }
        _ => format!("{e}.put(&{x});"),
    })
}

fn doc_kind(s: &Setter) -> String {
    if s.default.is_empty() {
        format!("`{}`", s.token)
    } else {
        format!("`{}`, default `{}`", s.token, s.default)
    }
}

fn crystal_sig(o: &Op) -> String {
    let mut s: Vec<String> = o
        .params
        .iter()
        .map(|p| match (p.required, &p.ty) {
            (true, _) => format!("{} : {}", p.name, p.token),
            (false, Ty::Wired(_)) => format!("{} : {} = {}", p.name, p.token, p.default),
            (false, Ty::Omitted(_)) => format!("{} : {} = (not offered)", p.name, p.token),
        })
        .collect();
    if o.block != Block::None {
        s.push("&block".into());
    }
    let block = match &o.block {
        Block::Cb(p) => format!(
            " (block: cb({}))",
            p.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(", ")
        ),
        Block::Ret(k) => format!(" (block: returns {k:?})"),
        Block::Unwired => " (block: no wire kind)".into(),
        Block::None | Block::Children => String::new(),
    };
    format!("{}({}) : {}{block}", o.name, s.join(", "), o.returns)
}

// ---------------------------------------------------------------------------------------------------------------
// Generation

/// The generated Rust of a dump, or why it cannot be generated
pub fn generate(text: &str) -> Result<String, String> {
    let d = parse(text)?;
    if d.wire.is_none() {
        return Err(
            "the dump has no `wire <revision>` line: it is of a library older than the wire's revisions: \
                    rebuild the library from this repository and copy its libcrymbleui.vocab to vocab.txt"
                .into(),
        );
    }
    if d.callbacks.is_empty() {
        return Err(
            "the dump has no `callbacks` line: it is of a library older than the callbacks' shape in the dump: \
                    rebuild the library from this repository and copy its libcrymbleui.vocab to vocab.txt"
                .into(),
        );
    }
    let wire = d.wire.unwrap_or_default();
    let mut o = String::new();
    writeln!(
        o,
        "// GENERATED by the crymbleui crate's build.rs from crymbleui's vocabulary dump. Do not edit."
    )
    .unwrap();
    writeln!(
        o,
        "/// The FNV-1a 64 hash of the dump this crate was generated from (the vocabulary handshake)"
    )
    .unwrap();
    writeln!(o, "pub const VOCABULARY_HASH: u64 = {:#018x};", hash_of(text)).unwrap();
    writeln!(
        o,
        "/// How many callbacks the library reads (the dump's `callbacks` line: {})",
        d.callbacks.join(", ")
    )
    .unwrap();
    writeln!(o, "pub(crate) const CALLBACKS: usize = {};", d.callbacks.len()).unwrap();
    writeln!(
        o,
        "/// The wire revision of that dump (its `wire` line), named beside the hashes when the handshake refuses\n#[doc(hidden)]\npub const WIRE_REVISION: u32 = {wire};"
    )
    .unwrap();
    if let Some(v) = &d.version {
        writeln!(
            o,
            "/// The version of the crymbleui this crate was generated from (crymbleui's `CrymbleUI::VERSION`)\n\
             pub const CRYMBLEUI_VERSION: &str = {v:?};"
        )
        .unwrap();
    }
    values(&d, &mut o)?;
    let els = units(&d, &Set::Element)?;
    let paints = units(&d, &Set::Paint)?;
    let composes = units(&d, &Set::Compose)?;
    let mut shapes = String::new();
    let mut el_mod = String::new();
    let mut compose_mod = String::new();
    let mut paint_mod = String::new();
    let mut seals: BTreeSet<String> = BTreeSet::new();
    let ui = Owner {
        ty: "crate::Ui<S>",
        impl_generics: "<S: 'static>",
        field: "ui",
        b_generics: "<'u, S: 'static",
        b_args: "<'u, S",
        b_anon: "<'_, S",
        module: "el",
        state: "S",
    };
    let painter = Owner {
        ty: "crate::Painter",
        impl_generics: "",
        field: "p",
        b_generics: "<'u",
        b_args: "<'u",
        b_anon: "<'_",
        module: "paint",
        state: "",
    };
    let classes: BTreeSet<&str> = d.classes.iter().map(|c| c.name.as_str()).collect();
    for u in &els {
        unit(u, &ui, &mut o, &mut el_mod, &mut shapes, &mut seals, &classes)?;
    }
    for u in &paints {
        unit(u, &painter, &mut o, &mut paint_mod, &mut shapes, &mut seals, &classes)?;
    }
    // a composite's one element: the same builders over the build, made by `Slot`'s methods
    let slot = Owner {
        module: "compose",
        ..ui
    };
    for u in &composes {
        unit(u, &slot, &mut o, &mut compose_mod, &mut shapes, &mut seals, &classes)?;
    }
    writeln!(
        o,
        "/// The builders of the elements, made by `Ui`'s methods; each is written when it drops (or by its block: `children`, `rows`)"
    )
    .unwrap();
    writeln!(o, "pub mod el {{\n{el_mod}}}").unwrap();
    writeln!(
        o,
        "/// The builders of the paint calls, made by `Painter`'s methods; each is written when it drops"
    )
    .unwrap();
    writeln!(o, "pub mod paint {{\n{paint_mod}}}").unwrap();
    writeln!(
        o,
        "/// The builders of a composite's one element, made by `Slot`'s methods; each is written by its `children` or when it drops"
    )
    .unwrap();
    writeln!(o, "pub mod compose {{\n{compose_mod}}}").unwrap();
    writeln!(o, "mod shapes {{\n{shapes}}}").unwrap();
    writeln!(o, "mod seal {{\n    pub trait Value {{}}\n    pub trait Commands {{}}\n    pub trait Class {{}}\n    impl<A: crate::App> Commands for A {{}}").unwrap();
    for t in &seals {
        let g = if t.contains("<S,") { "<S>" } else { "" };
        writeln!(o, "    impl{g} Value for {t} {{}}").unwrap();
    }
    writeln!(o, "}}").unwrap();
    calls(&d, &mut o)?;
    widget_classes(&d, &mut o)?;
    grid_adapter(&d, &mut o)?;
    Ok(o)
}

// THE MATRIX ADAPTER (host/docs/dump_format.md, "The adapter"), from the `grid` lines: every def a method of `Grid`
// (`grid_defs!` writes them into the trait, which grid.rs declares) with crymbleui's name less a `get_` prefix and a
// `?`, its type crymbleui's (an `i32` a `usize`: an index or a count), its default - where crymbleui has one - the
// crate-private marker (crymbleui's default answers then); `grid_structure`, `span_of` and `grid_answer` ask the defs
// by form and number; each announcement a method of the matrix's handle; each `const` line a `pub const` of its
// owner's module
fn grid_adapter(d: &Dump, o: &mut String) -> Result<(), String> {
    let rust_name = |n: &str| {
        n.strip_prefix("get_")
            .unwrap_or(n)
            .trim_end_matches(['?', '!'])
            .to_string()
    };
    let owner = |g: &GridDef| {
        if g.form == "structure" && g.required {
            "HeaderlessMatrixAdapter"
        } else {
            "MatrixAdapter"
        }
    };
    let args = |g: &GridDef| -> Result<String, String> {
        g.args
            .iter()
            .map(|(n, k)| Ok(format!(", {n}: {}", grid_type(k, true)?)))
            .collect()
    };
    writeln!(o, "macro_rules! grid_defs {{\n    () => {{").unwrap();
    for g in d.grid.iter().filter(|g| g.form != "announce") {
        let name = rust_name(&g.name);
        let (doc, sig) = match g.form.as_str() {
            "cell" => (
                "the cell at `row`, `col`: exactly ONE element written into `ui` (an `hstack` holds several); see \
                 [`Grid`](crate::Grid) for its actions"
                    .to_string(),
                format!("fn {name}(&self{}, ui: &mut crate::Ui<S>)", args(g)?),
            ),
            form => {
                let what = match form {
                    "structure" => {
                        "asked each time a build places the matrix, and after an announcement of a new structure"
                    }
                    "span" => {
                        "a span of cells (merged cells): asked a tile of cells at a time, kept until the state may have changed"
                    }
                    "write" => {
                        "a WRITE (`&self`: through interior mutability, as a Crystal adapter writes itself), answering where the cursor goes; after it the matrix asks the structure again (announced when it changed) and every span anew"
                    }
                    _ => "asked when crymbleui asks it, one crossing each",
                };
                // a def without a value (`start_frame`) returns nothing
                let ret = if g.ret == GridKind::Nil {
                    String::new()
                } else {
                    format!(" -> {}", grid_type(&g.ret, false)?)
                };
                (what.to_string(), format!("fn {name}(&self{}){ret}", args(g)?))
            }
        };
        let params: Vec<&str> = g.args.iter().map(|(n, _)| n.as_str()).collect();
        writeln!(
            o,
            "        /// crymbleui's `{}#{}({})`: {doc}.",
            owner(g),
            g.name,
            params.join(", ")
        )
        .unwrap();
        if g.form == "cell" || g.required {
            writeln!(o, "        {sig};").unwrap();
        } else {
            let used = crymbleui_default(&g.name).unwrap_or("");
            let unused: Vec<&str> = params.iter().copied().filter(|p| !mentions(used, p)).collect();
            let unused = if unused.is_empty() {
                String::new()
            } else {
                format!("let _ = ({}); ", unused.join(", "))
            };
            let (value, said) = match crymbleui_default(&g.name) {
                Some(v) => (v.to_string(), format!("crymbleui's default, `{v}`")),
                None => (
                    "Default::default()".to_string(),
                    "its type's `Default` (crymbleui's default is not the grid's to make)".to_string(),
                ),
            };
            writeln!(
                o,
                "        ///\n        /// Not written: crymbleui's own answer, at no cost; a matrix whose grid leaves it to crymbleui is not asked\n        \
                 /// it again until a build places the matrix again (see [`Grid`](crate::Grid)). Called from the app's code, it\n        \
                 /// answers {said}.\n        \
                 {sig} {{\n            {unused}crate::grid::default::<Self, _>(crate::{}, || {value})\n        }}",
                def_const(&g.name)
            )
            .unwrap();
        }
    }
    writeln!(o, "    }};\n}}\npub(crate) use grid_defs;").unwrap();
    // each def that has a default: its number among the dump's `grid` lines (what a default's mark names)
    for (i, g) in d.grid.iter().enumerate() {
        if !(g.form == "cell" || g.form == "announce" || g.required) {
            writeln!(
                o,
                "/// `{}`'s number among the dump's `grid` lines\npub(crate) const {}: u32 = {i};",
                g.name,
                def_const(&g.name)
            )
            .unwrap();
        }
    }

    // the structure answer: each structure def in order, one the app need not write a tag (0: crymbleui's)
    writeln!(
        o,
        "/// The structure answer of `g` into `out` (host/docs/dump_format.md, \"Matrices\"): each structure def in the dump's order\n\
         pub(crate) fn grid_structure<S: 'static>(g: &dyn crate::Grid<S>, out: &mut Vec<u8>) {{"
    )
    .unwrap();
    for g in d.grid.iter().filter(|g| g.form == "structure") {
        let name = rust_name(&g.name);
        if g.required && g.ret == GridKind::I32 {
            // a count named in its refusal
            writeln!(
                o,
                "    out.extend(crate::grid::count(g.{name}(), \"{name}\").to_le_bytes());"
            )
            .unwrap();
        } else if g.required {
            writeln!(o, "    crate::grid::Cross::put(&g.{name}(), out);").unwrap();
        } else {
            writeln!(
                o,
                "    crate::grid::answered(g, crate::{}, || g.{name}(), out);",
                def_const(&g.name)
            )
            .unwrap();
        }
    }
    writeln!(o, "}}").unwrap();

    // the span defs and the answers, each by its number
    let spans: Vec<&GridDef> = d.grid.iter().filter(|g| g.form == "span").collect();
    writeln!(
        o,
        "/// The span def `k` (its place among the dump's `grid span` lines) of `g` at `row`, `col`; None: the dump has no such def\n\
         pub(crate) fn span_of<S: 'static>(g: &dyn crate::Grid<S>, k: u32, row: usize, col: usize) -> Option<((usize, usize), (usize, usize))> {{\n    \
         match k {{"
    )
    .unwrap();
    for (k, g) in spans.iter().enumerate() {
        writeln!(o, "        {k} => Some(g.{}(row, col)),", rust_name(&g.name)).unwrap();
    }
    writeln!(
        o,
        "        _ => None,\n    }}\n}}\n/// How many span defs the dump has\npub(crate) const SPAN_DEFS: u32 = {};\n\
         /// Each span def's number among the dump's `grid` lines\npub(crate) const SPAN_DEF_IDS: [u32; {}] = [{}];",
        spans.len(),
        spans.len(),
        spans.iter().map(|g| def_const(&g.name)).collect::<Vec<_>>().join(", ")
    )
    .unwrap();
    let answers: Vec<&GridDef> = d
        .grid
        .iter()
        .filter(|g| g.form == "answer" || g.form == "write")
        .collect();
    writeln!(
        o,
        "/// The answer of def `k` (its place among the dump's `grid answer` and `grid write` lines) of `g` to the arguments in `r`,\n\
         /// into `out`: u8 0 when its default answered, else u8 1 and the value; false: the dump has no such def\n\
         pub(crate) fn grid_answer<S: 'static>(g: &dyn crate::Grid<S>, k: u32, r: &mut crate::Reader<'_>, out: &mut Vec<u8>) -> bool {{\n    \
         use crate::grid::Cross;\n    match k {{"
    )
    .unwrap();
    for (k, g) in answers.iter().enumerate() {
        let reads: String = g
            .args
            .iter()
            .map(|(n, kind)| format!("let {n} = <{} as Cross>::get(r); ", grid_type(kind, false).unwrap()))
            .collect();
        let pass: Vec<String> = g
            .args
            .iter()
            .map(|(n, kind)| {
                if *kind == GridKind::Str {
                    format!("&{n}")
                } else {
                    n.clone()
                }
            })
            .collect();
        writeln!(
            o,
            "        {k} => {{ {reads}crate::grid::answered_by(g, crate::{}, || g.{}({}), out); }}",
            def_const(&g.name),
            rust_name(&g.name),
            pass.join(", ")
        )
        .unwrap();
    }
    writeln!(
        o,
        "        _ => return false,\n    }}\n    true\n}}\n/// How many answer defs the dump has\npub(crate) const ANSWER_DEFS: u32 = {};",
        answers.len()
    )
    .unwrap();

    // the announcements: methods of a matrix's handle
    let announces: Vec<&GridDef> = d.grid.iter().filter(|g| g.form == "announce").collect();
    if !announces.is_empty() {
        writeln!(o, "impl crate::Handle<crate::widget::VirtualMatrix> {{").unwrap();
        for (k, g) in announces.iter().enumerate() {
            let params: Vec<&str> = g.args.iter().map(|(n, _)| n.as_str()).collect();
            let puts: String = g
                .args
                .iter()
                .map(|(n, _)| format!("crate::grid::Cross::put(&{n}, e); "))
                .collect();
            writeln!(
                o,
                "    /// crymbleui's `MatrixAdapter#{}({})`, announced to the matrix: the grid changed{} (see [`Grid`](crate::Grid)).\n    \
                 /// False when the handle is not valid, or names a matrix of the build being written (made after it, it\n    \
                 /// reads its grid whole)\n    \
                 pub fn {}(self{}) -> bool {{\n        \
                 crate::handle::announce(self, {k}, |{}: &mut Vec<u8>| {{ {puts}}})\n    }}",
                g.name,
                params.join(", "),
                if g.args.is_empty() { ": its structure (asked again when crymbleui next reads it), its spans, every cell" } else { ": this cell (any cell of a merged one names it), and the spans" },
                rust_name(&g.name),
                args(g)?,
                if g.args.is_empty() { "_e" } else { "e" },
            )
            .unwrap();
        }
        writeln!(o, "}}").unwrap();
    }

    // crymbleui's constants, by owner
    let mut owners: Vec<&str> = d.consts.iter().map(|c| c.0.as_str()).collect();
    owners.dedup();
    for own in owners {
        let module = snake(own);
        writeln!(o, "/// crymbleui's constants of `{own}`\npub mod {module} {{").unwrap();
        for (_, name, kind, value) in d.consts.iter().filter(|c| c.0 == own) {
            if kind != "f64" {
                return Err(format!("const {own} {name}: no constant of kind `{kind}`"));
            }
            let v: f64 = value
                .parse()
                .map_err(|_| format!("const {own} {name}: `{value}` is no f64"))?;
            writeln!(
                o,
                "    /// crymbleui's `{own}::{name}`\n    pub const {name}: f64 = {v:?};"
            )
            .unwrap();
        }
        writeln!(o, "}}").unwrap();
    }
    Ok(())
}

// CRYMBLEUI'S DEFAULT of each adapter def that has one (its body in crymbleui's `adapter.cr`), in Rust: what the
// generated default body answers when the app's code calls the def (the host answers crymbleui's own, the body's mark
// says so). Written by hand - a body is code, which the dump does not carry -; the cross-check compares each with
// crymbleui's own for a sample of cells (host/spec/crosscheck, "the adapter's defaults") and names every def of the dump
// that is not here. One not here answers its type's `Default`: `cell_natural_size` (crymbleui measures the widget its
// `cell_paint` makes, outside the tree: no grid can).
fn crymbleui_default(name: &str) -> Option<&'static str> {
    Some(match name {
        "start_frame" => "()",
        "cell_read" => "String::new()",
        "get_scrollorder" => "((0..self.row_count()).collect(), (0..self.col_count()).collect())",
        "get_sizes" => {
            "{ let (rows, cols) = self.scrollorder(); (vec![crate::matrix_adapter::DEFAULT_ROW_HEIGHT; rows.len()], \
             vec![crate::matrix_adapter::DEFAULT_COLUMN_WIDTH; cols.len()]) }"
        }
        "cell_assign" => "(row, col)",
        "cell_has_content?" => "true",
        "cell_get_bounding_box" => "((row, col), (row, col))",
        "cell_get_drag_bounding_box" => "self.cell_get_bounding_box(row, col)",
        "cell_get_header_info" => "None",
        "cell_get_name" => "format!(\"{row},{col}\")",
        "cell_highlight_alpha" => "0",
        "has_active_highlights?" => "false",
        "cell_move" => "(to_row, to_col)",
        _ => return None,
    })
}

// Whether Rust code `code` names `ident` (a whole word)
fn mentions(code: &str, ident: &str) -> bool {
    code.match_indices(ident).any(|(i, _)| {
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !word(code[..i].chars().next_back()) && !word(code[i + ident.len()..].chars().next())
    })
}

// The constant of an adapter def's number among the dump's `grid` lines
fn def_const(name: &str) -> String {
    format!("GRID_DEF_{}", name.trim_end_matches(['?', '!']).to_uppercase())
}

// A matrix value's Rust type: an `i32` is a `usize` (an index or a count), a `str` argument borrowed
fn grid_type(k: &GridKind, arg: bool) -> Result<String, String> {
    Ok(match k {
        GridKind::I32 => "usize".into(),
        GridKind::U8 => "u8".into(),
        GridKind::F64 => "f64".into(),
        GridKind::Bool => "bool".into(),
        GridKind::Str if arg => "&str".into(),
        GridKind::Str => "String".into(),
        GridKind::Arr(t) => format!("Vec<{}>", grid_type(t, false)?),
        GridKind::Opt(t) => format!("Option<{}>", grid_type(t, false)?),
        GridKind::Tuple(ts) => {
            let ts: Result<Vec<String>, String> = ts.iter().map(|t| grid_type(t, false)).collect();
            format!("({})", ts?.join(", "))
        }
        GridKind::Nil | GridKind::El => return Err(format!("no value of kind {k:?}")),
    })
}

// `MatrixAdapter` -> `matrix_adapter`
fn snake(name: &str) -> String {
    let mut s = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_lowercase());
    }
    s
}

struct Owner {
    ty: &'static str,
    impl_generics: &'static str,
    field: &'static str,
    b_generics: &'static str,
    b_args: &'static str,
    b_anon: &'static str,
    module: &'static str,
    state: &'static str,
}

fn values(d: &Dump, o: &mut String) -> Result<(), String> {
    let mut structs = d.structs.clone();
    structs.sort_by(|a, b| a.name.cmp(&b.name));
    for s in &structs {
        let n = &s.name;
        // a value as the dump prints it (a float with its point), as Rust source
        let lit = |k: &Kind, v: &str| -> Option<String> {
            match (k, v) {
                (Kind::F64, "Infinity") => Some("f64::INFINITY".into()),
                (Kind::F64, "-Infinity") => Some("f64::NEG_INFINITY".into()),
                (Kind::F64, "NaN") => Some("f64::NAN".into()),
                (Kind::F64, _) if v.parse::<f64>().is_ok() => Some(v.into()),
                (Kind::I32 | Kind::U8, _) if v.parse::<i64>().is_ok() => Some(v.into()),
                (Kind::Bool, "true" | "false") => Some(v.into()),
                _ => None,
            }
        };
        let copy = if s.fields.iter().all(|f| copy_kind(&f.1, &d.structs)) {
            "Copy, "
        } else {
            ""
        };
        let names: Vec<&str> = s.fields.iter().map(|f| f.0.as_str()).collect();
        // a struct that crosses toward Rust only is read, never built here: no constructor, and no struct literal
        // outside the crate (`non_exhaustive`)
        let oneway = match &s.oneway {
            Some(why) => {
                writeln!(
                    o,
                    "/// crymbleui's `{n}`: it crosses toward Rust only ({why}): read, never built here"
                )
                .unwrap();
                "#[non_exhaustive]\n"
            }
            None => {
                writeln!(
                    o,
                    "/// crymbleui's `{n}`, crossing by its wire constructor `{n}.new({})`",
                    names.join(", ")
                )
                .unwrap();
                ""
            }
        };
        writeln!(o, "#[derive(Clone, {copy}Debug, PartialEq)]\n{oneway}pub struct {n} {{").unwrap();
        for (f, k, def) in &s.fields {
            let d = def.as_ref().map(|d| format!(", default `{d}`")).unwrap_or_default();
            writeln!(o, "    /// `{f}`{d}\n    pub {}: {},", ident(f), owned(k)?).unwrap();
        }
        writeln!(o, "}}\nimpl {n} {{").unwrap();
        let mut args = Vec::new();
        let mut init = Vec::new();
        for (f, k, def) in &s.fields {
            match def.as_ref().and_then(|d| lit(k, d)) {
                Some(l) => init.push(format!("{}: {l}", ident(f))),
                None => {
                    // bytes the program carries (`include_bytes!`) are borrowed, bytes read at run time (a `Vec<u8>`)
                    // moved in: neither is copied
                    let (t, e) = match k {
                        Kind::F64 => ("impl Into<f64>".to_string(), format!("{}.into()", ident(f))),
                        Kind::Str => ("impl Into<String>".to_string(), format!("{}.into()", ident(f))),
                        Kind::Bytes => (
                            "impl Into<std::borrow::Cow<'static, [u8]>>".to_string(),
                            format!("{}.into()", ident(f)),
                        ),
                        Kind::Opt(i) if **i == Kind::Bytes => (
                            "Option<impl Into<std::borrow::Cow<'static, [u8]>>>".to_string(),
                            format!("{}.map(Into::into)", ident(f)),
                        ),
                        k => (owned(k)?, ident(f)),
                    };
                    args.push(format!("{}: {t}", ident(f)));
                    init.push(if e == ident(f) { e } else { format!("{}: {e}", ident(f)) });
                }
            }
        }
        if s.oneway.is_none() {
            writeln!(
                o,
                "    /// A `{n}`; a field whose default in crymbleui is a number or a bool is not an argument"
            )
            .unwrap();
            // an `Option<impl Into<..>>` argument: a bare `None` leaves its type open
            for (f, k, _) in &s.fields {
                if matches!(k, Kind::Opt(i) if **i == Kind::Bytes) {
                    writeln!(
                        o,
                        "    ///\n    /// `{f}` absent is written `None::<&[u8]>` (a bare `None` needs a type)"
                    )
                    .unwrap();
                }
            }
            // a struct of many fields takes them all, as crymbleui's constructor does
            if args.len() > 7 {
                writeln!(o, "    #[allow(clippy::too_many_arguments)]").unwrap();
            }
            writeln!(
                o,
                "    pub fn new({}) -> Self {{\n        {n} {{ {} }}\n    }}",
                args.join(", "),
                init.join(", ")
            )
            .unwrap();
        }
        let defaulted = args.is_empty() && s.oneway.is_none();
        let mut consts = s.consts.clone();
        consts.sort();
        for (c, vals) in &consts {
            let mut fs = Vec::new();
            for ((f, k, _), v) in s.fields.iter().zip(vals) {
                fs.push(format!(
                    "{}: {}",
                    ident(f),
                    lit(k, v).ok_or_else(|| format!("{n}.{c}: the value `{v}`"))?
                ));
            }
            writeln!(
                o,
                "    /// crymbleui's `{n}.{c}`\n    pub const {}: {n} = {n} {{ {} }};",
                c.to_uppercase(),
                fs.join(", ")
            )
            .unwrap();
        }
        writeln!(o, "}}").unwrap();
        if defaulted {
            writeln!(o, "/// crymbleui's `{n}.new` with every default\nimpl Default for {n} {{\n    fn default() -> Self {{\n        {n}::new()\n    }}\n}}").unwrap();
        }
        let puts: String = s
            .fields
            .iter()
            .map(|f| format!("crate::Wire::put(&self.{}, o); ", ident(&f.0)))
            .collect();
        let gets: Vec<String> = s
            .fields
            .iter()
            .map(|f| format!("{}: crate::Wire::get(r)", ident(&f.0)))
            .collect();
        writeln!(
            o,
            "impl crate::Wire for {n} {{\n    fn put(&self, o: &mut Vec<u8>) {{ {puts}}}\n    fn get(r: &mut crate::Reader<'_>) -> Self {{ {n} {{ {} }} }}\n}}",
            gets.join(", ")
        )
        .unwrap();
    }
    let mut enums = d.enums.clone();
    enums.sort_by(|a, b| a.name.cmp(&b.name));
    for e in &enums {
        let n = &e.name;
        if e.flags {
            writeln!(o, "/// crymbleui's `@[Flags] enum {n}`: members combine with `|`").unwrap();
            writeln!(
                o,
                "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub struct {n}(i32);\nimpl {n} {{"
            )
            .unwrap();
            for (m, v) in &e.members {
                writeln!(o, "    /// `{n}::{m}`\n    pub const {}: {n} = {n}({v});", screaming(m)).unwrap();
            }
            writeln!(o, "    /// The members' bits, as crymbleui's `value`\n    pub fn bits(self) -> i32 {{\n        self.0\n    }}").unwrap();
            writeln!(o, "    /// Whether every member of `other` is in `self`\n    pub fn contains(self, other: {n}) -> bool {{\n        self.0 & other.0 == other.0\n    }}\n}}").unwrap();
            writeln!(o, "impl std::ops::BitOr for {n} {{\n    type Output = {n};\n    fn bitor(self, o: {n}) -> {n} {{\n        {n}(self.0 | o.0)\n    }}\n}}").unwrap();
            writeln!(o, "impl crate::Wire for {n} {{\n    fn put(&self, o: &mut Vec<u8>) {{ crate::Wire::put(&self.0, o) }}\n    fn get(r: &mut crate::Reader<'_>) -> Self {{ {n}(crate::Wire::get(r)) }}\n}}").unwrap();
        } else {
            writeln!(o, "/// crymbleui's `enum {n}`").unwrap();
            writeln!(
                o,
                "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n#[repr(i32)]\n#[non_exhaustive]\npub enum {n} {{"
            )
            .unwrap();
            // a member's Rust name: a Symbol's text (a theme's `light`) capitalised, as crymbleui's own are
            for (m, v) in &e.members {
                writeln!(o, "    /// `{n}::{m}`\n    {} = {v},", camel(m)).unwrap();
            }
            writeln!(o, "}}").unwrap();
            // printed as Crystal prints the member: its text
            let texts: Vec<String> = e
                .members
                .iter()
                .map(|(m, _)| format!("{n}::{} => {m:?}", camel(m)))
                .collect();
            writeln!(
                o,
                "impl std::fmt::Display for {n} {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        f.write_str(match self {{ {} }})\n    }}\n}}",
                texts.join(", ")
            )
            .unwrap();
            let arms: String = e
                .members
                .iter()
                .map(|(m, v)| format!("{v} => {n}::{}, ", camel(m)))
                .collect();
            writeln!(
                o,
                "impl crate::Wire for {n} {{\n    fn put(&self, o: &mut Vec<u8>) {{ crate::Wire::put(&(*self as i32), o) }}\n    fn get(r: &mut crate::Reader<'_>) -> Self {{\n        match <i32 as crate::Wire>::get(r) {{ {arms}v => r.refuse(format_args!(\"{n} has no member {{v}}\")) }}\n    }}\n}}"
            )
            .unwrap();
        }
    }
    Ok(())
}

// Whether a field of this kind leaves its struct `Copy` (a struct field: when that struct is)
fn copy_kind(k: &Kind, structs: &[Struct]) -> bool {
    match k {
        Kind::Str | Kind::Bytes => false,
        Kind::Opt(i) => copy_kind(i, structs),
        Kind::Struct(n) => structs
            .iter()
            .find(|s| &s.name == n)
            .is_some_and(|s| s.fields.iter().all(|f| copy_kind(&f.1, structs))),
        _ => true,
    }
}

// The cover table of one group: per member, its op, which setters it has and which blocks it needs, the slot of each
// setter in it; `None` slot = the setter is absent (0xFF never is a slot: it ends the arguments)
fn shape(g: &Group, all: &[Setter], name: &str) -> String {
    let mut covers = Vec::new();
    for m in g.members.iter().filter(|m| m.live) {
        let mine = setters_of(m);
        let (mut has, mut needs) = (0u64, 0u64);
        let mut slots = Vec::new();
        for (u, s) in all.iter().enumerate() {
            let slot = if s.block {
                m.params.len()
            } else {
                m.params
                    .iter()
                    .position(|p| !p.required && p.name == s.name)
                    .unwrap_or(usize::MAX)
            };
            if mine.iter().any(|x| x.name == s.name) {
                has |= 1 << u;
                if s.required_block() {
                    needs |= 1 << u;
                }
                slots.push(if s.tail() { "0xFF".to_string() } else { slot.to_string() });
            } else {
                slots.push("0xFF".into());
            }
        }
        let tail = match &m.block {
            Block::Children => "Children",
            Block::Ret(k) if rows_kind(k) => "Rows",
            _ => "None",
        };
        covers.push(format!(
            "crate::rt::Cover {{ op: {}, has: {has:#x}, needs: {needs:#x}, tail: crate::rt::Tail::{tail}, slots: &[{}], sig: {:?} }}",
            m.op,
            slots.join(", "),
            crystal_sig(m)
        ));
    }
    let names: Vec<String> = all.iter().map(|s| format!("{:?}", s.name)).collect();
    format!(
        "crate::rt::Shape {{ name: {name:?}, setters: &[{}], covers: &[{}] }}",
        names.join(", "),
        covers.join(", ")
    )
}

fn unit(
    u: &Unit,
    w: &Owner,
    o: &mut String,
    module: &mut String,
    shapes: &mut String,
    seals: &mut BTreeSet<String>,
    classes: &BTreeSet<&str>,
) -> Result<(), String> {
    let live: Vec<&Group> = u.groups.iter().filter(|g| g.members.iter().any(|m| m.live)).collect();
    let first = match live.first() {
        Some(g) => g.members.iter().find(|m| m.live).unwrap(),
        None => return Ok(()), // every overload a `skip`: the name is reserved, nothing is generated
    };
    let req: Vec<&Param> = first.params.iter().filter(|p| p.required).collect();
    if let Block::Ret(k) = &first.block
        && !rows_kind(k)
        && !element_kind(k)
    {
        // a block's value other than rows of elements or one element: not generated yet
        writeln!(o, "// {}: a block returning {k:?} is not generated yet", u.rust).unwrap();
        return Ok(());
    }
    let ty = camel(u.rust.trim_start_matches("r#"));
    let composite = w.module == "compose";
    // a composite's twin has its own shape beside its builder's (another op, `named` first)
    let shape_name = if composite {
        format!("COMPOSE_{}", screaming(&ty))
    } else {
        screaming(&ty)
    };
    // The setters of the whole unit, one index space for every variant
    let mut all = union(&u.crystal, live.iter().flat_map(|g| g.setters.iter().cloned()))?;
    all.retain(|s| s.kind.is_some() || s.tail());
    // user data takes its element's place when it is given, and the host counts an element's place when the element
    // closes: an element with a block of elements would count its children's first. Left out there, as an argument
    // without a kind is, its reason in the docs
    let left_out = (all.iter().any(Setter::tail) || w.module != "el")
        .then(|| all.iter().find(|s| s.kind == Some(Kind::UserData)))
        .flatten()
        .map(|s| {
            format!(
                "`{}` not offered: user data on an element with a children or rows block (its place is taken when it \
                 is given, and the host counts an element's place when the element closes: the children's first)",
                s.name
            )
        });
    if left_out.is_some() {
        all.retain(|s| s.kind != Some(Kind::UserData));
    }
    let (bg, ba, banon, f) = (w.b_generics, w.b_args, w.b_anon, w.field);
    let e = format!("self.{f}.enc");
    let ui_expr = if w.state.is_empty() {
        String::new()
    } else {
        format!("&mut *self.{f}")
    };
    let summary: Vec<String> = u
        .groups
        .iter()
        .flat_map(|g| g.members.iter())
        .map(|m| format!("{}{}", m.op, if m.live { "" } else { " (skip)" }))
        .collect();
    let docs = |o: &mut String, ind: &str| {
        for g in &u.groups {
            for m in &g.members {
                let not = if m.live {
                    String::new()
                } else {
                    format!(" (not offered: {})", m.reason)
                };
                writeln!(o, "{ind}/// - `{}`{not}", crystal_sig(m)).unwrap();
            }
        }
        if let Some(why) = &left_out {
            writeln!(o, "{ind}/// - {why}").unwrap();
        }
    };
    if first.returns == "nil" && w.module == "el" {
        return statement(u, w, o, shapes, &all, &live, &shape_name, &summary, docs);
    }
    let generic = u.varying.is_some();
    if composite {
        // `Slot`'s method: the slot taken by value (one element), `named` written from it (the composite's name, else
        // the class the line returns: crymbleui's name of a widget without a label)
        if generic || all.is_empty() {
            return Err(format!(
                "{}: a composite builder is one overload with a block",
                u.crystal
            ));
        }
        let Some(Param {
            name,
            ty: Ty::Wired(Kind::Str),
            ..
        }) = req.first()
        else {
            return Err(format!(
                "{}: a composite builder's first parameter is `named : String`",
                u.crystal
            ));
        };
        if name != "named" {
            return Err(format!(
                "{}: a composite builder's first parameter is `named : String`, not `{name}`",
                u.crystal
            ));
        }
        let mut params = String::new();
        let mut writes = format!("ui.enc.str(self.name.unwrap_or({:?})); ", first.returns);
        for p in &req[1..] {
            let n = ident(&p.name);
            let Ty::Wired(k) = &p.ty else {
                unreachable!("a live overload's required parameter is wired")
            };
            write!(params, ", {n}: {}", param_ty(k, w.state)?).unwrap();
            write!(
                writes,
                "{} ",
                encode(k, &n, "ui.enc", "&mut *ui", &format!("&crate::shapes::{shape_name}"))?
            )
            .unwrap();
        }
        writeln!(o, "impl<'u, S: 'static> crate::Slot<'u, S> {{").unwrap();
        writeln!(
            o,
            "    /// crymbleui's `{}` as a composite's one element, named by the composite (dump ops {}):",
            u.crystal,
            summary.join(", ")
        )
        .unwrap();
        docs(o, "    ");
        writeln!(
            o,
            "    pub fn {}(self{params}) -> crate::compose::{ty}<'u, S> {{",
            u.rust
        )
        .unwrap();
        writeln!(
            o,
            "        let ui = self.ui;\n        let at = ui.enc.open(&crate::shapes::{shape_name});\n        {writes}\n        crate::compose::{ty} {{ ui, at, given: 0, open: true }}\n    }}\n}}"
        )
        .unwrap();
        writeln!(
            shapes,
            "    pub static {shape_name}: crate::rt::Shape = {};",
            shape(live[0], &all, &u.crystal)
        )
        .unwrap();
    }
    // the method on the owner
    let (vbound, varg, shape_of) = match &u.varying {
        Some(_) => (format!("{ty}Value"), ", V", "V::SHAPE".to_string()),
        None => (String::new(), "", format!("&crate::shapes::{shape_name}")),
    };
    let leaf = all.is_empty();
    // a block with no empty value (`element_kind`): the method's last argument, `f` writing its one element
    let arg_block = live
        .iter()
        .flat_map(|g| g.members.iter().filter(|m| m.live))
        .any(|m| matches!(&m.block, Block::Ret(k) if element_kind(k)));
    if arg_block && (!leaf || generic || composite || live.len() > 1 || w.state.is_empty()) {
        return Err(format!(
            "{}: a block that makes one element is generated as the method's argument, for one overload in a build \
             with no optional parameter",
            u.crystal
        ));
    }
    let ret = if leaf {
        String::new()
    } else {
        format!(" -> crate::{}::{ty}{banon}{varg}>", w.module)
    };
    if !composite {
        writeln!(o, "impl{} {} {{", w.impl_generics, w.ty).unwrap();
        writeln!(
            o,
            "    /// crymbleui's `{}` (dump ops {}; rule {}):",
            u.crystal,
            summary.join(", "),
            u.rule
        )
        .unwrap();
        docs(o, "    ");
        let mut params = String::new();
        let mut writes = String::new();
        for (j, p) in req.iter().enumerate() {
            let n = ident(&p.name);
            match &u.varying {
                Some((vp, vn)) if *vp == j => {
                    write!(params, ", {}: V", ident(vn)).unwrap();
                    write!(writes, "{}.put(&mut self.enc); ", ident(vn)).unwrap();
                }
                _ => {
                    let Ty::Wired(k) = &p.ty else {
                        unreachable!("a live overload's required parameter is wired")
                    };
                    write!(params, ", {n}: {}", param_ty(k, w.state)?).unwrap();
                    let ui_self = if w.state.is_empty() {
                        String::new()
                    } else {
                        "&mut *self".into()
                    };
                    write!(writes, "{} ", encode(k, &n, "self.enc", &ui_self, &shape_of)?).unwrap();
                }
            }
        }
        let (gen_decl, ret) = if generic {
            (format!("<V: crate::{vbound}>"), ret)
        } else if arg_block {
            write!(params, ", f: impl FnOnce(&mut {}) -> R", w.ty).unwrap();
            ("<R>".to_string(), " -> R".to_string())
        } else {
            (String::new(), ret)
        };
        writeln!(o, "    pub fn {}{gen_decl}(&mut self{params}){ret} {{", u.rust).unwrap();
        writeln!(o, "        let at = self.enc.open({shape_of});").unwrap();
        writeln!(o, "        {writes}").unwrap();
        if arg_block {
            writeln!(
                o,
                "        crate::rt::close_args(&mut self.enc, {shape_of}, at, 0);\n        crate::rt::element(self, {shape_of}, f)"
            )
            .unwrap();
        } else if leaf {
            writeln!(o, "        crate::rt::close(&mut self.enc, {shape_of}, at, 0);").unwrap();
        } else {
            let ph = if generic { ", v: std::marker::PhantomData" } else { "" };
            writeln!(
                o,
                "        crate::{}::{ty} {{ {f}: self, at, given: 0, open: true{ph} }}",
                w.module
            )
            .unwrap();
        }
        writeln!(o, "    }}\n}}").unwrap();
        // the shapes, and for rule 2 the sealed trait over the variants
        if let Some((vp, vn)) = &u.varying {
            writeln!(
                o,
                "/// The Rust types `{}`'s parameter `{vn}` takes, one per crymbleui overload (sealed)",
                u.rust
            )
            .unwrap();
            writeln!(o, "pub trait {vbound}: crate::seal::Value {{").unwrap();
            writeln!(o, "    #[doc(hidden)]\n    const SHAPE: &'static crate::rt::Shape;\n    #[doc(hidden)]\n    fn put(self, e: &mut crate::rt::Encoder);\n}}").unwrap();
            for (vi, g) in live.iter().enumerate() {
                let sn = format!("{shape_name}_{vi}");
                writeln!(
                    shapes,
                    "    pub static {sn}: crate::rt::Shape = {};",
                    shape(g, &all, &u.crystal)
                )
                .unwrap();
                let p = g.members[0].params.iter().filter(|p| p.required).nth(*vp).unwrap();
                let Ty::Wired(k) = &p.ty else { unreachable!() };
                for (t, put) in variant_types(k)? {
                    seals.insert(t.clone());
                    let g = if t.contains("<S,") { "<S>" } else { "" };
                    writeln!(
                    o,
                    "impl{g} crate::{vbound} for {t} {{\n    const SHAPE: &'static crate::rt::Shape = &crate::shapes::{sn};\n    fn put(self, e: &mut crate::rt::Encoder) {{ {put} }}\n}}"
                )
                .unwrap();
                }
            }
        } else {
            writeln!(
                shapes,
                "    pub static {shape_name}: crate::rt::Shape = {};",
                shape(live[0], &all, &u.crystal)
            )
            .unwrap();
        }
    }
    if leaf {
        return Ok(());
    }
    // the builder
    let vdecl = if generic {
        format!(", V: crate::{vbound}")
    } else {
        String::new()
    };
    writeln!(
        module,
        "    /// The builder of `{}`'s optional arguments; written when it drops",
        u.rust
    )
    .unwrap();
    writeln!(
        module,
        "    pub struct {ty}{bg}{vdecl}> {{\n        pub(crate) {f}: &'u mut {},\n        pub(crate) at: usize,\n        pub(crate) given: u64,\n        pub(crate) open: bool,{}\n    }}",
        w.ty,
        if generic { "\n        pub(crate) v: std::marker::PhantomData<V>," } else { "" }
    )
    .unwrap();
    // a build's builder dropped open while a panic unwinds leaves its element open (`rt::drop_open`); a paint list's
    // is not sent when its paint panics
    let (open, close) = if w.state.is_empty() {
        (
            "self.open && !std::thread::panicking()",
            format!("crate::rt::close(&mut {e}, {shape_of}, self.at, self.given);"),
        )
    } else {
        (
            "self.open",
            format!(
                "crate::rt::drop_open(&mut *self.{}, {shape_of}, self.at, self.given);",
                w.field
            ),
        )
    };
    writeln!(
        module,
        "    impl{bg}{vdecl}> Drop for {ty}{ba}{varg}> {{\n        fn drop(&mut self) {{\n            if {open} {{\n                {close}\n            }}\n        }}\n    }}"
    )
    .unwrap();
    // setters: on the generic builder when every variant has them, else on each variant's own type
    let mut by_impl: BTreeMap<String, String> = BTreeMap::new();
    for (ui_idx, s) in all.iter().enumerate() {
        let body = setter(s, ui_idx, &e, &ui_expr, &shape_of, w)?;
        let owners: Vec<usize> = live
            .iter()
            .enumerate()
            .filter(|(_, g)| g.setters.iter().any(|x| x.name == s.name))
            .map(|(i, _)| i)
            .collect();
        if !generic || owners.len() == live.len() {
            by_impl
                .entry(format!("impl{bg}{vdecl}> {ty}{ba}{varg}>"))
                .or_default()
                .push_str(&body);
        } else {
            let (vp, _) = u.varying.as_ref().unwrap();
            for vi in owners {
                let p = live[vi].members[0]
                    .params
                    .iter()
                    .filter(|p| p.required)
                    .nth(*vp)
                    .unwrap();
                let Ty::Wired(k) = &p.ty else { unreachable!() };
                for (t, _) in variant_types(k)? {
                    let b = body.replace("V::SHAPE", &format!("<{t} as crate::{vbound}>::SHAPE"));
                    by_impl
                        .entry(format!("impl{bg}> {ty}{ba}, {t}>"))
                        .or_default()
                        .push_str(&b);
                }
            }
        }
    }
    // `.handle()`: an element's builder closes with the handle slot, answering the widget's handle; its class is the
    // one every overload of the method returns (none: the method has no `.handle()`). Not on an element that takes
    // children or rows: a container closes with its block, and its handle would close it empty
    let returns: BTreeSet<&str> = live
        .iter()
        .flat_map(|g| g.members.iter().filter(|m| m.live))
        .map(|m| m.returns.as_str())
        .collect();
    if w.module == "el"
        && !all.iter().any(Setter::tail)
        && let [class] = returns.into_iter().collect::<Vec<_>>()[..]
        && classes.contains(class)
    {
        if all.iter().any(|s| s.name == "handle") {
            return Err(format!(
                "{}: a parameter named `handle`, the name of a builder's handle: rename it in crymbleui",
                u.crystal
            ));
        }
        // an element given user data holds its place already: `.handle()` answers that one
        let again = match all.iter().position(|s| s.kind == Some(Kind::UserData)) {
            Some(i) => format!("self.given & (1 << {i}) != 0"),
            None => "false".into(),
        };
        by_impl
            .entry(format!("impl{bg}{vdecl}> {ty}{ba}{varg}>"))
            .or_default()
            .push_str(&format!(
                "        /// The widget this element places, as a [`Handle`](crate::Handle) (crymbleui's `b = {}(..)`):\n        /// closes the element. In `build` only\n        pub fn handle(mut self) -> crate::Handle<crate::widget::{class}> {{\n            let h = crate::rt::close_handle(&mut {e}, {shape_of}, self.at, self.given, {again});\n            self.open = false;\n            h\n        }}\n",
                u.crystal
            ));
    }
    for (head, body) in by_impl {
        writeln!(module, "    {head} {{\n{body}    }}").unwrap();
    }
    Ok(())
}

// A statement (an element answering nil: `on_closed`): no builder - its required arguments and its block (a hook, kept
// as long as crymbleui keeps it) are the method's parameters, and it is written at once
#[allow(clippy::too_many_arguments)]
fn statement(
    u: &Unit,
    w: &Owner,
    o: &mut String,
    shapes: &mut String,
    all: &[Setter],
    live: &[&Group],
    shape_name: &str,
    summary: &[String],
    docs: impl Fn(&mut String, &str),
) -> Result<(), String> {
    let first = live[0].members.iter().find(|m| m.live).unwrap();
    let Block::Cb(payload) = &first.block else {
        return Err(format!("{}: a statement without a block", u.crystal));
    };
    if live.len() > 1 || u.varying.is_some() || all.iter().any(|s| !s.block) {
        return Err(format!(
            "{}: a statement with overloads or optional arguments is not generated (crymbleui's statements have neither)",
            u.crystal
        ));
    }
    let s = w.state;
    writeln!(o, "impl{} {} {{", w.impl_generics, w.ty).unwrap();
    writeln!(
        o,
        "    /// crymbleui's `{}` (dump ops {}; a statement: it places no widget, and its block is kept as long as\n    /// crymbleui keeps it, whichever build is live):",
        u.crystal,
        summary.join(", ")
    )
    .unwrap();
    docs(o, "    ");
    let mut params = String::new();
    let mut writes = String::new();
    for p in first.params.iter().filter(|p| p.required) {
        let Ty::Wired(k) = &p.ty else {
            unreachable!("a live overload's required parameter is wired")
        };
        let n = ident(&p.name);
        write!(params, ", {n}: {}", param_ty(k, s)?).unwrap();
        write!(writes, "{} ", encode(k, &n, "self.enc", "&mut *self", "")?).unwrap();
    }
    let mut sig = format!("impl FnMut(&mut crate::State<'_, {s}>");
    let mut reads = String::new();
    let mut args = String::new();
    for (i, k) in payload.iter().enumerate() {
        write!(sig, ", {}", owned(k)?).unwrap();
        write!(reads, "let a{i} = <{} as crate::Wire>::get(r); ", owned(k)?).unwrap();
        write!(args, ", a{i}").unwrap();
    }
    let r = if payload.is_empty() { "_r" } else { "r" };
    let sh = format!("&crate::shapes::{shape_name}");
    writeln!(
        o,
        "    pub fn {}(&mut self{params}, mut f: {sig}) + 'static) {{",
        u.rust
    )
    .unwrap();
    // its block registered first: a statement refused (inside a composite, in a matrix's cell) has written nothing
    writeln!(
        o,
        "        let h = crate::rt::hook(self, {:?}, move |s, {r}| {{ {reads}f(s{args}) }});",
        u.crystal
    )
    .unwrap();
    writeln!(o, "        let at = self.enc.open({sh});").unwrap();
    writeln!(o, "        {writes}").unwrap();
    writeln!(o, "        self.enc.slot({sh}, 0);\n        self.enc.u32(h);").unwrap();
    writeln!(o, "        crate::rt::close(&mut self.enc, {sh}, at, 1);\n    }}\n}}").unwrap();
    writeln!(
        shapes,
        "    pub static {shape_name}: crate::rt::Shape = {};",
        shape(live[0], all, &u.crystal)
    )
    .unwrap();
    Ok(())
}

// The widget classes (`class` lines): markers in `widget`, each a `WidgetClass` with its number; a handle's properties
// (`prop` lines) as methods of one `impl Handle<Class>` per class, over the class and every class above it - the
// nearest definition of a name wins, as Crystal dispatches to it: `set_x(v) -> bool`, and `x() -> Option<T>` where the
// property has a getter. Each class has its own impl, so no two impls of one type can meet: whatever names and types
// crymbleui's classes give their setters, the generator takes them.
fn widget_classes(d: &Dump, o: &mut String) -> Result<(), String> {
    let by_name: BTreeMap<&str, &Class> = d.classes.iter().map(|c| (c.name.as_str(), c)).collect();
    writeln!(
        o,
        "/// crymbleui's widget classes, as the types of [`Handle`]s: `Handle<Button>`, `find::<Button>(id)`."
    )
    .unwrap();
    writeln!(o, "/// A marker names a class and is never made.\npub mod widget {{").unwrap();
    for (i, c) in d.classes.iter().enumerate() {
        let n = &c.name;
        let parent = c
            .parent
            .as_deref()
            .map(|p| format!(", below `{p}`"))
            .unwrap_or_default();
        writeln!(
            o,
            "    /// crymbleui's `{n}`{parent}\n    #[derive(Debug)]\n    pub enum {n} {{}}"
        )
        .unwrap();
        writeln!(o, "    impl crate::WidgetClass for {n} {{\n        const CLASS: u32 = {i};\n    }}\n    impl crate::seal::Class for {n} {{}}").unwrap();
    }
    writeln!(o, "}}").unwrap();
    for c in &d.classes {
        // the chain's properties, the nearest of each name
        let mut props: Vec<(&str, &Prop)> = Vec::new();
        let mut at = Some(c);
        for _ in 0..=d.classes.len() {
            let Some(x) = at else { break };
            for p in &x.props {
                if !props.iter().any(|(_, q)| q.name == p.name) {
                    props.push((&x.name, p));
                }
            }
            at = match &x.parent {
                None => None,
                Some(p) => Some(
                    *by_name
                        .get(p.as_str())
                        .ok_or_else(|| format!("class {}: no class {p}", x.name))?,
                ),
            };
        }
        if at.is_some() {
            return Err(format!("class {}: its parents loop", c.name));
        }
        if props.is_empty() {
            continue;
        }
        let n = &c.name;
        writeln!(
            o,
            "/// The properties of crymbleui's `{n}`, its own and those of the classes above it\nimpl crate::Handle<crate::widget::{n}> {{"
        )
        .unwrap();
        for (owner, p) in props {
            let x = &p.name;
            let (t, body) = (param_ty(&p.set, "")?, encode(&p.set, "v", "e", "", "")?);
            writeln!(
                o,
                "    /// crymbleui's `{owner}#{x}=` (`{}`): written at once into the widget, no rebuild; `false` when the handle\n    /// is no longer valid (nothing written). Through a handle of the build being written: sent after the build's\n    /// root, shown in its first frame",
                p.set_token
            )
            .unwrap();
            writeln!(
                o,
                "    pub fn set_{x}(self, v: {t}) -> bool {{\n        crate::handle::set(self, {}, \"{x}\", move |e| {{ {body} }})\n    }}",
                p.number
            )
            .unwrap();
            if let Some(g) = &p.get {
                writeln!(
                    o,
                    "    /// crymbleui's `{owner}#{x}` (`{}`): `None` when the handle is no longer valid, or is one of the build\n    /// being written (its widget is made when crymbleui replays the build)",
                    p.get_token
                )
                .unwrap();
                writeln!(
                    o,
                    "    pub fn {}(self) -> Option<{}> {{\n        crate::handle::get(self, {})\n    }}",
                    ident(x),
                    owned(g)?,
                    p.number
                )
                .unwrap();
            }
        }
        writeln!(o, "}}").unwrap();
    }
    Ok(())
}

// A rule-2 variant's Rust types and how each writes itself
fn variant_types(k: &Kind) -> Result<Vec<(String, String)>, String> {
    Ok(match k {
        Kind::Str => vec![
            ("&str".into(), "e.str(self);".into()),
            ("String".into(), "e.str(&self);".into()),
            ("&String".into(), "e.str(self);".into()),
        ],
        Kind::F64 => vec![("f64".into(), "e.f64(self);".into())],
        Kind::Bytes => vec![("&[u8]".into(), "crate::wire::put_bytes(&mut e.buf, self);".into())],
        Kind::Array(a) if **a == Kind::Str => {
            vec![
                ("&[&str]".into(), "e.strs(self);".into()),
                ("&[String]".into(), "e.strs(self);".into()),
            ]
        }
        Kind::Array(a) => vec![(format!("&[{}]", owned(a)?), "e.slice(self);".into())],
        Kind::Set(_) => vec![(format!("&{}", owned(k)?), "e.put(self);".into())],
        Kind::Cb(_)
        | Kind::Fn(..)
        | Kind::El
        | Kind::Foreign
        | Kind::Decoration
        | Kind::Grid
        | Kind::Timer
        | Kind::UserData => {
            return Err(format!("rule 2 over a {k:?} parameter"));
        }
        // the state's type is the impl's own parameter `S` (`impl<S> .. for crate::Binding<S, bool>`)
        Kind::Bind(v) => vec![(
            format!("crate::Binding<S, {}>", owned(v)?),
            "crate::binding::place(e, self, Self::SHAPE);".into(),
        )],
        // a value struct by value, and by reference: a value named once is put where it is shown, never cloned
        Kind::Struct(_) => vec![
            (owned(k)?, "e.put(&self);".into()),
            (format!("&{}", owned(k)?), "e.put(self);".into()),
        ],
        k => vec![(owned(k)?, "e.put(&self);".into())],
    })
}

fn setter(s: &Setter, u: usize, e: &str, ui: &str, shape: &str, w: &Owner) -> Result<String, String> {
    let mut o = String::new();
    let n = ident(&s.name);
    if s.tail == Some(Tail::Children) {
        // a composite's element: its children place it, and answer that (`Composite::build`'s one element)
        let (placed, ret, end) = if w.module == "compose" {
            (
                "; they place the composite's one element",
                " -> crate::Placed<'u>",
                "\n            crate::Placed(std::marker::PhantomData)",
            )
        } else {
            ("", "", "")
        };
        writeln!(o, "        /// The children, built into it (crymbleui's block){placed}").unwrap();
        writeln!(
            o,
            "        pub fn children(mut self, f: impl FnOnce(&mut {})){ret} {{",
            w.ty
        )
        .unwrap();
        // open until its children end: a panic out of them leaves it open (its builder's drop)
        writeln!(o, "            self.given |= 1 << {u};").unwrap();
        writeln!(
            o,
            "            crate::rt::close_args(&mut {e}, {shape}, self.at, self.given);"
        )
        .unwrap();
        writeln!(
            o,
            "            let outer = {e}.enter();\n            f(&mut *self.{});\n            {e}.leave(outer);\n            {e}.end_children();\n            self.open = false;{end}\n        }}",
            w.field
        )
        .unwrap();
        return Ok(o);
    }
    if s.tail == Some(Tail::Rows) {
        if w.state.is_empty() {
            return Err("rows of elements outside a build".into());
        }
        writeln!(
            o,
            "        /// The rows, built into it (crymbleui's block, its value `Array(Array(Widget))`): each `g.row(|ui| ..)` one\n        /// row, each element written into that `ui` one cell"
        )
        .unwrap();
        writeln!(
            o,
            "        pub fn rows(mut self, f: impl FnOnce(&mut crate::Rows<'_, {}>)) {{",
            w.state
        )
        .unwrap();
        writeln!(o, "            self.given |= 1 << {u};").unwrap();
        writeln!(
            o,
            "            crate::rt::close_args(&mut {e}, {shape}, self.at, self.given);\n            crate::rt::rows(&mut *self.{}, f);\n            self.open = false;\n        }}",
            w.field
        )
        .unwrap();
        return Ok(o);
    }
    let k = s.kind.as_ref().unwrap();
    if *k == Kind::UserData {
        if ui.is_empty() {
            return Err("user data outside a build".into());
        }
        writeln!(
            o,
            "        /// `{}`: crymbleui's user data, string pairs the app hangs on the widget (a key given twice: the last).\n        /// Read back through the widget's handle, [`Handle::user_data`](crate::Handle::user_data) - the one\n        /// [`hovered_widget`](crate::Commands::hovered_widget) answers, too: the element becomes a handle of the build.\n        /// Given again, it replaces the pairs. In `build` only",
            s.name
        )
        .unwrap();
        writeln!(
            o,
            "        pub fn {n}(mut self, v: &[(impl AsRef<str>, impl AsRef<str>)]) -> Self {{\n            let again = self.given & (1 << {u}) != 0;\n            self.given |= 1 << {u};\n            crate::rt::user_data({ui}, again, v);\n            self\n        }}"
        )
        .unwrap();
        return Ok(o);
    }
    let (t, body) = match k {
        Kind::Opt(inner) => (
            param_ty(inner, w.state)?,
            format!("{e}.tag(1); {}", encode(inner, "v", e, ui, shape)?),
        ),
        k => (param_ty(k, w.state)?, encode(k, "v", e, ui, shape)?),
    };
    match k {
        Kind::Cb(p) => {
            let ps: Vec<String> = p.iter().map(owned).collect::<Result<_, _>>()?;
            let what = if s.block { "crymbleui's block" } else { "a callback" };
            writeln!(
                o,
                "        /// `{}`: {what}, run with the state{}",
                s.name,
                if ps.is_empty() {
                    String::new()
                } else {
                    format!(" and `({})`", ps.join(", "))
                }
            )
            .unwrap();
        }
        Kind::Fn(..) | Kind::Opt(_) if matches!(k, Kind::Fn(..)) || matches!(k, Kind::Opt(i) if matches!(**i, Kind::Fn(..))) => {
            writeln!(
                o,
                "        /// `{}`: {}, a function crymbleui calls for a value - with its arguments alone, whenever it lays out\n        /// while this build is live. It gets no state; a call that reaches crymbleui from inside it (`find`, a handle's\n        /// setter) lands as it would from a Crystal proc during layout; `after` or `every` inside it panics (a function\n        /// keeps nothing)",
                s.name,
                doc_kind(s)
            )
            .unwrap()
        }
        _ => writeln!(o, "        /// `{}`: {}", s.name, doc_kind(s)).unwrap(),
    }
    writeln!(o, "        pub fn {n}(mut self, v: {t}) -> Self {{").unwrap();
    writeln!(o, "            self.given |= 1 << {u};\n            {e}.slot({shape}, {u});\n            {body}\n            self\n        }}").unwrap();
    Ok(o)
}

// `find` and `root`, methods of every app's `Commands` (the handle calls of host/docs/dump_format.md, "Handles": no
// dump line)
const FIND: &str = "    /// crymbleui's `find(id)` with its class test (`find(id).as?(C)`): the LIVE tree's widget of `id` when it is a
    /// `C`, as a [`Handle`] - in `build` the last build's tree, as Crystal's `find` answers there; `None`
    /// before the first build is live, or when no widget of the tree has the id or it is of another class. On the GUI
    /// thread only, in a callback of the running app (`build`, an action, a command block, a custom widget's paint).
    /// A container (an element with a children or rows block has no `.handle()`) is reached this way: give it an `id`
    fn find<C: crate::WidgetClass>(&self, id: &str) -> Option<crate::Handle<C>> {
        crate::handle::find(id)
    }
    /// crymbleui's `hovered_widget`: the LIVE tree's widget under the pointer, as a [`Handle`] - an
    /// element given user data (`.user_data(..)`) answers the handle its build gave it, so its
    /// [`user_data`](crate::Handle::user_data) reads its pairs. `None` when the pointer is over nothing (or nowhere
    /// yet). In `on_hover_change`, which crymbleui runs whenever it derives the hover (a move, a frame after something
    /// moved under a still pointer), it is the widget the hook fires for; in `build` the last build's, as Crystal's
    /// `hovered_widget` is there. Where `find` runs
    fn hovered_widget(&self) -> Option<crate::Handle<crate::widget::Widget>> {
        crate::handle::hovered()
    }
    /// crymbleui's `@root`: the LIVE tree's root, as a [`Handle`] - in `build` the last build's tree, as
    /// Crystal's `@root` is there; `None` in the first build (no tree is live yet). Its widgets of a class:
    /// [`find_all`](crate::Handle::find_all). Where `find` runs. A write through it (or through a handle `find_all`
    /// answered from it) in `build` reaches that previous, still live tree AT ONCE, not after the new build's root; the
    /// new build's widgets keep only what crymbleui carries over by reconciling (a panel's `closed`), as in Crystal
    fn root(&self) -> Option<crate::Handle<crate::widget::Widget>> {
        crate::handle::root()
    }
";

// Commands (methods on the state), queries (free functions), value-struct methods (`&self` methods when the first
// parameter is the receiver `self`, else associated functions): each a `call` through the table, named by the
// overload rule as the builders are
fn calls(d: &Dump, o: &mut String) -> Result<(), String> {
    let mut sets = vec![Set::Query, Set::Command];
    // the owners of `method` lines: the value structs, and a timer's (its methods' receiver is the `timer` kind)
    let mut owners: BTreeSet<&str> = d.structs.iter().map(|s| s.name.as_str()).collect();
    owners.extend(d.ops.iter().filter_map(|o| match &o.set {
        Set::Method(s) => Some(s.as_str()),
        _ => None,
    }));
    sets.extend(owners.into_iter().map(|s| Set::Method(s.into())));
    // the query owners whose class defs the dump lists: one type each, which nothing constructs
    let globals: BTreeSet<&str> = d
        .ops
        .iter()
        .filter_map(|o| match &o.set {
            Set::Global(s) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    for g in &globals {
        if d.structs.iter().any(|x| &x.name == g) || d.enums.iter().any(|x| &x.name == g) {
            let op = d.ops.iter().find(|o| o.set == Set::Global(g.to_string())).unwrap();
            return Err(format!("{g}.{}: the owner {g} is the name of a value type", op.name));
        }
        writeln!(
            o,
            "/// crymbleui's `{g}`: process-wide state, read and set from any callback (and between a test's acts) on the\n\
             /// GUI thread, as a Crystal app calls `{g}`'s class defs from anywhere\n#[non_exhaustive]\npub struct {g};"
        )
        .unwrap();
    }
    sets.extend(globals.into_iter().map(|s| Set::Global(s.into())));
    let mut commands = String::new();
    for set in &sets {
        for u in units(d, set)? {
            let live: Vec<&Op> = u.groups.iter().flat_map(|g| &g.members).filter(|m| m.live).collect();
            let op = match live[..] {
                [] => continue,
                [op] => op,
                _ => {
                    return Err(format!(
                        "{}: two calls merge under one name; a call has no setter to choose by",
                        u.crystal
                    ));
                }
            };
            let recv = matches!(op.set, Set::Method(_)) && op.params.first().is_some_and(|p| p.name == "self");
            let timer = recv && op.params[0].ty == Ty::Wired(Kind::Timer);
            if let Set::Method(s) = &op.set
                && !timer
                && !d.structs.iter().any(|x| &x.name == s)
            {
                return Err(format!(
                    "{s}.{}: a method of neither a value struct nor a timer",
                    op.name
                ));
            }
            let mut params = String::new();
            let mut writes = String::from(match (recv, timer) {
                (true, true) => "e.u32(self.id); ",
                (true, false) => "e.put(self); ",
                _ => "",
            });
            for p in op.params.iter().skip(usize::from(recv)).filter(|p| p.required) {
                let Ty::Wired(k) = &p.ty else { unreachable!() };
                if matches!(k, Kind::Cb(_) | Kind::Fn(..) | Kind::Timer) {
                    return Err(format!("{}: a {k:?} parameter of a call", op.name));
                }
                write!(params, ", {}: {}", ident(&p.name), param_ty(k, "")?).unwrap();
                write!(writes, "{} ", encode(k, &ident(&p.name), "e", "", "")?).unwrap();
            }
            let ret = match op.returns.as_str() {
                "nil" => None,
                t => Some(parse_kind(t).map_err(|m| format!("{}: {m}", op.name))?),
            };
            // a command whose block may run again answers the timer that stops it (`every`): its block is an FnMut, kept
            // until that timer is cancelled; one that answers nothing runs its block once (`after`): an FnOnce
            let repeats = ret == Some(Kind::Timer);
            if repeats && (op.set != Set::Command || !matches!(op.block, Block::Cb(_))) {
                return Err(format!("{}: a timer answers only a command with a block", op.name));
            }
            if let Block::Cb(payload) = &op.block {
                if op.set != Set::Command || (ret.is_some() && !repeats) {
                    return Err(format!(
                        "{}: a block on a query, or on a command that answers a value other than a timer",
                        op.name
                    ));
                }
                let mut sig = String::from(if repeats {
                    "impl FnMut(&mut crate::State<'_, Self>"
                } else {
                    "impl FnOnce(&mut crate::State<'_, Self>"
                });
                let mut reads = String::new();
                let mut args = String::new();
                for (i, k) in payload.iter().enumerate() {
                    write!(sig, ", {}", owned(k)?).unwrap();
                    write!(reads, "let a{i} = <{} as crate::Wire>::get(r); ", owned(k)?).unwrap();
                    write!(args, ", a{i}").unwrap();
                }
                write!(params, ", f: {sig}) + 'static").unwrap();
                let r = if payload.is_empty() { "_r" } else { "r" };
                let (keep, f) = if repeats {
                    ("repeating_block", "let mut f = f; ")
                } else {
                    ("command_block", "")
                };
                write!(
                    writes,
                    "e.slot_raw({}); {f}let slot = crate::rt::{keep}::<Self>(move |s, {r}| {{ {reads}f(s{args}) }}); e.u32(slot); ",
                    op.params.len()
                )
                .unwrap();
            }
            let ret_ty = match &ret {
                Some(Kind::Timer) => " -> crate::Timer".into(),
                Some(k) => format!(" -> {}", owned(k)?),
                None => String::new(),
            };
            // the Rust name of the call, as an application writes it: what a refusal names
            let rn = u.rust.trim_start_matches("r#");
            let path = match &op.set {
                Set::Global(g) => format!("{g}::{rn}"),
                Set::Method(_) if timer => format!("Timer::{rn}"),
                Set::Method(m) => format!("{m}::{rn}"),
                _ => rn.to_string(),
            };
            let call = match ret {
                Some(Kind::Timer) => format!("crate::rt::timer::<Self>(slot, {}, {path:?}, &e)", op.op),
                Some(_) => format!("crate::rt::call({}, {path:?}, &e)", op.op),
                None => format!("let () = crate::rt::call({}, {path:?}, &e);", op.op),
            };
            // a Globals def that answers nothing writes crymbleui's process-wide state: never inside a build, which
            // crymbleui replays after it returns (host/docs/dump_format.md, "Globals")
            let guard = match (&op.set, &ret) {
                (Set::Global(_), None) => format!("crate::rt::writes_global({path:?}); "),
                _ => String::new(),
            };
            let optional = op.params.iter().filter(|p| !p.required).count();
            let note = if optional > 0 {
                format!(" ({optional} optional parameters not offered: crymbleui's defaults apply)")
            } else {
                String::new()
            };
            let sig = match &op.set {
                Set::Global(g) => format!("{g}.{}", crystal_sig(op)),
                _ => crystal_sig(op),
            };
            let doc = format!("crymbleui's `{sig}` (dump op {}){note}", op.op);
            let body = format!("{guard}let mut e = crate::rt::Encoder::call(); {writes}e.end_args(); {call}");
            let name = &u.rust;
            match &op.set {
                Set::Command => {
                    writeln!(
                        commands,
                        "    /// {doc}\n    fn {name}(&self{params}){ret_ty} {{\n        {body}\n    }}"
                    )
                    .unwrap();
                }
                Set::Query => {
                    let params = params.trim_start_matches(", ");
                    writeln!(o, "/// {doc}: a call into crymbleui, on the GUI thread only").unwrap();
                    writeln!(o, "pub fn {name}({params}){ret_ty} {{\n    {body}\n}}").unwrap();
                }
                Set::Global(g) => {
                    let params = params.trim_start_matches(", ");
                    writeln!(
                        o,
                        "impl crate::{g} {{\n    /// {doc}: a call into crymbleui, on the GUI thread only\n    pub fn {name}({params}){ret_ty} {{\n        {body}\n    }}\n}}"
                    )
                    .unwrap();
                }
                Set::Method(_) if timer => {
                    // the call alone, behind the crate's own `Timer` method of that name, which also frees the block
                    writeln!(
                        o,
                        "impl crate::Timer {{\n    /// {doc}: a call into crymbleui, on the GUI thread only\n    pub(crate) fn call_{name}(&self{params}){ret_ty} {{\n        {body}\n    }}\n}}"
                    )
                    .unwrap();
                }
                Set::Method(s) => {
                    let st = d.structs.iter().find(|x| &x.name == s).unwrap();
                    if name == "new" || st.consts.iter().any(|c| c.0.eq_ignore_ascii_case(name)) {
                        return Err(format!("{s}.{}: the name of a generated item", op.name));
                    }
                    let (recv, params) = if recv {
                        ("&self", params.as_str())
                    } else {
                        ("", params.trim_start_matches(", "))
                    };
                    writeln!(
                        o,
                        "impl crate::{s} {{\n    /// {doc}: a call into crymbleui, on the GUI thread only"
                    )
                    .unwrap();
                    writeln!(
                        o,
                        "    pub fn {name}({recv}{params}){ret_ty} {{\n        {body}\n    }}\n}}"
                    )
                    .unwrap();
                }
                Set::Element | Set::Compose | Set::Paint => unreachable!(),
            }
        }
    }
    writeln!(o, "/// What an action or a command block asks of crymbleui outside the build (`Host::Commands`), as methods on the").unwrap();
    writeln!(
        o,
        "/// state: `s.quit()`, `s.after(delay, |s| ..)`, `s.every(interval, |s| ..)`; also `self.every(..)` in a build. An app\n\
         /// starts its timers in `start`: a timer its first build starts never runs (as in crymbleui, whose first build comes\n\
         /// before its scheduler; headless and in a window), a later build's runs. The `Timer` that `every` answers is\n\
         /// cancelled in a callback of its app; once its app ended, or while it ends (a guard in its state whose `Drop`\n\
         /// cancels it), it stops nothing; its live app's `Timer` cancelled where no callback runs (a test between its acts)\n\
         /// panics, except while a panic unwinds (it stops nothing there). Implemented for every `App`; sealed."
    )
    .unwrap();
    commands.push_str(FIND);
    writeln!(
        o,
        "pub trait Commands: crate::App + seal::Commands {{\n{commands}}}\nimpl<A: crate::App> Commands for A {{}}"
    )
    .unwrap();
    Ok(())
}
