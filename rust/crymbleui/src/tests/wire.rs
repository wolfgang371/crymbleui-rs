// Every wire kind, bit-exact to host/docs/dump_format.md, and back through `Wire::get`

use crate::{CheckState, Color, Grid, Reader, Size, TextInputEvent, Ui, Wire};
use std::collections::BTreeSet;
use std::time::Duration;

fn bytes<T: Wire>(v: &T) -> Vec<u8> {
    let mut o = Vec::new();
    v.put(&mut o);
    o
}

fn round<T: Wire + PartialEq + std::fmt::Debug>(v: T, expect: &[u8]) {
    let b = bytes(&v);
    assert_eq!(b, expect, "{v:?} on the wire");
    let mut r = Reader::new(&b);
    assert_eq!(T::get(&mut r), v);
    assert_eq!(r.rest(), 0, "{v:?}: every byte read");
}

#[test]
fn scalars_are_little_endian_at_their_width() {
    round(0x1234_5678_i32, &[0x78, 0x56, 0x34, 0x12]);
    round(-2_i32, &[0xfe, 0xff, 0xff, 0xff]);
    round(0xab_u8, &[0xab]);
    round(true, &[1]);
    round(false, &[0]);
    round(1.5_f64, &1.5_f64.to_le_bytes());
    round(-0.25_f64, &[0, 0, 0, 0, 0, 0, 0xd0, 0xbf]);
    let r = std::panic::catch_unwind(|| bool::get(&mut Reader::new(&[2])));
    assert_eq!(
        super::decode::panic_text(&r.unwrap_err()),
        "crymbleui: a bool is 0 or 1, not 2"
    );
}

#[test]
fn a_string_is_a_u32_byte_length_then_utf8() {
    round(String::new(), &[0, 0, 0, 0]);
    round("ab".to_string(), &[2, 0, 0, 0, b'a', b'b']);
    // the length counts bytes, not chars
    round("ü".to_string(), &[2, 0, 0, 0, 0xc3, 0xbc]);
}

#[test]
fn an_enum_is_its_member_value_as_i32() {
    round(CheckState::Unchecked, &[0, 0, 0, 0]);
    round(CheckState::Indeterminate, &[2, 0, 0, 0]);
    round(TextInputEvent::Toggle, &[6, 0, 0, 0]);
}

#[test]
fn an_unknown_member_is_refused() {
    let r = std::panic::catch_unwind(|| CheckState::get(&mut Reader::new(&[7, 0, 0, 0])));
    let msg = super::decode::panic_text(&r.unwrap_err());
    assert_eq!(msg, "crymbleui: CheckState has no member 7");
}

#[test]
fn a_value_struct_is_its_constructor_fields_in_order() {
    round(Color::new(1, 2, 3), &[1, 2, 3, 255]);
    round(Color::WHITE, &[255, 255, 255, 255]);
    let mut e = Vec::new();
    for v in [1.0_f64, 2.0] {
        e.extend_from_slice(&v.to_le_bytes());
    }
    round(Size::new(1, 2.0), &e);
    assert_eq!(
        Color::new(1, 2, 3).a,
        255,
        "a field with a default is no argument of `new`"
    );
    assert_eq!(
        Color::RED,
        Color::new(255, 0, 0),
        "a constant of crymbleui's testing files, which the library links"
    );
    assert_eq!(
        Size::INFINITE,
        Size {
            width: f64::INFINITY,
            height: f64::INFINITY
        }
    );
}

#[test]
fn a_nilable_is_a_tag_then_the_value() {
    round(None::<i32>, &[0]);
    round(Some(3_i32), &[1, 3, 0, 0, 0]);
    round(Some(Color::new(9, 8, 7)), &[1, 9, 8, 7, 255]);
    let r = std::panic::catch_unwind(|| Option::<u8>::get(&mut Reader::new(&[2, 0])));
    assert_eq!(
        super::decode::panic_text(&r.unwrap_err()),
        "crymbleui: a nilable's tag is 0 or 1, not 2"
    );
}

#[test]
fn an_array_is_a_u32_count_then_each_item() {
    round(Vec::<i32>::new(), &[0, 0, 0, 0]);
    round(vec![1_u8, 2, 3], &[3, 0, 0, 0, 1, 2, 3]);
    round(
        vec!["a".to_string(), "bc".to_string()],
        &[2, 0, 0, 0, 1, 0, 0, 0, b'a', 2, 0, 0, 0, b'b', b'c'],
    );
    round(vec![Some(true), None], &[2, 0, 0, 0, 1, 1, 0]);
}

