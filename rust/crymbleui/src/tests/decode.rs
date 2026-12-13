// The test decoder: reads an encoded build (or paint list) back by the dump, as the host's replay does, and
// renders it as text, one element per line: every encoding test checks what it reads (the host's replay reads the
// same bytes in the cross-check, tools/crosscheck.sh). Written from host/docs/dump_format.md's wire and
// framing, not from the encoder.

use crate::boundary::fake;
use crate::generator::{Block, Dump, Kind, Op, Set, Ty, parse};
use std::fmt::Write as _;

/// The dump the crate is generated from
pub(crate) const VOCAB: &str = include_str!("../../vocab.txt");

/// The dump, parsed once per test process: a parse is some 55 s under Miri, which runs the tests one after another in
/// one process, and a test that asked it per question paid it ten times
pub(crate) fn dump() -> &'static Dump {
    static DUMP: std::sync::OnceLock<Dump> = std::sync::OnceLock::new();
    DUMP.get_or_init(|| parse(VOCAB).expect("the dump parses"))
}

pub(crate) struct Decoder<'a> {
    d: &'a Dump,
    b: &'a [u8],
    pos: usize,
    // whether an element so far had the handle slot
    handles: bool,
}

impl<'a> Decoder<'a> {
    pub(crate) fn new(d: &'a Dump, b: &'a [u8]) -> Self {
        Decoder {
            d,
            b,
            pos: 0,
            handles: false,
        }
    }

