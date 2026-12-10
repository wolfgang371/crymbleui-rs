// Handles above the boundary (a fake table, no library; under Miri too): `.handle()` closes its element with the
// handle slot and counts the build's handles from 0; a write through a handle of the build being written follows the
// build's root, once, in the order made, and a read through it answers None; a `.handle()` in a matrix's cell is a
// named panic; each build is a new generation. The generator: a `prop` line added to the dump is a method, with
// nothing written by hand.

use super::decode::{dump, panic_text, tree};
use crate::app::Runtime;
use crate::boundary::fake;
use crate::generator::generate;
use crate::widget::{Button, Text, Widget};
use crate::{App, Grid, Handle, Ui};
use std::cell::Cell;
use std::collections::BTreeMap;

struct F(fn(&mut Ui<F>));
impl App for F {
    fn build(&self, ui: &mut Ui<Self>) {
        (self.0)(ui)
    }
}

fn text(f: fn(&mut Ui<F>)) -> String {
    tree(F(f)).0
}

// tutorial-23's shape: `b = button(..)`, `b.enabled = false` right after, more elements below - the write is sent
// once, after the root, wherever the build made it
#[test]
fn a_builds_own_writes_follow_its_root_once_in_the_order_made() {
    assert_eq!(
        text(|ui| {
            ui.window("W", 200, 100).children(|ui| {
                let b = ui.button("B").id("b").action(|_| {}).handle();
                assert!(b.set_enabled(false), "a write through the build's own handle is taken");
                assert_eq!(b.text(), None, "its widget is not made yet");
                let s = ui.text("s").padding(2.0).handle();
                s.set_padding(3.0);
                ui.vstack().children(|ui| {
                    ui.text("t");
                    b.set_text("inside");
                });
                ui.recursive_grid().rows(|g| {
                    g.row(|ui| {
                        ui.text("cell").handle().set_text("in a row");
                    });
                });
            });
        }),
        "window#14 \"W\" 200 100\n  button#16 \"B\" id=\"b\" &block=@0 &handle\n  text#15 \"s\" padding=2.0 \
         &handle\n  vstack#0\n    text#15 \"t\"\n  recursive_grid#13\n    [\n      [\n        text#15 \"cell\" &handle\n      ]\n    \
         ]\nwrite #0 Widget.enabled=false\nwrite #1 Text.padding=3.0\nwrite #0 Button.text=\"inside\"\nwrite #2 \
         Text.text=\"in a row\"\n"
    );
}

#[test]
fn a_write_after_the_root_follows_the_root() {
    let (t, bytes, _) = tree(F(|ui| {
        let w = ui.text("W").handle();
        w.set_id(Some("w"));
    }));
    assert_eq!(t, "text#15 \"W\" &handle\nwrite #0 Widget.id=\"w\"\n");
    // the root's end, then the write: handle 0, the property's number, its value
    let at = bytes.len() - (4 + 4 + 1 + 4 + 1);
    assert_eq!(bytes[at - 1..at + 4], [0xFF, 0, 0, 0, 0]);
}

#[test]
fn a_handle_of_a_class_has_the_properties_of_each_class_above_it() {
    assert_eq!(
        text(|ui| {
            ui.vstack().children(|ui| {
                let b: Handle<Button> = ui.button("x").action(|_| {}).handle();
                assert!(b.set_enabled(true) && b.set_text("y"));
                let t: Handle<Text> = ui.text("t").handle();
                assert!(t.set_enabled(false) && t.set_padding(1.0));
            });
        }),
        "vstack#0\n  button#16 \"x\" &block=@0 &handle\n  text#15 \"t\" &handle\nwrite #0 Widget.enabled=true\nwrite #0 \
         Button.text=\"y\"\nwrite #1 Widget.enabled=false\nwrite #1 Text.padding=1.0\n"
    );
}