#[test]
fn a_set_is_a_u32_count_then_each_member_once() {
    round(BTreeSet::from([3_i32, 1]), &[2, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0]);
    // crymbleui writes its insertion order: the same set
    let crystal = [2, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0];
    assert_eq!(
        <BTreeSet<i32> as Wire>::get(&mut Reader::new(&crystal)),
        BTreeSet::from([1, 3])
    );
    // a member read twice is no set: the message names the repeat by its place (its value need not print)
    let twice = [3, 0, 0, 0, 5, 0, 0, 0, 9, 0, 0, 0, 5, 0, 0, 0];
    let r = std::panic::catch_unwind(|| <BTreeSet<i32> as Wire>::get(&mut Reader::new(&twice)));
    assert_eq!(
        super::decode::panic_text(&r.unwrap_err()),
        "crymbleui: a set's member at position 2 (from 0) is one it holds already: the bytes are not a set"
    );
}

#[test]
fn a_span_is_i64_nanoseconds() {
    round(Duration::from_millis(1500), &1_500_000_000_i64.to_le_bytes());
    round(Duration::ZERO, &[0; 8]);
    let neg = (-1_i64).to_le_bytes();
    let r = std::panic::catch_unwind(|| Duration::get(&mut Reader::new(&neg)));
    assert!(super::decode::panic_text(&r.unwrap_err()).contains("negative Time::Span"));
    let r = std::panic::catch_unwind(|| bytes(&Duration::MAX));
    assert!(super::decode::panic_text(&r.unwrap_err()).contains("longer than a Time::Span"));
}

#[test]
fn a_short_read_names_where() {
    let r = std::panic::catch_unwind(|| String::get(&mut Reader::new(&[5, 0, 0, 0, b'a'])));
    assert_eq!(
        super::decode::panic_text(&r.unwrap_err()),
        "crymbleui: read 5 bytes at 4 of 5: the bytes do not match their type"
    );
}

#[test]
fn a_count_that_lies_is_a_panic_never_an_allocation_that_aborts() {
    // u32::MAX items with a few bytes left: each read runs out of bytes, nothing reserves the count
    let lie = |rest: &[u8]| [&[0xff, 0xff, 0xff, 0xff][..], rest].concat();
    let text = |r: std::thread::Result<()>| super::decode::panic_text(&r.unwrap_err());
    let b = lie(&[1, 0, 0, 0, b'a']);
    let r = std::panic::catch_unwind(|| drop(Vec::<String>::get(&mut Reader::new(&b))));
    assert_eq!(
        text(r),
        "crymbleui: read 4 bytes at 9 of 9: the bytes do not match their type"
    );
    let b = lie(&[7, 7]);
    let r = std::panic::catch_unwind(|| drop(Vec::<u8>::get(&mut Reader::new(&b))));
    assert_eq!(
        text(r),
        "crymbleui: read 1 bytes at 6 of 6: the bytes do not match their type"
    );
    // nested: the inner count lies
    let b = [&[1, 0, 0, 0][..], &lie(&[])].concat();
    let r = std::panic::catch_unwind(|| drop(Vec::<Vec<f64>>::get(&mut Reader::new(&b))));
    assert_eq!(
        text(r),
        "crymbleui: read 8 bytes at 8 of 8: the bytes do not match their type"
    );
    // a string's length that lies: refused before any copy
    let b = lie(b"a");
    let r = std::panic::catch_unwind(|| drop(String::get(&mut Reader::new(&b))));
    assert_eq!(
        text(r),
        "crymbleui: read 4294967295 bytes at 4 of 5: the bytes do not match their type"
    );
}

crate::data! {
    #[derive(Debug, PartialEq)]
    struct Defaults { a: f64 = 1.5, b: String = "x".into(), c: Option<Color> = None }
}

crate::data! {
    #[derive(Debug, PartialEq)]
    struct Plain { a: i32, b: Vec<bool> }
}

