// Composites and a Rust widget's type name through the real library, headless, as an application's tests use them
// (public API only): a composite named in the tree by its type (`data!`'s name; a hand `Wire` without one: crymbleui's
// class name), a custom widget named likewise, a decoration painted under and over its container's children, actions
// inside a composite across rebuilds, every composable builder placed, and a panic caught inside a build that left an
// element open (in a composite's build or a plain element's block): the build fails, naming the element.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{
    App, BoxConstraints, Color, Composite, CustomWidget, Decoration, DragData, Grid, Painter, Placed, Reader, Rect,
    Size, Slot, Ui, Wire,
};
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

crymbleui::data! {
    // tutorial-21's InfoCard, with a counter button inside
    #[derive(Clone)]
    struct InfoCard { title: String = String::new() }
}

impl Composite for InfoCard {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack()
            .spacing(5.0)
            .padding(10.0)
            .background_color(Color::new(60, 60, 80))
            .children(|ui| {
                ui.text(&self.title).font_scale(1);
            })
    }
}

// A composite whose `Wire` is written by hand, without a name: crymbleui's name of its class
struct Nameless;

impl Wire for Nameless {
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut Reader<'_>) -> Self {
        Nameless
    }
}

impl Composite for Nameless {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.hstack().children(|ui| {
            ui.text("nameless");
        })
    }
}

crymbleui::data! {
    // a decorated card: its background filled, a frame over its children (tutorial-21's FancyCard, two colours)
    #[derive(Clone)]
    struct Fancy { fill: Color = Color::new(200, 40, 40), frame: Color = Color::new(250, 220, 0), framed: bool = true }
}

impl Decoration for Fancy {
    fn background(&self, b: Rect, p: &mut Painter) {
        p.fill_rect(Rect::new(0, 0, b.width, b.height), self.fill);
    }
    fn foreground(&self, b: Rect, p: &mut Painter) {
        if self.framed {
            p.draw_rect(Rect::new(0, 0, b.width, b.height), self.frame).width(2.0);
        }
    }
}

impl Composite for Fancy {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.decorated(&self).padding(15.0).spacing(8.0).children(|ui| {
            ui.text("fancy");
        })
    }
}

crymbleui::data! {
    // tutorial-21's ColoredCircle: a custom widget named by its type
    #[derive(Clone)]
    struct Dot { r: f64 = 6.0 }
}

impl CustomWidget for Dot {
    fn measure(&self, c: BoxConstraints) -> Size {
        c.constrain(Size::new(self.r * 2.0, self.r * 2.0))
    }
    fn paint(&self, _: Rect, _: &mut Painter) {}
}

// A custom widget whose `Wire` is written by hand, without a name: `ForeignWidget`, crymbleui's class name
struct Plain;

impl Wire for Plain {
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut Reader<'_>) -> Self {
        Plain
    }
}

impl CustomWidget for Plain {
    fn measure(&self, c: BoxConstraints) -> Size {
        c.constrain(Size::new(4.0, 4.0))
    }
    fn paint(&self, _: Rect, _: &mut Painter) {}
}

crymbleui::data! {
    // a composite with a button inside: its action is the app's, as any action of the build
    struct Counter { label: String = String::new() }
}

impl Composite for Counter {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.flow().children(|ui| {
            ui.text(&self.label).id("count");
        })
    }
}

#[derive(Default)]
struct Cards {
    clicks: u32,
    fancy: Fancy,
}

impl App for Cards {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Cards", 300, 300).children(|ui| {
            ui.vstack().children(|ui| {
                ui.compose(InfoCard {
                    title: "Feature A".into(),
                });
                ui.compose(Nameless);
                ui.compose(self.fancy.clone());
                ui.custom(Dot::default());
                ui.custom(Plain);
                ui.compose(Counter {
                    label: format!("Clicks: {}", self.clicks),
                });
                ui.button("Inc").id("inc").action(|s| s.clicks += 1);
            });
        });
    }
}

fn paths(h: &Headless<Cards>) -> Vec<String> {
    h.tree().lines().skip(1).map(str::to_string).collect()
}