// The impls of a generated crate: each `Handle<C>` impl's class and its methods, a class's impls together (its
// properties', and VirtualMatrix's announcements: "The adapter"). Each name once in a class: what makes the generated
// code compile, whatever names crymbleui's classes share
fn handle_impls(code: &str) -> BTreeMap<String, Vec<String>> {
    let mut impls: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut at: Option<String> = None;
    for line in code.lines() {
        if let Some(c) = line.strip_prefix("impl crate::Handle<crate::widget::") {
            let c = c.trim_end_matches("> {").to_string();
            impls.entry(c.clone()).or_default();
            at = Some(c);
        } else if line == "}" {
            at = None;
        } else if let (Some(c), Some(f)) = (&at, line.trim_start().strip_prefix("pub fn ")) {
            let name = f.split('(').next().unwrap().to_string();
            let names = impls.get_mut(c).unwrap();
            assert!(!names.contains(&name), "Handle<{c}> defines {name} twice");
            names.push(name);
        }
    }
    assert!(!code.contains("impl<C"), "a generic impl of Handle");
    impls
}

// An ordinary crymbleui change regenerates: a subclass placed by an element, a setter moved up to `Widget` with other
// kinds than a subclass's own (the subclass's own wins on its handle, as Crystal dispatches to it)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_new_subclass_or_a_setter_moved_up_regenerates() {
    let vocab = include_str!("../../vocab.txt");
    let sub = vocab
        .replacen("class Window Widget", "class IconButton Button\nclass Window Widget", 1)
        .replacen(
            "\nclass ",
            "\ncall element 99 icon_button cb() IconButton\n  arg label str req\nclass ",
            1,
        );
    let code = generate(&sub).unwrap();
    let impls = handle_impls(&code);
    let icon = &impls["IconButton"];
    for m in ["set_padding", "padding", "set_text_color", "set_enabled", "enabled"] {
        assert!(icon.contains(&m.to_string()), "IconButton has {m}: {icon:?}");
    }
    assert_eq!(icon.len(), impls["Button"].len(), "all of Button's, nothing more");
    assert!(code.contains("pub fn handle(mut self) -> crate::Handle<crate::widget::IconButton>"));
    let up = vocab.replacen(
        "  prop proxy_focused bool bool\n",
        "  prop proxy_focused bool bool\n  prop background_color opt:struct:Color opt:struct:Color\n",
        1,
    );
    let code = generate(&up).unwrap();
    handle_impls(&code);
    // Button's own (a theme colour, read as a Color), not Widget's
    let button = code
        .split("impl crate::Handle<crate::widget::Button> {")
        .nth(1)
        .unwrap();
    let button = &button[..button.find("\n}\n").unwrap()];
    assert!(
        button.contains("pub fn background_color(self) -> Option<crate::Color>")
            && button.contains("crymbleui's `Button#background_color=`"),
        "{button}"
    );
    let image = code.split("impl crate::Handle<crate::widget::Image> {").nth(1).unwrap();
    assert!(
        image[..image.find("\n}\n").unwrap()].contains("crymbleui's `Widget#background_color=`"),
        "a class without its own: Widget's"
    );
}

// Each build counts its handles from 0, under a generation one past the last
#[test]
fn each_build_is_a_new_generation_its_handles_counted_from_zero() {
    thread_local!(static SEEN: Cell<Vec<String>> = const { Cell::new(Vec::new()) });
    struct G;
    impl App for G {
        fn build(&self, ui: &mut Ui<Self>) {
            let a = ui.text("a").handle();
            let b = ui.text("b").handle();
            SEEN.with(|s| {
                let mut v = s.take();
                v.push(format!("{a:?} {b:?}"));
                s.set(v)
            });
        }
    }
    let rt = Runtime::new(G);
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(
        SEEN.with(|s| s.take()),
        [
            "Handle<Text>(build 1, #0) Handle<Text>(build 1, #1)",
            "Handle<Text>(build 2, #0) Handle<Text>(build 2, #1)"
        ]
    );
}

struct Cells;
impl Grid<Celled> for Cells {
    fn row_count(&self) -> usize {
        1
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _: usize, _: usize, ui: &mut Ui<Celled>) {
        ui.text("c").handle();
    }
}
struct Celled(Cells);
impl App for Celled {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.virtual_matrix(|s| &s.0);
    }
}

#[test]
fn a_handle_in_a_matrix_cell_is_a_named_panic() {
    let rt = Runtime::new(Celled(Cells));
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::grid(&rt, 0, 0, 0).0, -1);
    let m = panic_text(&rt.take_failure().unwrap());
    assert!(m.contains("`.handle()` is made in `build`"), "{m}");
}

