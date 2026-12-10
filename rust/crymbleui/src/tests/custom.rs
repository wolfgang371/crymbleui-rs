// Custom widgets above the boundary, through the measure and paint trampolines as the library calls them (a fake
// table, no library; under Miri too): the kind registry, a widget's place in the build (kind, label, length, data), its size
// and its paint list by its kind, and the failures - a kind this thread does not know, data of the wrong shape, a panic
// in measure or paint - each kept and poisoning the app, never unwinding into the caller.

use super::decode::{Decoder, dump, panic_text, tree};
use crate::app::Runtime;
use crate::boundary::fake;
use crate::custom::kind_of;
use crate::generator::Set;
use crate::{App, BoxConstraints, Color, CustomWidget, Grid, Painter, Rect, Size, Ui, Vec2, Wire};

crymbleui::data! {
    // A widget that answers without asking crymbleui (no library here): `side` square, red, labelled; `boom` panics in both
    #[derive(Clone, Debug, PartialEq)]
    struct Square { side: f64 = 12.0, boom: bool = false }
}

impl CustomWidget for Square {
    fn measure(&self, c: BoxConstraints) -> Size {
        assert!(!self.boom, "a measure fails on purpose");
        Size::new(self.side.min(c.max_width), self.side.min(c.max_height))
    }
    fn paint(&self, b: Rect, p: &mut Painter) {
        assert!(!self.boom, "a paint fails on purpose");
        p.fill_rect(Rect::new(0, 0, b.width, b.height), Color::new(255, 0, 0));
        p.draw_text("sq", Vec2::new(1, 1), Color::WHITE).font_scale(-1);
    }
    fn label(&self) -> Option<&str> {
        Some("Square")
    }
}

// The macro-free path: a hand `Wire` and `Default`
#[derive(Clone, Debug, Default, PartialEq)]
struct Dot {
    radius: f64,
}

impl Wire for Dot {
    fn put(&self, o: &mut Vec<u8>) {
        self.radius.put(o)
    }
    fn get(r: &mut crate::Reader<'_>) -> Self {
        Dot { radius: Wire::get(r) }
    }
}

impl CustomWidget for Dot {
    fn measure(&self, _: BoxConstraints) -> Size {
        Size::new(2.0 * self.radius, 2.0 * self.radius)
    }
    fn paint(&self, _: Rect, p: &mut Painter) {
        p.draw_circle(Vec2::new(self.radius, self.radius), self.radius, Color::WHITE);
    }
}

#[derive(Default)]
struct Two {
    clicks: u32,
}

impl App for Two {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            ui.custom(Square::default()).id("sq").action(|s| s.clicks += 1);
            ui.custom(Dot { radius: 3.0 });
            ui.custom(Square {
                side: 5.0,
                ..Square::default()
            });
        });
    }
}

fn data<W: Wire>(w: &W) -> Vec<u8> {
    let mut o = Vec::new();
    w.put(&mut o);
    o
}

const LOOSE: [f64; 4] = [0.0, 100.0, 0.0, 100.0];

#[test]
fn a_custom_widget_crosses_as_its_kind_and_its_data_and_one_kind_is_one_type() {
    let (t, _, actions) = tree(Two::default());
    let (sq, dot) = (kind_of::<Square>(), kind_of::<Dot>());
    assert_ne!(sq, dot);
    assert_eq!(kind_of::<Square>(), sq, "registered once");
    let hex = |b: Vec<u8>| -> String { b.iter().map(|x| format!("{x:02x}")).collect() };
    assert_eq!(
        t,
        format!(
            "vstack#0\n  custom#45 custom {sq} named \"Square\" [{}] id=\"sq\" &block=@0\n  custom#46 custom {dot} nil [{}]\n  \
             custom#46 custom {sq} named [{}]\n",
            hex(data(&Square::default())),
            hex(data(&Dot { radius: 3.0 })),
            hex(data(&Square {
                side: 5.0,
                ..Square::default()
            }))
        )
    );
    assert_eq!(actions, 1);
}

crymbleui::data! {
    // A widget with a label of its own (not its type's name)
    struct Tagged { n: i32 = 0 }
}

impl CustomWidget for Tagged {
    fn measure(&self, _: BoxConstraints) -> Size {
        Size::new(1.0, 1.0)
    }
    fn paint(&self, _: Rect, _: &mut Painter) {}
    fn label(&self) -> Option<&str> {
        Some("tag")
    }
}

struct Names;

impl App for Names {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            ui.custom(Square::default());
            ui.custom(Tagged::default());
            ui.custom(Tagged::default());
        });
    }
}