#[test]
fn data_writes_the_fields_in_order_and_the_default() {
    let d = Defaults::default();
    assert_eq!(
        d,
        Defaults {
            a: 1.5,
            b: "x".into(),
            c: None
        }
    );
    let mut e = 1.5_f64.to_le_bytes().to_vec();
    e.extend_from_slice(&[1, 0, 0, 0, b'x', 0]);
    round(d, &e);
    round(Plain { a: 2, b: vec![true] }, &[2, 0, 0, 0, 1, 0, 0, 0, 1]);
}

// THE WIRE'S SAMPLES (wire.samples): one line per kind form the dump uses, its bytes as both halves encode them, under
// the wire's revision; the host's spec compares the host's encoding with the same lines
const SAMPLES: &str = include_str!("../../wire.samples");

// The forms a kind is made of (`opt:arr:f64`: opt, arr, f64)
fn forms(k: &crate::generator::Kind, out: &mut std::collections::BTreeSet<&'static str>) {
    use crate::generator::Kind::*;
    let form = match k {
        Str => "str",
        I32 => "i32",
        U8 => "u8",
        Bool => "bool",
        F64 => "f64",
        Span => "span",
        Bytes => "bytes",
        Enum(_) => "enum",
        Struct(_) => "struct",
        Opt(i) | Array(i) | Set(i) => {
            forms(i, out);
            match k {
                Opt(_) => "opt",
                Array(_) => "arr",
                _ => "set",
            }
        }
        Cb(p) => {
            p.iter().for_each(|i| forms(i, out));
            "cb"
        }
        Fn(p, r) => {
            p.iter().for_each(|i| forms(i, out));
            forms(r, out);
            "fn"
        }
        El => "el",
        Foreign => "foreign",
        Decoration => "decoration",
        Grid => "grid",
        Drag => "drag",
        Timer => "timer",
        UserData => "userdata",
        Bind(i) => {
            forms(i, out);
            "bind"
        }
    };
    out.insert(form);
}

// A grid of one blank text
// A grid of 40 x 40 empty texts that writes nothing it need not (every adapter def its default)
struct Blank;

impl Grid<()> for Blank {
    fn row_count(&self) -> usize {
        40
    }
    fn col_count(&self) -> usize {
        40
    }
    fn cell_paint(&self, _: usize, _: usize, ui: &mut Ui<()>) {
        ui.text("");
    }
}

// A custom widget whose data is the byte 9, labelled "b"
struct Nine;

impl Wire for Nine {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(9);
    }
    fn get(r: &mut Reader<'_>) -> Self {
        u8::get(r);
        Nine
    }
}

impl crate::Decoration for Nine {}

impl crate::CustomWidget for Nine {
    fn measure(&self, _: crate::BoxConstraints) -> Size {
        Size::new(0.0, 0.0)
    }
    fn paint(&self, _: crate::Rect, _: &mut crate::Painter) {}
    fn label(&self) -> Option<&str> {
        Some("b")
    }
}

// A custom widget labelled by its type's name (the default label)
struct Ten;

impl Wire for Ten {
    const NAME: Option<&'static str> = Some("Ten");
    fn put(&self, out: &mut Vec<u8>) {
        out.push(9);
    }
    fn get(r: &mut Reader<'_>) -> Self {
        u8::get(r);
        Ten
    }
}

impl crate::CustomWidget for Ten {
    fn measure(&self, _: crate::BoxConstraints) -> Size {
        Size::new(0.0, 0.0)
    }
    fn paint(&self, _: crate::Rect, _: &mut crate::Painter) {}
}