// An unplaced element in a cell: its widget would live as long as a build, and a cell is written outside every build
struct UnplacedCells;
impl Grid<UnplacedCelled> for UnplacedCells {
    fn row_count(&self) -> usize {
        1
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _: usize, _: usize, ui: &mut Ui<UnplacedCelled>) {
        ui.unplaced(|ui| {
            ui.text("c");
        });
    }
}
struct UnplacedCelled(UnplacedCells);
impl App for UnplacedCelled {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.virtual_matrix(|s| &s.0);
    }
}

#[test]
fn an_unplaced_element_in_a_matrix_cell_is_a_named_panic() {
    let rt = Runtime::new(UnplacedCelled(UnplacedCells));
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::grid(&rt, 0, 0, 0).0, -1);
    let m = panic_text(&rt.take_failure().unwrap());
    assert!(
        m.contains("`unplaced` is made in `build`: its widget lives as long as a build, and a matrix's cell is written when crymbleui asks, outside the build"),
        "{m}"
    );
}

// The build's bytes stay those of a build without handles when none is made: the handle state costs one flag test
#[test]
fn a_build_without_handles_writes_what_it_wrote_before() {
    let (t, bytes, _) = tree(F(|ui| {
        ui.text("a");
    }));
    assert_eq!(
        (t.as_str(), &bytes[..]),
        ("text#15 \"a\"\n", &[15, 0, 1, 0, 0, 0, b'a', 0xFF][..])
    );
}

// The generator over small dumps: classes and their properties
const HEAD: &str = "struct Color r:u8 g:u8 b:u8 a:u8=255\n";
const OPS: &str = "call element 0 lamp none Lamp\n  arg label str req\n  arg id opt:str opt nil\n";
const CLASSES: &str = "class Widget -\n  prop enabled bool bool\nclass Lamp Widget\n  prop glow i32 i32\n";

#[test]
fn a_prop_line_added_to_the_dump_is_a_method_with_nothing_written_by_hand() {
    let before = generate(&format!("{HEAD}{OPS}{CLASSES}wire 8\ncallbacks user\n")).unwrap();
    assert!(before.contains("pub fn set_glow(self, v: i32) -> bool"), "{before}");
    assert!(!before.contains("set_hue"));
    let after = generate(&format!(
        "{HEAD}{OPS}{CLASSES}  prop hue f64\n  prop tint opt:struct:Color struct:Color\nwire 8\ncallbacks user\n"
    ))
    .unwrap();
    assert!(
        after.contains("impl crate::Handle<crate::widget::Lamp> {"),
        "a leaf's own impl"
    );
    assert!(
        after.contains("impl crate::Handle<crate::widget::Widget> {"),
        "a parent's own"
    );
    assert!(
        after.contains("pub fn set_hue(self, v: impl Into<f64>) -> bool"),
        "{after}"
    );
    assert!(!after.contains("pub fn hue(self)"), "no getter: written, not read");
    assert!(
        after.contains("pub fn set_tint(self, v: Option<crate::Color>) -> bool"),
        "{after}"
    );
    assert!(
        after.contains("pub fn tint(self) -> Option<crate::Color>"),
        "the getter's own kind"
    );
    assert!(after.contains("pub fn handle(mut self) -> crate::Handle<crate::widget::Lamp>"));
}

// A class redefining an ancestor's property with other kinds: its own on its handle, the ancestor's on the ancestor's
#[test]
fn a_redefined_property_is_the_nearest_on_each_handle() {
    let code = generate(&format!(
        "{HEAD}{OPS}class Widget -\n  prop glow i32 i32\nclass Lamp Widget\n  prop glow f64 f64\nclass A Widget\nclass B A\nwire 8\ncallbacks user\n"
    ))
    .unwrap();
    let impls = handle_impls(&code);
    assert_eq!(impls["Lamp"], ["set_glow", "glow"]);
    assert_eq!(impls["B"], ["set_glow", "glow"]);
    assert!(code.contains("pub fn set_glow(self, v: impl Into<f64>) -> bool"));
    assert!(code.contains("pub fn set_glow(self, v: i32) -> bool"));
}