#[test]
fn a_composite_and_a_custom_widget_are_named_by_their_type_else_by_crymbleuis_class() {
    testing::run(|| {
        let h = Headless::new(Cards::default()).unwrap();
        assert_eq!(
            paths(&h),
            [
                "Window",
                "Window/VStack",
                "Window/VStack/InfoCard",
                "Window/VStack/InfoCard/Feature A",
                "Window/VStack/ComposedHStack",
                "Window/VStack/ComposedHStack/nameless",
                "Window/VStack/Fancy",
                "Window/VStack/Fancy/fancy",
                "Window/VStack/Dot",
                "Window/VStack/ForeignWidget",
                "Window/VStack/Counter",
                "Window/VStack/Counter/count",
                "Window/VStack/inc",
            ]
        );
    });
}

// The colours of the window's pixels, counted (RGBA rows)
fn count(px: &[u8], c: Color) -> usize {
    px.chunks(4).filter(|p| p[..3] == [c.r, c.g, c.b]).count()
}

#[test]
fn a_decoration_paints_its_background_under_the_children_and_its_foreground_over_them() {
    testing::run(|| {
        let mut h = Headless::new(Cards::default()).unwrap();
        let fancy = Fancy::default();
        let px = h.pixels();
        let (fill, frame) = (count(&px, fancy.fill), count(&px, fancy.frame));
        assert!(fill > 1000, "the background fills the card: {fill} pixels");
        assert!(frame > 100, "the frame is drawn: {frame} pixels");
        assert!(
            h.text_log().iter().any(|(t, _)| t == "fancy"),
            "the child is drawn over the background"
        );
        // without its foreground the frame is gone and the background shows where it was
        h.state_mut().fancy.framed = false;
        let px = h.pixels();
        assert_eq!(count(&px, fancy.frame), 0);
        assert!(
            count(&px, fancy.fill) > fill,
            "the background shows under where the frame was"
        );
    });
}

#[test]
fn a_composites_children_are_rebuilt_with_the_state_and_actions_beside_it_run() {
    testing::run(|| {
        let mut h = Headless::new(Cards::default()).unwrap();
        assert_eq!(h.text("count"), "Clicks: 0");
        h.click("inc");
        h.click("inc");
        assert_eq!(h.text("count"), "Clicks: 2");
        assert_eq!(paths(&h).len(), 13, "the same tree after the rebuilds");
    });
}

crymbleui::data! {
    // every composable builder in one composite each
    struct Tabbed { n: i32 = 0 }
}

impl Composite for Tabbed {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.tabs().active(1).children(|ui| {
            ui.tab("one").children(|ui| {
                ui.text("t1");
            });
            ui.tab("two").children(|ui| {
                ui.text("t2").id("t2");
            });
        })
    }
}

struct Tabs;

impl App for Tabs {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tabs", 200, 120).children(|ui| {
            ui.compose(Tabbed::default());
        });
    }
}

#[test]
fn a_composite_of_tabs_takes_its_pages_and_the_builders_arguments() {
    testing::run(|| {
        let mut h = Headless::new(Tabs).unwrap();
        let tree = h.tree();
        assert!(tree.contains("\nWindow/Tabbed/TabPage/t2\n"), "{tree}");
        assert!(h.present("t2"));
        // `active(1)`: the second page is the one shown (a hidden page is present too, but not drawn)
        let drawn: Vec<String> = h.text_log().into_iter().map(|(t, _)| t).collect();
        assert!(drawn.iter().any(|t| t == "t2"), "the active page is drawn: {drawn:?}");
        assert!(!drawn.iter().any(|t| t == "t1"), "the other page is not: {drawn:?}");
    });
}

crymbleui::data! {
    // a decoration whose type no build placed before the app's first rebuild
    struct Late { n: i32 = 0 }
}

impl Decoration for Late {
    fn background(&self, b: Rect, p: &mut Painter) {
        p.fill_rect(Rect::new(0, 0, b.width, b.height), Color::new(30, 160, 30));
    }
    fn foreground(&self, b: Rect, p: &mut Painter) {
        p.draw_rect(Rect::new(0, 0, b.width, b.height), Color::new(250, 220, 0))
            .width(2.0);
    }
}

impl Composite for Late {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.decorated(&self).padding(10.0).children(|ui| {
            ui.text("late");
        })
    }
}

#[derive(Default)]
struct LateApp {
    on: bool,
}