// A type's name crosses ONCE per app: with the kind's first widget of the app's first build; every later widget of
// the kind, in that build and the next, names the kind alone. Another app sends it again. A label of the widget's own
// crosses with each widget
#[test]
fn a_types_name_crosses_once_per_app_and_a_label_of_its_own_with_each_widget() {
    let d = dump();
    let (sq, tg) = (kind_of::<Square>(), kind_of::<Tagged>());
    let builds = |rt: &Runtime<Names>| -> [String; 2] {
        [(), ()].map(|()| {
            assert_eq!(fake::build(rt), 0);
            Decoder::new(&d, &rt.output()).all(Set::Element)
        })
    };
    let [first, second] = builds(&Runtime::new(Names));
    assert!(first.contains(&format!("custom {sq} named \"Square\" [")), "{first}");
    assert!(second.contains(&format!("custom {sq} named [")), "{second}");
    for b in [&first, &second] {
        assert_eq!(b.matches(&format!("custom {tg} \"tag\" [")).count(), 2, "{b}");
    }
    let [again, _] = builds(&Runtime::new(Names));
    assert!(
        again.contains(&format!("custom {sq} named \"Square\" [")),
        "another app: {again}"
    );
}

#[test]
fn measure_and_paint_answer_by_the_kind_from_a_fresh_copy_of_the_data() {
    let rt = Runtime::new(Two::default());
    assert_eq!(fake::build(&rt), 0);
    let sq = kind_of::<Square>();
    let (rc, size) = fake::measure(&rt, sq, &data(&Square::default()), [0.0, 8.0, 0.0, 100.0]);
    assert_eq!((rc, size), (0, [8.0, 12.0]), "constrained to the max width");
    let (rc, size) = fake::measure(&rt, kind_of::<Dot>(), &data(&Dot { radius: 4.0 }), LOOSE);
    assert_eq!((rc, size), (0, [8.0, 8.0]));
    let (rc, list) = fake::paint(&rt, sq, &data(&Square::default()), [10.0, 20.0, 30.0, 40.0]);
    assert_eq!(rc, 0);
    let d = dump();
    assert_eq!(
        Decoder::new(&d, &list).all(Set::Paint),
        "fill_rect#1 Rect(x: 0.0, y: 0.0, width: 30.0, height: 40.0) Color(r: 255, g: 0, b: 0, a: 255)\n\
         draw_text#3 \"sq\" Vec2(x: 1.0, y: 1.0) Color(r: 255, g: 255, b: 255, a: 255) font_scale=-1\n"
    );
    let (_, again) = fake::paint(&rt, kind_of::<Dot>(), &data(&Dot { radius: 1.0 }), LOOSE);
    assert_eq!(
        Decoder::new(&d, &again).all(Set::Paint),
        "draw_circle#11 Vec2(x: 1.0, y: 1.0) 1.0 Color(r: 255, g: 255, b: 255, a: 255)\n",
        "the list of the last paint only"
    );
    assert!(!rt.poisoned());
}

#[test]
fn a_kind_this_thread_does_not_know_is_a_failure_that_poisons_the_app() {
    let rt = Runtime::new(Two::default());
    let (rc, _) = fake::measure(&rt, 1_000_000, &[], LOOSE);
    assert_eq!(rc, -1);
    assert!(rt.poisoned());
    let m = panic_text(&rt.take_failure().unwrap());
    assert!(m.contains("no custom widget kind 1000000 on this thread"), "{m}");
    let rt = Runtime::new(Two::default());
    assert_eq!(fake::paint(&rt, 1_000_000, &[], LOOSE).0, -1);
    assert!(rt.poisoned());
}

#[test]
fn data_of_the_wrong_shape_is_a_failure_naming_the_type() {
    let rt = Runtime::new(Two::default());
    let dot = kind_of::<Dot>();
    let mut long = data(&Dot { radius: 1.0 });
    long.push(7);
    assert_eq!(fake::measure(&rt, dot, &long, LOOSE).0, -1);
    let m = panic_text(&rt.take_failure().unwrap());
    assert!(
        m.contains("the data of a `crymbleui::tests::custom::Dot` has 9 bytes, its `Wire::get` read 8"),
        "{m}"
    );
    let rt = Runtime::new(Two::default());
    assert_eq!(fake::paint(&rt, dot, &[1, 2, 3], LOOSE).0, -1, "too short");
    let m = panic_text(&rt.take_failure().unwrap());
    assert_eq!(
        m,
        "crymbleui: the data of a `crymbleui::tests::custom::Dot`: read 8 bytes at 0 of 3: the bytes do not match their \
         type (its `Wire::get` reads other than its `put` wrote)"
    );
    // a value no field takes names the type too
    let rt = Runtime::new(Two::default());
    let sq = kind_of::<Square>();
    let mut bad = data(&Square::default());
    *bad.last_mut().unwrap() = 2;
    assert_eq!(fake::measure(&rt, sq, &bad, LOOSE).0, -1);
    let m = panic_text(&rt.take_failure().unwrap());
    assert!(
        m.starts_with("crymbleui: the data of a `crymbleui::tests::custom::Square`: "),
        "{m}"
    );
}