#[test]
fn the_dump_derives_the_classes_and_their_numbers() {
    let d = dump();
    let n = |c: &str| d.classes.iter().position(|x| x.name == c).unwrap() as u32;
    use crate::WidgetClass;
    assert_eq!(
        (Button::CLASS, Widget::CLASS, Text::CLASS),
        (n("Button"), n("Widget"), n("Text"))
    );
}

// The live-tree read above the boundary: `root()` asks the library (call op 0x8000_0003, no arguments); `find_all`
// through a handle of an earlier build asks it with that handle and the class (0x8000_0004: u32 generation, u32 index,
// u32 class); through a handle of the build being written, or outside a callback of its app, it answers no widgets
// without a call (the widget is made when the library replays the build; another app's handle reaches nothing)
#[test]
fn root_and_find_all_ask_the_library_a_builds_own_handle_answers_none_without_a_call() {
    use crate::Commands;
    thread_local!(static KEPT: Cell<Option<Handle<Text>>> = const { Cell::new(None) });
    struct T(Cell<u32>);
    impl App for T {
        fn build(&self, ui: &mut Ui<Self>) {
            self.0.set(self.0.get() + 1);
            match self.0.get() {
                1 => {
                    let own = ui.text("a").handle();
                    assert!(own.find_all::<Widget>().is_empty(), "the build's own: no widgets");
                    KEPT.set(Some(own));
                }
                2 => {
                    ui.text("b");
                    KEPT.get().unwrap().find_all::<Text>();
                }
                _ => {
                    ui.text("c");
                    self.root();
                }
            }
        }
    }
    let rt = Runtime::new(T(Cell::new(0)));
    fake::LAST_CALL.with(|c| c.borrow_mut().take());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::LAST_CALL.with(|c| c.borrow_mut().take()), None, "no call");
    assert_eq!(fake::build(&rt), -1, "the fake library refuses the call");
    let mut args = vec![1, 0, 0, 0, 0, 0, 0, 0];
    args.extend(<Text as crate::WidgetClass>::CLASS.to_le_bytes());
    assert_eq!(
        fake::LAST_CALL.with(|c| c.borrow_mut().take()),
        Some((0x8000_0004, args))
    );
    let rt = Runtime::new(T(Cell::new(2)));
    assert_eq!(fake::build(&rt), -1);
    assert_eq!(
        fake::LAST_CALL.with(|c| c.borrow_mut().take()),
        Some((0x8000_0003, vec![]))
    );
    // outside a callback of its app: nothing, no call
    assert!(KEPT.get().unwrap().find_all::<Widget>().is_empty());
    assert_eq!(fake::LAST_CALL.with(|c| c.borrow_mut().take()), None);
}

// find_all's answer counts its handles: a count the bytes that follow cannot hold is refused by name, before anything is
// made for it (a count near 2^32 would otherwise ask for 16 GiB first)
#[test]
fn a_find_all_answer_counting_more_than_follows_is_refused() {
    for (count, n) in [(3_u32, 3_u64), (u32::MAX, u64::from(u32::MAX))] {
        let mut bytes = count.to_le_bytes().to_vec();
        bytes.extend(4_u32.to_le_bytes());
        let r = std::panic::catch_unwind(|| {
            <crate::handle::All as crate::rt::Answer>::read(&mut crate::wire::Reader::new(&bytes)).0
        });
        assert_eq!(
            super::decode::panic_text(&r.unwrap_err()),
            format!("crymbleui: find_all's answer counts {n} handles; 4 bytes follow")
        );
    }
}

// A drop's widget asked as a class (`DragData::widget_as`, the handle call `is`) and refused by the library: its panic
// names the call by its Rust name (the fake table refuses every call)
#[derive(Default)]
struct Asks {
    item: Cell<Option<Handle<Button>>>,
}

impl App for Asks {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            self.item
                .set(Some(ui.unplaced(|ui| ui.button("item").action(|_| {}).handle())));
            ui.button("ask").action(|s| {
                let item = s.item.get().expect("the build's item");
                let _ = crate::DragData::widget(item).widget_as::<Button>();
            });
        });
    }
}

#[test]
fn a_refused_widget_as_names_its_rust_name() {
    let rt = Runtime::new(Asks::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 1, &[]), -1);
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "crymbleui: `DragData::widget_as`: no library: a table of the crate's tests"
    );
}