impl App for LateApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Late", 200, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.button("go").id("go").action(|s| s.on = true);
                if self.on {
                    ui.compose(Late::default());
                }
            });
        });
    }
}

#[test]
fn a_decoration_first_placed_in_a_rebuild_paints_its_own_background_and_foreground() {
    testing::run(|| {
        let mut h = Headless::new(LateApp::default()).unwrap();
        h.click("go");
        let px = h.pixels();
        let (fill, frame) = (count(&px, Color::new(30, 160, 30)), count(&px, Color::new(250, 220, 0)));
        assert!(fill > 1000, "the background fills the card: {fill} pixels");
        assert!(frame > 100, "the frame is drawn over it: {frame} pixels");
    });
}

// A COMPOSITE WHOSE BUILD PANICS, the panic caught by the app around `ui.compose(..)` (Crystal's `rescue` around
// `widget Bang.new`). Crystal keeps such a composite: crymbleui attaches a composite before it calls its `def build`, so
// the raise leaves it in the tree with what its build wrote before the raise. Rust does not carry that half-built
// element: the build fails, naming the innermost element the panic left open and the composite it is in (the composite
// itself when it panicked before its element), wherever the app caught it - before its window, inside it, in a
// matrix's cell, in a row of a `recursive_grid` - and when a composite around it caught it and went on
fn message(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

// The panic `make` comes back with (`Headless::new`'s first build, or an act's rebuild)
fn fails<R>(make: impl FnOnce() -> R) -> String {
    message(catch_unwind(AssertUnwindSafe(make)).err().expect("the build fails"))
}

fn left_open(what: &str) -> String {
    format!(
        "crymbleui: a panic left an element open: {what}; the app caught it, but a build cannot take back an element it \
         began, so the build fails"
    )
}

crymbleui::data! {
    // a custom widget first written inside the composite that panics
    struct Kept { r: f64 = 3.0 }
}

impl CustomWidget for Kept {
    fn measure(&self, c: BoxConstraints) -> Size {
        c.constrain(Size::new(6.0, 6.0))
    }
    fn paint(&self, _: Rect, _: &mut Painter) {}
}

crymbleui::data! {
    // 0 panics before its element, 1 inside its children, 2 inside a composite nested in it, 3 catches 1 and goes on
    struct Bang { at: u8 = 0 }
}

impl Composite for Bang {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        match self.at {
            0 => panic!("the composite fails before its element"),
            1 => at.vstack().children(|ui| {
                ui.button("lost").id("lost").action(|_| {});
                ui.custom(Kept::default());
                panic!("the composite fails inside its children")
            }),
            2 => at.hstack().children(|ui| {
                ui.text("outer").id("outer");
                ui.compose(Bang { at: 1 });
            }),
            _ => at.hstack().children(|ui| {
                let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Bang { at: 1 })));
                assert!(caught.is_err());
                ui.text("rest").id("rest");
            }),
        }
    }
}

struct Rescued {
    at: u8,
    // where the app catches it: before its window (a statement and the window follow), inside the window, in a matrix's
    // cell, in a row of a `recursive_grid`
    place: u8,
}

impl Grid<Rescued> for Rescued {
    fn row_count(&self) -> usize {
        4
    }
    fn col_count(&self) -> usize {
        2
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Rescued>) {
        let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Bang { at: self.at })));
        assert_eq!(caught.is_err(), self.at != 3);
        ui.text(format!("{row}.{col}")).id(format!("c{row}.{col}"));
    }
}

impl App for Rescued {
    fn build(&self, ui: &mut Ui<Self>) {
        let rescue = |ui: &mut Ui<Self>| {
            let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Bang { at: self.at })));
            assert_eq!(caught.is_err(), self.at != 3, "the composite's build panics");
        };
        if self.place == 0 {
            rescue(ui);
        }
        ui.on_closed(|_| {});
        ui.window("Rescued", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                if self.place == 1 {
                    rescue(ui);
                }
                ui.custom(Kept::default()).id("kept");
                ui.button("after").id("after").action(|_| {});
                if self.place == 2 {
                    ui.expanded().children(|ui| {
                        ui.virtual_matrix(|s| s).id("m");
                    });
                }
                if self.place == 3 {
                    ui.recursive_grid().rows(|g| {
                        g.row(|ui| {
                            rescue(ui);
                            ui.text("cell").id("cell");
                        });
                    });
                }
            });
        });
    }
}