    fn take(&mut self, n: usize) -> &'a [u8] {
        assert!(
            self.pos + n <= self.b.len(),
            "decoder: {n} bytes at {} of {}",
            self.pos,
            self.b.len()
        );
        let s = &self.b[self.pos..self.pos + n];
        self.pos += n;
        s
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take(2).try_into().unwrap())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn i32(&mut self) -> i32 {
        i32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn f64(&mut self) -> f64 {
        f64::from_le_bytes(self.take(8).try_into().unwrap())
    }

    /// One value of kind `k`, as text
    pub(crate) fn value(&mut self, k: &Kind) -> String {
        match k {
            Kind::Str => {
                let n = self.u32() as usize;
                format!("{:?}", std::str::from_utf8(self.take(n)).expect("decoder: UTF-8"))
            }
            Kind::I32 => self.i32().to_string(),
            Kind::U8 => self.u8().to_string(),
            Kind::Bool => match self.u8() {
                0 => "false".into(),
                1 => "true".into(),
                b => panic!("decoder: a bool byte {b}"),
            },
            Kind::F64 => format!("{:?}", self.f64()),
            Kind::Span => format!("{}ns", i64::from_le_bytes(self.take(8).try_into().unwrap())),
            Kind::Bytes => {
                let n = self.u32() as usize;
                format!("bytes{:?}", self.take(n))
            }
            Kind::Enum(n) => {
                let v = i64::from(self.i32());
                let e = self.d.enums.iter().find(|e| &e.name == n).unwrap();
                if e.flags {
                    return format!("{n}({v})");
                }
                let m = e
                    .members
                    .iter()
                    .find(|m| m.1 == v)
                    .unwrap_or_else(|| panic!("decoder: {n} has no member {v}"));
                format!("{n}::{}", m.0)
            }
            Kind::Struct(n) => {
                let s = self.d.structs.iter().find(|s| &s.name == n).unwrap();
                let fs: Vec<String> = s
                    .fields
                    .iter()
                    .map(|(f, k, _)| format!("{f}: {}", self.value(k)))
                    .collect();
                format!("{n}({})", fs.join(", "))
            }
            Kind::Opt(k) => match self.u8() {
                0 => "nil".into(),
                1 => self.value(k),
                t => panic!("decoder: a nilable tag {t}"),
            },
            Kind::Array(k) => {
                let n = self.u32();
                let v: Vec<String> = (0..n).map(|_| self.value(k)).collect();
                format!("[{}]", v.join(", "))
            }
            Kind::Set(k) => {
                let n = self.u32();
                let v: Vec<String> = (0..n).map(|_| self.value(k)).collect();
                format!("{{{}}}", v.join(", "))
            }
            Kind::Drag if self.u8() == 0 => format!("drag text {}", self.value(&Kind::Str)),
            Kind::Drag => {
                let t = self.value(&Kind::Str);
                let text = self.value(&Kind::Opt(Box::new(Kind::Str)));
                let n = self.u32() as usize;
                let hex: String = self.take(n).iter().map(|b| format!("{b:02x}")).collect();
                format!("drag {t} {text} [{hex}]")
            }
            Kind::Cb(_) => format!("@{}", self.u32()),
            Kind::Fn(..) => format!("fn@{}", self.u32()),
            Kind::Foreign => {
                let kind = self.u32();
                // the label: none, the widget's own, its kind's name sent with it, or the kind's name sent before
                let label = match self.u8() {
                    0 => "nil".to_string(),
                    1 => self.value(&Kind::Str),
                    2 => format!("named {}", self.value(&Kind::Str)),
                    3 => "named".to_string(),
                    t => panic!("decoder: a custom widget's label tag {t}"),
                };
                let n = self.u32() as usize;
                let hex: String = self.take(n).iter().map(|b| format!("{b:02x}")).collect();
                format!("custom {kind} {label} [{hex}]")
            }
            Kind::Decoration => {
                let kind = self.u32();
                let n = self.u32() as usize;
                let hex: String = self.take(n).iter().map(|b| format!("{b:02x}")).collect();
                format!("decoration {kind} [{hex}]")
            }
            Kind::Grid => format!("grid {}", self.u32()),
            Kind::Bind(_) => format!("bind {}", self.u32()),
            Kind::Timer => format!("timer {}", self.u32()),
            Kind::UserData => panic!("decoder: user data never crosses by its slot"),
            Kind::El => panic!("decoder: an element as a value outside a block's value"),
        }
    }

    fn op(&self, set: &Set, op: u32) -> &'a Op {
        let d: &'a Dump = self.d;
        d.ops
            .iter()
            // a composite's twin is numbered among the elements (`compose` lines)
            .find(|o| (&o.set == set || (*set == Set::Element && o.set == Set::Compose)) && o.op == op && o.live)
            .unwrap_or_else(|| panic!("decoder: no {set:?} op {op}"))
    }

    /// A write through a handle of the build (after its root: the handle, the property's number, its value by the
    /// setter's kind) as `write #<handle> Class.prop=value`
    fn write(&mut self, out: &mut String) {
        let (h, n) = (self.u32(), self.u32());
        let d: &'a Dump = self.d;
        let (c, p) = d
            .classes
            .iter()
            .flat_map(|c| c.props.iter().map(move |p| (c, p)))
            .find(|(_, p)| p.number == n)
            .unwrap_or_else(|| panic!("decoder: no property {n}"));
        writeln!(out, "write #{h} {}.{}={}", c.name, p.name, self.value(&p.set)).unwrap();
    }

    /// One element or emitter at `depth`, and (elements) its children
    fn one(&mut self, set: &Set, depth: usize, out: &mut String) {
        let op = u32::from(self.u16());
        let o = self.op(set, op);
        write!(out, "{}{}#{}", "  ".repeat(depth), o.name, o.op).unwrap();
        for p in o.params.iter().filter(|p| p.required) {
            let Ty::Wired(k) = &p.ty else {
                panic!("decoder: a live op with an omitted required parameter")
            };
            write!(out, " {}", self.value(k)).unwrap();
        }
        loop {
            let s = self.u8();
            if s == 0xFF {
                break;
            }
            if s == 0xFD {
                self.handles = true;
                out.push_str(" &handle");
                continue;
            }
            let s = s as usize;
            if s == o.params.len() {
                let Block::Cb(p) = &o.block else {
                    panic!("decoder: {} has no block slot", o.name)
                };
                write!(out, " &block={}", self.value(&Kind::Cb(p.clone()))).unwrap();
                continue;
            }
            let p = o
                .params
                .get(s)
                .unwrap_or_else(|| panic!("decoder: {} has no slot {s}", o.name));
            assert!(!p.required, "decoder: {} slot {s} is a required parameter", o.name);
            let Ty::Wired(k) = &p.ty else {
                panic!("decoder: {} slot {s} has no wire kind", o.name)
            };
            write!(out, " {}={}", p.name, self.value(k)).unwrap();
        }
        out.push('\n');
        match &o.block {
            Block::Children => {
                while u16::from_le_bytes([self.b[self.pos], self.b[self.pos + 1]]) != 0xFFFF {
                    self.one(set, depth + 1, out);
                }
                self.pos += 2;
            }
            Block::Ret(k) => self.lines(k, set, depth + 1, out),
            _ => {}
        }
    }

    /// A block's value that holds elements, one line per array bracket and per element (an array: its items between
    /// `[` and `]`; an element: `one`)
    fn lines(&mut self, k: &Kind, set: &Set, depth: usize, out: &mut String) {
        match k {
            Kind::Array(item) => {
                writeln!(out, "{}[", "  ".repeat(depth)).unwrap();
                for _ in 0..self.u32() {
                    self.lines(item, set, depth + 1, out);
                }
                writeln!(out, "{}]", "  ".repeat(depth)).unwrap();
            }
            Kind::El => self.one(set, depth, out),
            k => panic!("decoder: a block's value {k:?}"),
        }
    }

    /// A whole build (its statements and root, then, behind u16 0xFFFF, the writes through its handles) or paint list,
    /// as text; every byte must be read
    pub(crate) fn all(mut self, set: Set) -> String {
        let mut out = String::new();
        while self.pos < self.b.len() {
            // a build that made handles: its writes, behind 0xFFFF (the tests' builds without may place several roots)
            if self.handles && self.b[self.pos..].starts_with(&[0xFF, 0xFF]) {
                self.pos += 2;
                while self.pos < self.b.len() {
                    self.write(&mut out);
                }
                break;
            }
            self.one(&set, 0, &mut out);
        }
        out
    }

    /// A call's arguments (required in order, a method's receiver `self` first; setter pairs, 0xFF)
    pub(crate) fn call(mut self, set: Set, op: u32) -> String {
        let o = self.op(&set, op);
        let mut out = format!("{}#{}", o.name, o.op);
        for p in o.params.iter().filter(|p| p.required) {
            let Ty::Wired(k) = &p.ty else { unreachable!() };
            write!(out, " {}", self.value(k)).unwrap();
        }
        loop {
            let s = self.u8();
            if s == 0xFF {
                break;
            }
            assert_eq!(
                s as usize,
                o.params.len(),
                "decoder: a call's only setter here is its block"
            );
            write!(out, " &block=@{}", self.u32()).unwrap();
        }
        assert_eq!(self.pos, self.b.len(), "decoder: bytes after the call");
        out
    }
}

/// The build of `app`, through the runtime core, as decoded text
pub(crate) fn tree<A: crate::App>(app: A) -> (String, Vec<u8>, usize) {
    let rt = crate::app::Runtime::new(app);
    assert_eq!(
        fake::build(&rt),
        0,
        "the build failed: {:?}",
        rt.take_failure().map(|p| panic_text(&p))
    );
    let bytes = rt.output().to_vec();
    let d = dump();
    (Decoder::new(d, &bytes).all(Set::Element), bytes, rt.actions())
}

pub(crate) fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}