// This crate's bytes of a form's sample (the samples' third column), through the runtime's own writers
fn sample(form: &str) -> Option<Vec<u8>> {
    let mut e = crate::rt::Encoder::with(Vec::new());
    match form {
        "str" => e.put(&"aé".to_string()),
        "i32" => e.put(&-2_i32),
        "u8" => e.put(&200_u8),
        "bool" => e.put(&true),
        "f64" => e.put(&1.5_f64),
        "span" => e.put(&Duration::from_millis(1500)),
        "enum" => e.put(&CheckState::Indeterminate),
        "struct" => e.put(&Color::new(1, 2, 3)),
        "opt" => e.put(&Some(-2_i32)),
        "arr" => e.put(&vec![1_i32, 2]),
        "set" => e.put(&std::collections::BTreeSet::from([3_i32, 1])),
        "bytes" => crate::wire::put_bytes(&mut e.buf, &[0, 9]),
        "drag" => e.put(&crate::DragData::of_parts("f", Some("b"), &[9])),
        // a widget's drag as a build writes it: the build being written (3) and its handle 2, inside a callback of app 1
        "dragmade" => {
            let _running = crate::handle::Running::enter(1);
            let _writing = crate::handle::Writing::start(3);
            e.put(&crate::DragData::widget(crate::Handle::<crate::widget::Button>::new(
                1, 3, 2,
            )))
        }
        "cb" => e.u32(7),
        // a function's slot as a build registers it: its fourth function's
        "fn" => {
            let mut ui = Ui::<()>::new(Vec::new(), Vec::new());
            (0..3).for_each(|_| {
                crate::rt::answer_fn(&mut ui, |_, _| {});
            });
            e.u32(crate::rt::answer_fn(&mut ui, |_, _| {}));
        }
        // the streams' markers: an element's setters end, a block's children end, a build's writes begin
        "endargs" => e.end_args(),
        "end" => e.end_children(),
        "writes" => e.buf.extend_from_slice(&crate::handle::WRITES_MARK.to_le_bytes()),
        // the handle slot as `.handle()` closes an element
        "handle" => e.buf.push(crate::handle::HANDLE),
        "handlecall" => e = crate::handle::head(crate::Handle::<crate::widget::Widget>::new(1, 3, 2), 5),
        "grid" => e.u32(2),
        // a binding's place as a build gives it: the third binding it placed, inside a build of app 1
        "bind" => {
            let _running = crate::handle::Running::enter(1);
            let _writing = crate::handle::Writing::start(3);
            let mut ui = Ui::<(i32, i32, bool)>::new(Vec::new(), Vec::new());
            let b = [ui.bind(|s| &mut s.0), ui.bind(|s| &mut s.1)];
            let c = ui.bind(|s| &mut s.2);
            for b in b {
                crate::binding::place(&mut ui.enc, b, &crate::shapes::TEXT_INPUT);
            }
            crate::binding::place(&mut ui.enc, c, &crate::shapes::TEXT_INPUT);
            e.buf = ui.enc.buf[ui.enc.buf.len() - 4..].to_vec();
        }
        "binds" => e.buf.extend_from_slice(&crate::binding::BINDS.to_le_bytes()),
        // a timer as the generated `Timer.cancel` writes its receiver: its arguments as the fake table took them, less
        // their end mark (`every`'s answer is read as a u32: `rt::timer`)
        "timer" => {
            let space: std::rc::Rc<dyn crate::app::Space> = std::rc::Rc::new(crate::app::Timers::<()>::new());
            let t = crate::Timer::new(5, 0, &space);
            crate::boundary::fake::LAST_CALL.with(|c| c.borrow_mut().take());
            let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::boundary::fake::on_gui(|| t.call_cancel())
            }));
            assert!(refused.is_err(), "the fake table refuses every call");
            let (_, args) = crate::boundary::fake::LAST_CALL
                .with(|c| c.borrow_mut().take())
                .unwrap();
            e.buf = args[..args.len() - 1].to_vec();
        }
        "foreign" => {
            crate::custom::put(&mut e, &Nine);
            e.buf[..4].copy_from_slice(&3_u32.to_le_bytes()); // the kind is the process's registration order
        }
        // the first widget of its kind an app writes, then every later one
        "foreignname" | "foreignknown" => {
            crate::custom::put(&mut e, &Ten);
            if form == "foreignknown" {
                e.buf.clear();
                crate::custom::put(&mut e, &Ten);
            }
            e.buf[..4].copy_from_slice(&3_u32.to_le_bytes());
        }
        "decoration" => {
            crate::custom::put_decoration(&mut e, &Nine);
            e.buf[..4].copy_from_slice(&3_u32.to_le_bytes());
        }
        _ => return None,
    }
    Some(e.buf)
}

/// A grid of 40 x 40 cells whose (16, 32) spans down one cell when `.0`, every other cell its default's
struct SpanSample(bool);
impl Grid<()> for SpanSample {
    fn row_count(&self) -> usize {
        40
    }
    fn col_count(&self) -> usize {
        40
    }
    fn cell_paint(&self, _row: usize, _col: usize, _ui: &mut Ui<()>) {}
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if self.0 && (row, col) == (16, 32) {
            ((16, 32), (17, 32))
        } else {
            <Blank as Grid<()>>::cell_get_bounding_box(&Blank, row, col)
        }
    }
    fn cell_get_name(&self, row: usize, col: usize) -> String {
        if self.0 && (row, col) == (3, 1) {
            "B2".into()
        } else {
            <Blank as Grid<()>>::cell_get_name(&Blank, row, col)
        }
    }
}