#[test]
fn a_panic_caught_around_a_composite_fails_the_build_naming_the_element_it_left_open() {
    testing::run(|| {
        for place in 0..4 {
            // caught before the window, a composite that does not panic would be a second root: 3 only inside it
            for at in [1, 0, 2, 3].into_iter().filter(|&at| place != 0 || at != 3) {
                let m = fails(|| Headless::new(Rescued { at, place }).map(|_| ()));
                // the innermost open element: the composite itself (0), its vstack (1), the nested one's vstack (2), the
                // vstack of the one the composite around it caught (3)
                let what = if at == 0 {
                    "`Bang`"
                } else {
                    "`vstack`, in the composite `Bang`"
                };
                assert_eq!(m, left_open(what), "place {place}, at {at}");
            }
        }
    });
}

crymbleui::data! {
    // a plain element inside the composite's element panics
    struct Deep { n: i32 = 0 }
}

impl Composite for Deep {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.hstack().children(|ui| {
            ui.text("deep");
            ui.vstack()
                .children(|_| panic!("a plain element inside a composite fails"));
        })
    }
}

// A PANIC CAUGHT AROUND A PLAIN ELEMENT whose block panicked: the element is left open, and the build fails by its name
// as for a composite; nested, the innermost open element is named: a plain element inside a plain one, a plain element
// inside a composite inside a plain one
struct PlainPanic(u8);

impl App for PlainPanic {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("P", 200, 200).children(|ui| {
            let caught = catch_unwind(AssertUnwindSafe(|| match self.0 {
                0 => ui.vstack().children(|ui| {
                    ui.text("x");
                    panic!("inside a plain element");
                }),
                1 => ui.vstack().children(|ui| {
                    ui.text("x");
                    ui.hstack().children(|_| panic!("inside a nested plain element"));
                }),
                _ => ui.flow().children(|ui| {
                    ui.compose(Deep::default());
                }),
            }));
            assert!(caught.is_err());
            ui.text("after").id("after");
        });
    }
}

#[test]
fn a_panic_caught_around_a_plain_element_fails_the_build_naming_the_innermost_open_element() {
    testing::run(|| {
        for (n, what) in ["`vstack`", "`hstack`", "`vstack`, in the composite `Deep`"]
            .into_iter()
            .enumerate()
        {
            let m = fails(|| Headless::new(PlainPanic(n as u8)).map(|_| ()));
            assert_eq!(m, left_open(what), "{n}");
        }
    });
}

// AFTER SUCH A FAILURE nothing of the failed build stays: the app's tree is the one before it (a rebuild that fails),
// and the next app runs as it would in a process that never saw the failure - its tree (path ids of id-less and id'd
// elements), pixels, text drawn, clicks on id-less and id'd actions, a function's answer, a custom widget's kind first
// named in the failed build, an unplaced widget made there, a drag and its drop, the hooks, a rebuild
crymbleui::data! { struct Fresh { r: f64 = 2.0 } }

impl CustomWidget for Fresh {
    fn measure(&self, c: BoxConstraints) -> Size {
        c.constrain(Size::new(7.0, 7.0))
    }
    fn paint(&self, _: Rect, _: &mut Painter) {}
}

const ITEMS: [&str; 3] = ["a", "b", "c"];

crymbleui::data! { struct Spill { at: u8 = 0 } }

impl Composite for Spill {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack().children(|ui| {
            ui.text("spilled");
            ui.button("cbtn").action(|_| panic!("the failed build's action ran"));
            let none = BTreeSet::new();
            ui.combo_box_items(&ITEMS, &none)
                .summary(|_| "COMPOSITE".into())
                .action(|_, _| panic!("the failed build's combo ran"));
            ui.custom(Fresh::default());
            ui.unplaced(|ui| {
                ui.button("U").action(|_| {});
            });
            ui.draggable(Some(DragData::text("cut"))).children(|ui| {
                ui.text("d");
            });
            panic!("spill")
        })
    }
}

#[derive(Default)]
struct Cut {
    with: bool,
    clicks: u32,
    idless: u32,
    closed: u32,
    set: BTreeSet<i32>,
    drops: Vec<String>,
}