#[test]
fn a_panic_in_measure_or_paint_is_kept_and_the_poisoned_app_answers_nothing_more() {
    for paint in [false, true] {
        let rt = Runtime::new(Two::default());
        let boom = data(&Square {
            boom: true,
            ..Square::default()
        });
        let sq = kind_of::<Square>();
        let rc = if paint {
            fake::paint(&rt, sq, &boom, LOOSE).0
        } else {
            fake::measure(&rt, sq, &boom, LOOSE).0
        };
        assert_eq!(rc, -1);
        let what = if paint { "paint" } else { "measure" };
        assert_eq!(
            panic_text(&rt.take_failure().unwrap()),
            format!("a {what} fails on purpose")
        );
        // poisoned: even a good widget is not answered, nor a build
        assert_eq!(fake::measure(&rt, sq, &data(&Square::default()), LOOSE).0, -1);
        assert_eq!(fake::paint(&rt, sq, &data(&Square::default()), LOOSE).0, -1);
        assert_eq!(fake::build(&rt), -1);
        assert!(rt.take_failure().is_none(), "the first failure only is kept");
    }
}

#[test]
fn data_defaults_and_the_macro_free_path_read_back_what_they_wrote() {
    let s = Square::default();
    assert_eq!((s.side, s.boom), (12.0, false));
    for w in [Square { side: 3.5, boom: true }, s] {
        assert_eq!(Square::get(&mut crate::Reader::new(&data(&w))), w);
    }
    let d = Dot { radius: 2.25 };
    assert_eq!(Dot::get(&mut crate::Reader::new(&data(&d))), d);
}

// A matrix whose cells each place a `Square`, in an app whose build may place one too
struct Squares;

impl Grid<Cells> for Squares {
    fn row_count(&self) -> usize {
        3
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _: usize, _: usize, ui: &mut Ui<Cells>) {
        ui.custom(Square::default());
    }
}

struct Cells {
    in_build: bool,
    squares: Squares,
}

impl App for Cells {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            if self.in_build {
                ui.custom(Square::default());
            }
            ui.virtual_matrix(|s| &s.squares);
        });
    }
}

// A matrix's cells name a custom widget's type as the app's builds do: once per app - the first cell made, when no
// build sent it; none, when one did - and a later build names it by the kind alone
#[test]
fn a_types_name_crosses_once_per_app_through_a_matrixs_cells_too() {
    let d = dump();
    let sq = kind_of::<Square>();
    let cell = |rt: &Runtime<Cells>, row: i32| -> String {
        let (rc, b) = fake::grid(rt, 0, row, 0);
        assert_eq!(rc, 0, "{:?}", rt.take_failure().map(|p| panic_text(&p)));
        Decoder::new(&d, &b[4..]).all(Set::Element)
    };
    let named = format!("custom {sq} named \"Square\" [");
    let known = format!("custom {sq} named [");
    let rt = Runtime::new(Cells {
        in_build: false,
        squares: Squares,
    });
    assert_eq!(fake::build(&rt), 0);
    let cells: Vec<String> = (0..3).map(|r| cell(&rt, r)).collect();
    assert!(cells[0].contains(&named), "{}", cells[0]);
    for c in &cells[1..] {
        assert!(c.contains(&known) && !c.contains("Square"), "{c}");
    }
    rt.state_mut().in_build = true;
    assert_eq!(fake::build(&rt), 0);
    let b = Decoder::new(&d, &rt.output()).all(Set::Element);
    assert!(b.contains(&known), "the build after the cells: {b}");
    let rt = Runtime::new(Cells {
        in_build: true,
        squares: Squares,
    });
    assert_eq!(fake::build(&rt), 0);
    assert!(Decoder::new(&d, &rt.output()).all(Set::Element).contains(&named));
    assert!(cell(&rt, 0).contains(&known), "the build sent it");
}

crymbleui::data! {
    // A decoration: it takes two kinds (its background's, its foreground's)
    struct Rim { n: i32 = 0 }
}

impl crate::Decoration for Rim {}

// The `kinds` callback answers how many kinds the registry holds: one per widget type at its first use, two per
// decoration, none for a type used again - and kinds first used by a build that panicked stay counted (the host bounds
// a stream's kinds by this answer, not by the kinds it met)
#[test]
fn the_kinds_callback_answers_the_registrys_size_kinds_of_a_panicked_build_included() {
    let rt = Runtime::new(Two::default());
    assert_eq!(fake::kinds(&rt), 0, "a fresh thread's registry");
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::kinds(&rt), 2, "Square, Dot");
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::kinds(&rt), 2, "used again: no new kind");
    crate::custom::decoration_kind_of::<Rim>();
    assert_eq!(fake::kinds(&rt), 4, "a decoration's two");
    let lost = std::panic::catch_unwind(|| {
        kind_of::<Tagged>();
        panic!("a build that panics after its first use")
    });
    assert!(lost.is_err());
    assert_eq!(fake::kinds(&rt), 5);
}