#[test]
fn every_kind_form_of_the_dump_has_its_sample_and_this_crate_writes_its_bytes_under_the_dumps_revision() {
    let dump = crate::generator::parse(super::decode::VOCAB).unwrap();
    let mut lines = SAMPLES.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
    let rev = lines
        .next()
        .and_then(|l| l.strip_prefix("wire "))
        .and_then(|n| n.parse::<u32>().ok());
    assert_eq!(
        rev, dump.wire,
        "wire.samples records the bytes of another revision than the dump's: the wire changed - record each form's \
         bytes of the dump's revision there (each half's test compares its own)"
    );
    let mut recorded = std::collections::BTreeSet::new();
    for l in lines {
        let (form, hex) = l
            .split_once(' ')
            .map(|(f, r)| (f, r.split(' ').next().unwrap()))
            .unwrap();
        recorded.insert(form);
        let bytes: Vec<u8> = (0..hex.len() / 2 * 2)
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
            .collect();
        let new_revision = "a payload that changes is a new wire revision - raise WIRE_REVISION \
                            (host/src/crymbleui_host/derive.cr), rerun the dump into vocab.txt, and record the new \
                            revision and bytes in wire.samples";
        if form == "cellaction" {
            // the head of a cell action's payload, which this crate READS (the host writes it): the cell under id 5,
            // its action 1
            let mut r = Reader::new(&bytes);
            assert_eq!(
                (crate::app::cell_head(&mut r), r.rest()),
                ((5, 1), 0),
                "this crate reads wire.samples' `cellaction` bytes {hex} (revision {rev:?}) otherwise than as the cell \
                 under id 5, action 1: {new_revision}"
            );
            continue;
        }
        if form == "dragwidget" {
            // a widget's drag from the host, which this crate READS: build 3, handle 2, type "widget", text "Item"
            // (read in a callback of app 1, and written back into its build 3: the handle it names)
            let _running = crate::handle::Running::enter(1);
            let _writing = crate::handle::Writing::start(3);
            let mut r = Reader::new(&bytes);
            let d = <crate::DragData as crate::wire::Wire>::get(&mut r);
            let mut e = crate::rt::Encoder::with(Vec::new());
            e.put(&d);
            let made = e.buf;
            assert_eq!(
                (d.data_type(), d.display_text(), made, r.rest()),
                ("widget", Some("Item"), vec![2, 3, 0, 0, 0, 2, 0, 0, 0], 0),
                "this crate reads wire.samples' `dragwidget` bytes {hex} (revision {rev:?}) otherwise than as build 3's \
                 handle 2, of type \"widget\", text \"Item\": {new_revision}"
            );
            continue;
        }
        if form == "bound" {
            // the event slot of a bound write, which this crate READS (the host writes it): the binding at place 2
            let slot = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            assert_eq!(
                (
                    slot & crate::binding::BOUND_MASK == crate::binding::BOUND,
                    slot & !crate::binding::BOUND_MASK
                ),
                (true, 2),
                "this crate reads wire.samples' `bound` slot {hex} (revision {rev:?}) otherwise than as the bound write                  of place 2: {new_revision}"
            );
            continue;
        }
        if form == "background" {
            // the answer callback's slot at which the host asks the window's background
            assert_eq!(
                bytes,
                crate::app::BACKGROUND.to_le_bytes(),
                "this crate answers the background at another slot than wire.samples' `background` {hex} (revision \
                 {rev:?}): {new_revision}"
            );
            continue;
        }
        if form == "spans" {
            // the answer callback's slot at which the host asks a tile of a matrix's spans
            assert_eq!(
                bytes,
                crate::app::SPANS.to_le_bytes(),
                "this crate answers the spans at another slot than wire.samples' `spans` {hex} (revision {rev:?}): \
                 {new_revision}"
            );
            continue;
        }
        if form == "spansask" {
            // the span question, which this crate READS (the host writes it): lens 2, def 0, 1 x 2 cells from (16, 32)
            assert_eq!(
                crate::grid::question(&bytes),
                (2, 0, (16, 32), (1, 2)),
                "this crate reads wire.samples' `spansask` bytes {hex} (revision {rev:?}) otherwise than as lens 2, \
                 span def 0, the 1 x 2 cells from (16, 32): {new_revision}"
            );
            continue;
        }
        if form == "spansanswer" || form == "spansnone" {
            // a span answer, which this crate WRITES (the host reads it): (16, 32) spans (16, 32)-(17, 32), (16, 33)
            // is handed on to another grid's default; or none, from a grid whose type does not write the def
            let mut out = Vec::new();
            let g: &dyn Grid<()> = if form == "spansanswer" {
                &SpanSample(true)
            } else {
                &Blank
            };
            crate::grid::spans(g, 0, (16, 32), (1, 2), &mut out);
            assert_eq!(
                out, bytes,
                "this crate writes a span answer otherwise than as wire.samples' `{form}` {hex} (revision {rev:?}): \
                 {new_revision}"
            );
            continue;
        }
        if form == "adapter" {
            // the answer callback's slot at which the host asks a matrix adapter def
            assert_eq!(
                bytes,
                crate::app::ADAPTER.to_le_bytes(),
                "this crate answers the adapter at another slot than wire.samples' `adapter` {hex} (revision {rev:?}): \
                 {new_revision}"
            );
            continue;
        }
        if form == "adapterask" || form == "adapteranswer" || form == "adapternone" || form == "adapterhanded" {
            // the adapter question, which this crate READS (the host writes it): lens 2, def 6 (cell_get_name), row 3,
            // column 1; and the answers this crate WRITES to it: "B2"; none (a grid whose type does not write the
            // def); handed on (a grid that hands the question on to another grid's default)
            let ask_hex = SAMPLES
                .lines()
                .find_map(|l| l.strip_prefix("adapterask "))
                .and_then(|l| l.split(' ').next())
                .expect("wire.samples has `adapterask`");
            let ask: Vec<u8> = (0..ask_hex.len() / 2)
                .map(|i| u8::from_str_radix(&ask_hex[2 * i..2 * i + 2], 16).unwrap_or(0))
                .collect();
            let r = &mut Reader::new(&ask);
            let (lens, k) = (crate::wire::get_u32(r), crate::wire::get_u32(r));
            let mut out = Vec::new();
            let g: &dyn Grid<()> = match form {
                "adapternone" => &Blank,
                "adapterhanded" => &SpanSample(false),
                _ => &SpanSample(true),
            };
            crate::grid::answer(g, k, r, &mut out);
            let named = dump
                .grid
                .iter()
                .filter(|g| g.form == "answer" || g.form == "write")
                .nth(k as usize);
            assert_eq!(
                (lens, k, named.map(|g| g.name.as_str())),
                (2, 6, Some("cell_get_name")),
                "this crate reads wire.samples' `adapterask` bytes otherwise than as lens 2, def 6 (cell_get_name): \
                 {new_revision}"
            );
            if form != "adapterask" {
                assert_eq!(
                    out, bytes,
                    "this crate writes an adapter answer otherwise than as wire.samples' `{form}` {hex} (revision \
                     {rev:?}): {new_revision}"
                );
            }
            continue;
        }
        if form == "announce" {
            // an announcement, which this crate WRITES: build 3, handle 2, announcement 0, row 5, column 1
            let mut e = crate::handle::head(crate::Handle::<()>::new(1, 3, 2), 0);
            crate::grid::Cross::put(&5usize, &mut e.buf);
            crate::grid::Cross::put(&1usize, &mut e.buf);
            assert_eq!(
                e.buf, bytes,
                "this crate writes an announcement otherwise than as wire.samples' `announce` {hex} (revision {rev:?}): \
                 {new_revision}"
            );
            continue;
        }
        if form == "found" {
            // find's answer, which this crate READS (the host writes it): build 3, handle 2
            let mut r = Reader::new(&bytes);
            assert_eq!(
                (<crate::handle::Found as crate::rt::Answer>::read(&mut r).0, r.rest()),
                (Some((3, 2)), 0),
                "this crate reads wire.samples' `found` bytes {hex} (revision {rev:?}) otherwise than as find's answer \
                 naming build 3, handle 2: {new_revision}"
            );
            continue;
        }
        if form == "foundall" {
            // find_all's answer, which this crate READS (the host writes it): handles 4 and 7
            let mut r = Reader::new(&bytes);
            assert_eq!(
                (<crate::handle::All as crate::rt::Answer>::read(&mut r).0, r.rest()),
                (vec![4, 7], 0),
                "this crate reads wire.samples' `foundall` bytes {hex} (revision {rev:?}) otherwise than as find_all's \
                 answer naming handles 4 and 7: {new_revision}"
            );
            continue;
        }
        if form == "cellanswer" {
            // the head of a cell's answer, which this crate WRITES (the host reads it): its actions kept under id 5,
            // then its element as a cell writes it
            let (mut answer, mut cell) = (Vec::new(), Ui::new(Vec::new(), Vec::new()));
            crate::grid::cell(&Blank, 0, 0, &mut answer, Vec::new(), |_| 5);
            Blank.cell_paint(0, 0, &mut cell);
            assert_eq!(
                answer,
                [bytes, cell.enc.buf].concat(),
                "this crate writes a cell's answer otherwise than as wire.samples' `cellanswer` head {hex} (revision \
                 {rev:?}) and the cell's element: {new_revision}"
            );
            continue;
        }
        if form == "hooksleft" {
            // the payload of hooks that left, which this crate READS: the hooks 0xC000_0002 and 0xC000_0005, freed
            let hooks = crate::app::Timers::<()>::new();
            let none = || -> crate::app::Action<()> { Box::new(|_: &mut crate::State<'_, ()>, _: &mut Reader<'_>| {}) };
            let slots: Vec<u32> = (0..6).map(|_| hooks.add_hook(none())).collect();
            assert_eq!(slots[2..], [0xC000_0002, 0xC000_0003, 0xC000_0004, 0xC000_0005]);
            let mut r = Reader::new(&bytes);
            hooks.hooks_left(&mut r);
            assert_eq!(
                (hooks.hooks(), r.rest()),
                (4, 0),
                "this crate reads wire.samples' `hooksleft` bytes {hex} (revision {rev:?}) otherwise than as the \
                 hooks 0xC000_0002 and 0xC000_0005 leaving: {new_revision}"
            );
            assert_eq!(
                [hooks.add_hook(none()), hooks.add_hook(none())],
                [0xC000_0005, 0xC000_0002],
                "the slots freed: 2 and 5"
            );
            continue;
        }
        if form == "cellsleft" {
            // the payload of cells that left, which this crate READS: the ids 5 and 7, freed
            let mut shown = crate::grid::Shown::<()>::new();
            let none = || -> crate::app::Action<()> { Box::new(|_: &mut crate::State<'_, ()>, _: &mut Reader<'_>| {}) };
            (0..7).for_each(|_| {
                shown.keep(vec![none()]);
            });
            let mut r = Reader::new(&bytes);
            shown.left(&mut r);
            assert_eq!(
                (shown.len(), r.rest()),
                (5, 0),
                "this crate reads wire.samples' `cellsleft` bytes {hex} (revision {rev:?}) otherwise than as the \
                 cells under ids 5 and 7 leaving: {new_revision}"
            );
            assert_eq!(
                [shown.keep(vec![none()]), shown.keep(vec![none()])],
                [7, 5],
                "the ids freed: 5 and 7"
            );
            continue;
        }
        let Some(got) = sample(form) else {
            assert_eq!(
                hex, "-",
                "{form}: a form without a sample of this crate's has no bytes of its own"
            );
            continue;
        };
        let got: String = got.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            got, hex,
            "the wire's bytes of `{form}` are {got} in this crate, wire.samples has {hex} under revision {rev:?}: bytes \
             that change are a new wire revision - raise WIRE_REVISION (host/src/crymbleui_host/derive.cr), rerun the \
             dump into vocab.txt, and record the new revision and bytes in wire.samples"
        );
    }
    // every stream is framed by the markers
    let mut used = std::collections::BTreeSet::from(["endargs", "end", "writes"]);
    for s in &dump.structs {
        s.fields.iter().for_each(|(_, k, _)| forms(k, &mut used));
    }
    for op in &dump.ops {
        for p in &op.params {
            if let crate::generator::Ty::Wired(k) = &p.ty {
                forms(k, &mut used);
            }
        }
        match &op.block {
            crate::generator::Block::Cb(p) => forms(&crate::generator::Kind::Cb(p.clone()), &mut used),
            crate::generator::Block::Ret(k) => forms(k, &mut used),
            _ => {}
        }
        if let Ok(k) = crate::generator::parse_kind(&op.returns) {
            forms(&k, &mut used);
        }
    }
    for c in &dump.classes {
        for p in &c.props {
            forms(&p.set, &mut used);
            p.get.iter().for_each(|k| forms(k, &mut used));
        }
    }
    if !dump.classes.is_empty() {
        // a build's handles, and the handle calls
        used.extend(["handle", "handlecall", "found", "foundall"]);
    }
    if dump
        .ops
        .iter()
        .any(|o| o.set == crate::generator::Set::Element && o.returns == "nil")
    {
        // a statement's hooks leave with this payload
        used.insert("hooksleft");
    }
    if used.contains("drag") && !dump.classes.is_empty() {
        // a drag of a widget, by its handle: into a build, and back in an on_drop
        used.extend(["dragmade", "dragwidget"]);
    }
    // every app is asked its background
    used.insert("background");
    if dump.grid.iter().any(|g| g.form == "span") {
        // a matrix's spans: the slot, the question, the answers
        used.extend(["spans", "spansask", "spansanswer", "spansnone"]);
    }
    if dump.grid.iter().any(|g| g.form == "answer" || g.form == "write") {
        // a matrix adapter's answers: the slot, the question, the answers
        used.extend(["adapter", "adapterask", "adapteranswer", "adapternone", "adapterhanded"]);
    }
    if dump.grid.iter().any(|g| g.form == "announce") {
        used.insert("announce");
    }
    if used.contains("bind") {
        // a build's bindings' values follow their marker; a bound write comes back at its event slot
        used.extend(["binds", "bound"]);
    }
    if used.contains("grid") {
        // a matrix's cells fire their actions with this head, and their leaving with this payload
        used.extend(["cellaction", "cellsleft", "cellanswer"]);
    }
    let missing: Vec<_> = used.difference(&recorded).collect();
    assert!(
        missing.is_empty(),
        "the dump uses kind forms wire.samples has no line for: {missing:?} (a new kind: give it a sample on both \
         sides, and the wire a new revision)"
    );
}