impl App for Cut {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.on_closed(|s| s.closed += 1);
        ui.window("C", 400, 400).children(|ui| {
            ui.vstack().children(|ui| {
                if self.with {
                    let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Spill::default())));
                    assert!(caught.is_err());
                }
                ui.text("later");
                ui.button("idless").action(|s| s.idless += 1);
                ui.button("go").id("go").action(|s| s.clicks += 1);
                ui.combo_box_items(&ITEMS, &self.set)
                    .id("combo")
                    .summary(|_| "APP".into())
                    .action(|s, n| s.set = n);
                ui.custom(Fresh::default());
                ui.draggable(Some(DragData::text("app"))).id("src").children(|ui| {
                    ui.text("S");
                });
                ui.drop_zone(&["text"])
                    .id("zone")
                    .on_drop(|s, d, _| s.drops.push(d.display_text().unwrap_or("?").to_string()))
                    .children(|ui| {
                        ui.text("Zone");
                    });
            });
        });
    }
}

type Played = (
    String,
    Vec<u8>,
    Vec<(String, f64)>,
    (u32, u32, Vec<String>, u32),
    String,
);

fn play() -> Played {
    let mut h = Headless::new(Cut::default()).unwrap();
    let (tree, px, log) = (h.tree(), h.pixels(), h.text_log());
    h.click("go");
    h.drag("src", "zone");
    let rebuilt = h.tree();
    h.close();
    let s = h.state();
    let after = (s.clicks, s.idless, s.drops.clone(), s.closed);
    drop(s);
    (tree, px, log, after, rebuilt)
}

#[test]
fn after_a_build_failed_by_a_caught_panic_nothing_of_it_stays() {
    testing::run(|| {
        let never = play();
        assert!(never.2.iter().any(|(t, _)| t.contains("APP")), "{:?}", never.2);
        assert_eq!(never.3, (1, 0, vec!["app".to_string()], 1));
        let what = "`vstack`, in the composite `Spill`";
        let m = fails(|| {
            Headless::new(Cut {
                with: true,
                ..Cut::default()
            })
            .map(|_| ())
        });
        assert_eq!(m, left_open(what));
        // a rebuild that fails: the tree before it stays
        let mut h = Headless::new(Cut::default()).unwrap();
        let before = h.tree();
        let m = fails(|| h.state_mut().with = true);
        assert_eq!(m, left_open(what));
        assert_eq!(h.tree(), before);
        drop(h);
        let after = play();
        assert_eq!(never.0, after.0, "trees");
        assert!(never.1 == after.1, "pixels");
        assert_eq!(never.2, after.2, "text drawn");
        assert_eq!(never.3, after.3, "clicks, drops, on_closed");
        assert_eq!(never.4, after.4, "the tree after a rebuild");
    });
}

crymbleui::data! {
    // makes a handle inside its children, then panics
    struct Handled { n: i32 = 0 }
}

impl Composite for Handled {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack().children(|ui| {
            ui.text("h").id("h").handle().set_text("written");
            panic!("the composite fails after making a handle")
        })
    }
}

struct HandleRescued;

impl App for HandleRescued {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Handled", 200, 100).children(|ui| {
            let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Handled::default())));
            assert!(caught.is_err());
            ui.text("after").id("after").handle().set_text("mine");
        });
    }
}

// A composite that made a handle before it panicked: the build fails as any other, naming the element left open
#[test]
fn a_composite_that_made_a_handle_and_panicked_fails_the_build_by_name() {
    testing::run(|| {
        let m = fails(|| Headless::new(HandleRescued).map(|_| ()));
        assert_eq!(m, left_open("`vstack`, in the composite `Handled`"));
    });
}

// USER DATA AND A CAUGHT PANIC: an element given user data takes a place of the build (as `.handle()` does), and a
// panic after it - after its element, or inside its builder - fails the build by the one rule, naming the element left
// open, in a composite and in a plain element alike (the app made no handle)
crymbleui::data! {
    // 0 panics after its button with user data, 1 inside that button's builder after `.user_data`
    struct Pairs { at: u8 = 0 }
}

fn scale() -> i32 {
    panic!("an argument after the user data fails")
}

