// The kinds of custom widgets and decorations through the real library, headless (public API only), in a binary of
// its own: the registry of kinds is the process's, numbered at first use and never given back. A build that first
// uses new types and then panics never hands its stream to the host, so the host never sees those kinds; the apps
// started after it in the same process (a later test of the same `cargo test`, an app restarted after an error)
// place new types of their own, and work: the host bounds a kind by the registry Rust has, not by the kinds it saw -
// in a matrix's cell too, whose stream the host reads apart from the build's.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{
    App, BoxConstraints, Composite, CustomWidget, Decoration, Grid, Painter, Placed, Rect, Size, Slot, Ui,
};

macro_rules! leaf {
    ($($t:ident),*) => {$(
        crymbleui::data! { struct $t { r: f64 = 2.0 } }
        impl CustomWidget for $t {
            fn measure(&self, c: BoxConstraints) -> Size {
                c.constrain(Size::new(4.0, 4.0))
            }
            fn paint(&self, _: Rect, _: &mut Painter) {}
        }
    )*};
}
leaf!(Lost1, Lost2, Later1, Later2, Later3, InCell, InCardInCell);

crymbleui::data! { struct Rim { a: i32 = 0 } }
impl Decoration for Rim {}

crymbleui::data! { struct Card { a: i32 = 0 } }
impl Composite for Card {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.decorated(&Rim::default()).children(|ui| {
            ui.text("card");
        })
    }
}

// A build that first uses new kinds, then panics (an app bug): its stream never reaches the host
#[derive(Default)]
struct Panics {
    decoration: bool,
}

impl App for Panics {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Panics", 200, 100).children(|ui| {
            if self.decoration {
                ui.compose(Card::default()); // a decoration takes two kinds
            } else {
                ui.custom(Lost1::default());
                ui.custom(Lost2::default());
            }
            panic!("the build fails on purpose");
        });
    }
}

// A correct app that first uses a type of its own
struct Places<W: CustomWidget + Default>(std::marker::PhantomData<W>);

impl<W: CustomWidget + Default> App for Places<W> {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Places", 200, 100).children(|ui| {
            ui.custom(W::default()).id("w");
        });
    }
}

fn starts<W: CustomWidget + Default>() {
    let ui = Headless::new(Places::<W>(std::marker::PhantomData)).unwrap_or_else(|e| panic!("refused: {e:?}"));
    assert!(ui.tree().contains("\nWindow/w\n"), "{}", ui.tree());
}

#[test]
fn apps_after_builds_that_panicked_with_new_kinds_place_new_types_of_their_own() {
    testing::run(|| {
        for decoration in [false, true] {
            let failed =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Headless::new(Panics { decoration })));
            assert!(failed.is_err(), "the build panics");
        }
        // four kinds the host never saw: two widgets, a decoration's two
        starts::<Later1>();
        starts::<Later2>();
        starts::<Later3>();
    });
}

// A matrix whose cells first use types of their own: a custom widget as the cell, and one inside a composite (with a
// decoration) as the cell; neither type was written by any build before
struct Cells;

impl Grid<CellApp> for Cells {
    fn row_count(&self) -> usize {
        3
    }
    fn col_count(&self) -> usize {
        2
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<CellApp>) {
        if col == 0 {
            ui.custom(InCell::default()).id(format!("c{row}"));
        } else {
            ui.compose(CellCard { a: row as i32 });
        }
    }
}

crymbleui::data! { struct CellRim { a: i32 = 0 } }
impl Decoration for CellRim {}

crymbleui::data! { struct CellCard { a: i32 = 0 } }
impl Composite for CellCard {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        let id = format!("d{}", self.a);
        at.decorated(&CellRim::default()).children(|ui| {
            ui.custom(InCardInCell::default()).id(id);
        })
    }
}

struct CellApp {
    cells: Cells,
}

impl App for CellApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Cells", 300, 200).children(|ui| {
            ui.expanded().children(|ui| {
                ui.virtual_matrix(|s| &s.cells).id("m");
            });
        });
    }
}

#[test]
fn a_type_first_used_in_a_matrix_cell_is_placed_there() {
    testing::run(|| {
        let ui = Headless::new(CellApp { cells: Cells }).unwrap_or_else(|e| panic!("refused: {e:?}"));
        for id in ["c0", "c2", "d0", "d2"] {
            assert!(ui.present(id), "{id}:\n{}", ui.tree());
        }
    });
}