#[test]
fn bytes_are_a_u32_length_then_the_bytes_borrowed_out_and_owned_in() {
    use std::borrow::Cow;
    round(Cow::<'static, [u8]>::Borrowed(&[]), &[0, 0, 0, 0]);
    round(Cow::<'static, [u8]>::Borrowed(&[0, 9, 0]), &[3, 0, 0, 0, 0, 9, 0]);
    let large: Vec<u8> = (0..1_u32 << 20).map(|i| (i % 251) as u8).collect();
    let b = bytes(&Cow::<'static, [u8]>::Owned(large.clone()));
    assert_eq!((b.len(), &b[..4]), (4 + large.len(), &[0, 0, 16, 0][..]));
    let back = <Cow<'static, [u8]> as Wire>::get(&mut Reader::new(&b));
    assert!(
        matches!(back, Cow::Owned(_)),
        "bytes read are owned: the boundary's buffer is not kept"
    );
    assert_eq!(*back, large[..]);
    // in a value struct: crymbleui's ImageSource
    round(
        crate::ImageSource::new("k", Some(&[0, 7])),
        &[1, 0, 0, 0, b'k', 1, 2, 0, 0, 0, 0, 7],
    );
    round(crate::ImageSource::new("k", None::<&[u8]>), &[1, 0, 0, 0, b'k', 0]);
}

#[test]
fn a_bytes_length_that_lies_is_refused_naming_where_before_any_copy() {
    use std::borrow::Cow;
    let r =
        std::panic::catch_unwind(|| <Cow<'static, [u8]> as Wire>::get(&mut Reader::new(&[0xff, 0xff, 0xff, 0xff, 1])));
    assert_eq!(
        super::decode::panic_text(&r.unwrap_err()),
        "crymbleui: read 4294967295 bytes at 4 of 5: the bytes do not match their type"
    );
    let r = std::panic::catch_unwind(|| <Cow<'static, [u8]> as Wire>::get(&mut Reader::new(&[3, 0, 0, 0, 1, 2])));
    assert_eq!(
        super::decode::panic_text(&r.unwrap_err()),
        "crymbleui: read 3 bytes at 4 of 6: the bytes do not match their type"
    );
}