impl Composite for Pairs {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack().children(|ui| {
            if self.at == 0 {
                ui.button("Inner").user_data(&[("k", "inner")]).action(|_| {});
                panic!("the composite fails after giving user data")
            }
            ui.button("Inner")
                .user_data(&[("k", "inner")])
                .font_scale(scale())
                .action(|_| {});
        })
    }
}

struct PairsRescued(u8);

impl App for PairsRescued {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Pairs", 200, 100).children(|ui| {
            let caught = catch_unwind(AssertUnwindSafe(|| match self.0 {
                at @ (0 | 1) => ui.compose(Pairs { at }),
                _ => ui.vstack().children(|ui| {
                    ui.button("Plain").user_data(&[("k", "plain")]).action(|_| {});
                    panic!("a plain element fails after its child's user data")
                }),
            }));
            assert!(caught.is_err());
            ui.text("after").id("after");
        });
    }
}

#[test]
fn a_panic_after_user_data_fails_the_build_by_the_one_rule() {
    testing::run(|| {
        for (n, what) in [
            "`vstack`, in the composite `Pairs`",
            "`button`, in the composite `Pairs`",
            "`vstack`",
        ]
        .into_iter()
        .enumerate()
        {
            let m = fails(|| Headless::new(PairsRescued(n as u8)).map(|_| ()));
            assert_eq!(m, left_open(what), "case {n}");
        }
    });
}

// A WIDGET DRAG INSIDE A COMPOSITE: an unplaced widget made in a composite's build, its handle carried by a draggable
// there, dropped as itself; a composite whose build panics after making an unplaced widget, with its handle or without,
// fails the build by name as any other
crymbleui::data! {
    // 0 places a drag of its own unplaced item; 1 makes one with its handle, then panics; 2 makes one without a handle,
    // then panics
    struct Carrier { at: u8 = 0 }
}

impl Composite for Carrier {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack().children(|ui| match self.at {
            0 => {
                let item = ui.unplaced(|ui| ui.button("Inner").id("inner").action(|_| {}).handle());
                ui.draggable(Some(DragData::widget(item))).id("csrc").children(|ui| {
                    ui.text("from the composite");
                });
            }
            1 => {
                let _item = ui.unplaced(|ui| ui.button("Lost").action(|_| {}).handle());
                panic!("the composite fails after making an unplaced widget and its handle")
            }
            _ => {
                ui.unplaced(|ui| {
                    ui.button("Lost").action(|_| {});
                });
                panic!("the composite fails after making an unplaced widget")
            }
        })
    }
}

#[derive(Default)]
struct Carried {
    at: u8,
    drops: Vec<Option<String>>,
}

impl App for Carried {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Carried", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                let at = self.at;
                let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Carrier { at })));
                assert_eq!(caught.is_err(), at != 0);
                let item = ui.unplaced(|ui| ui.button("Outer").id("outer").action(|_| {}).handle());
                ui.draggable(Some(DragData::widget(item))).id("src").children(|ui| {
                    ui.text("from the app");
                });
                ui.drop_zone(&["widget"])
                    .id("zone")
                    .on_drop(|s, data, _| {
                        s.drops
                            .push(data.widget_as::<crymbleui::widget::Button>().and_then(|b| b.text()))
                    })
                    .children(|ui| {
                        ui.text("Zone");
                    });
            });
        });
    }
}

#[test]
fn an_unplaced_widget_made_in_a_composites_build_drops_as_itself() {
    testing::run(|| {
        let mut h = Headless::new(Carried::default()).unwrap();
        assert!(!h.present("inner") && !h.present("outer"), "placed nowhere");
        h.drag("csrc", "zone");
        h.drag("src", "zone");
        assert_eq!(h.state().drops, [Some("Inner".to_string()), Some("Outer".to_string())]);
    });
}

#[test]
fn a_composite_that_made_an_unplaced_widget_and_panicked_fails_the_build_by_name() {
    testing::run(|| {
        for at in [1, 2] {
            let m = fails(|| {
                Headless::new(Carried {
                    at,
                    ..Carried::default()
                })
                .map(|_| ())
            });
            assert_eq!(m, left_open("`vstack`, in the composite `Carrier`"), "{at}");
        }
    });
}
