// A drag of a widget instance through the real library, headless (public API only): crymbleui's
// `WidgetDragData.new(Button.new("Item"))` is `DragData::widget` of an unplaced element's handle. The drop tells which
// widget it was (its handle, equal to the build's) and of which class; a zone that refuses it drops nothing, nor does a
// release over no zone; a rebuild during the drag leaves the drag the instance it took, which no handle of the new
// build names; the draggable removed during the drag ends it; the unplaced block makes one widget; a handle of another
// build is refused when the build writes the drag; two apps one after the other share nothing.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::widget::{Button, Text, Widget};
use crymbleui::{App, DragData, Handle, Ui};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

// What an on_drop read of the drag: its text, whether its widget is the build's item, as a Button, as a Text, as any
// Widget, and the item's text read through the drop's handle
#[derive(Debug, PartialEq)]
struct Dropped {
    text: Option<String>,
    the_item: bool,
    button: bool,
    text_widget: bool,
    widget: bool,
    reads: Option<String>,
}

struct Lab {
    label: String,
    source: bool,
    unplaced: bool,
    drops: Vec<Dropped>,
    // every drop's data, kept past its callback
    kept: Vec<DragData>,
}

impl Default for Lab {
    fn default() -> Self {
        Lab {
            label: "Item".into(),
            source: true,
            unplaced: true,
            drops: Vec::new(),
            kept: Vec::new(),
        }
    }
}

impl App for Lab {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Lab", 300, 300).children(|ui| {
            ui.vstack().children(|ui| {
                // `WidgetDragData.new(Button.new("Item"))`; with no unplaced item, the draggable drags a text
                let item = self
                    .unplaced
                    .then(|| ui.unplaced(|ui| ui.button(self.label.as_str()).id("item").action(|_| {}).handle()));
                if self.source {
                    let data = item.map_or_else(|| DragData::text("Note"), DragData::widget);
                    ui.draggable(Some(data)).id("src").children(|ui| {
                        ui.text("Widget");
                    });
                }
                ui.drop_zone(&["widget"])
                    .id("zone")
                    .on_drop(move |s, data, _pos| {
                        let b = data.widget_as::<Button>();
                        s.kept.push(data.clone());
                        s.drops.push(Dropped {
                            text: data.display_text().map(str::to_string),
                            the_item: item.is_some() && b == item,
                            button: b.is_some(),
                            text_widget: data.widget_as::<Text>().is_some(),
                            widget: data.widget_as::<Widget>().is_some(),
                            reads: b.and_then(|b| b.text()),
                        });
                    })
                    .children(|ui| {
                        ui.text("Widget Zone");
                    });
                ui.drop_zone(&["text"])
                    .id("tzone")
                    .on_drop(|s, _data, _pos| s.label = "a text zone took it".into())
                    .children(|ui| {
                        ui.text("Text Zone");
                    });
                ui.text("Elsewhere").id("out");
            });
        });
    }
}

fn dropped(text: &str, the_item: bool) -> Dropped {
    Dropped {
        text: Some(text.into()),
        the_item,
        button: the_item,
        text_widget: false,
        widget: the_item,
        reads: the_item.then(|| text.into()),
    }
}

fn message(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

#[test]
fn the_drop_tells_which_widget_it_was_and_its_class() {
    testing::run(|| {
        let mut ui = Headless::new(Lab::default()).unwrap();
        assert!(!ui.present("item"), "the unplaced item is in no tree");
        ui.drag("src", "zone");
        assert_eq!(ui.state().drops, [dropped("Item", true)]);
        // the drop rebuilt the app: the next drag carries the new build's item, and is that one
        ui.drag("src", "zone");
        assert_eq!(ui.state().drops[1], dropped("Item", true));
    });
}

#[test]
fn a_zone_that_refuses_the_drag_and_a_release_over_no_zone_drop_nothing() {
    testing::run(|| {
        let mut ui = Headless::new(Lab::default()).unwrap();
        let refused = catch_unwind(AssertUnwindSafe(|| ui.drag("src", "tzone"))).map_err(message);
        let refused = refused.expect_err("the text zone refuses a widget drag");
        assert!(
            refused.contains("drag src onto tzone: the drop was refused: ") && refused.contains("(a widget drag)"),
            "{refused}"
        );
        ui.hold("src", "out");
        ui.release();
        assert!(ui.state().drops.is_empty());
        assert_eq!(ui.state().label, "Item");
        ui.hold("src", "zone");
        ui.release();
        assert_eq!(ui.state().drops, [dropped("Item", true)]);
    });
}

#[test]
fn a_rebuild_during_the_drag_leaves_it_the_instance_it_took_which_no_handle_of_the_new_build_names() {
    testing::run(|| {
        let mut ui = Headless::new(Lab::default()).unwrap();
        ui.hold("src", "zone");
        ui.state_mut().label = "Item2".into();
        ui.release();
        // crymbleui's drag holds the first build's button: its label, and no valid handle (its build was replaced)
        assert_eq!(
            ui.state().drops,
            [Dropped {
                text: Some("Item".into()),
                the_item: false,
                button: false,
                text_widget: false,
                widget: false,
                reads: None,
            }]
        );
        // the live build's own item drags as itself
        ui.drag("src", "zone");
        assert_eq!(ui.state().drops[1], dropped("Item2", true));
    });
}

#[test]
fn the_draggable_removed_during_the_drag_ends_it_and_an_item_no_longer_written_is_dropped_invalid() {
    testing::run(|| {
        let mut ui = Headless::new(Lab::default()).unwrap();
        ui.hold("src", "zone");
        ui.state_mut().source = false;
        ui.release();
        assert!(
            ui.state().drops.is_empty(),
            "a rebuild that removes the draggable ends its drag"
        );
        drop(ui);

        let mut ui = Headless::new(Lab::default()).unwrap();
        ui.hold("src", "zone");
        ui.state_mut().unplaced = false; // the draggable drags a text now; the drag keeps what it took
        ui.release();
        let s = ui.state();
        assert_eq!(
            (s.drops.len(), s.drops[0].text.as_deref(), s.drops[0].widget),
            (1, Some("Item"), false)
        );
    });
}

#[test]
fn two_apps_one_after_the_other_each_drop_their_own_item() {
    testing::run(|| {
        for _ in 0..2 {
            let mut ui = Headless::new(Lab::default()).unwrap();
            ui.drag("src", "zone");
            assert_eq!(ui.state().drops, [dropped("Item", true)]);
        }
    });
}

// A widget drag made in Rust: of type "widget", its text unknown until it crossed; no widget outside a callback
#[derive(Default)]
struct Made {
    seen: Cell<Option<(String, Option<String>, bool)>>,
}

impl App for Made {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Made", 200, 100).children(|ui| {
            let item = ui.unplaced(|ui| ui.text("x").handle());
            let d = DragData::widget(item);
            // in `build` the item is made only when crymbleui replays the build: no widget yet
            self.seen.set(Some((
                d.data_type().into(),
                d.display_text().map(str::to_string),
                d.widget_as::<Text>().is_some(),
            )));
            ui.draggable(Some(d)).children(|ui| {
                ui.text("drag");
            });
        });
    }
}

#[test]
fn a_widget_drag_made_in_build_is_of_type_widget_with_no_text_and_no_widget_yet() {
    testing::run(|| {
        let ui = Headless::new(Made::default()).unwrap();
        assert_eq!(ui.state().seen.take(), Some(("widget".into(), None, false)));
        assert!(DragData::text("t").widget_as::<Widget>().is_none());
    });
}

// Another app whose build's first handle is a button, as the Lab's: a kept drag of the Lab names (build, place) that
// exist in it too. Its `probe` button reads that drag's widget in a callback of THIS app
struct Other {
    foreign: DragData,
    read: Option<(bool, bool)>,
}

impl App for Other {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Other", 200, 100).children(|ui| {
            ui.button("Item")
                .id("probe")
                .action(|s: &mut crymbleui::State<'_, Other>| {
                    let r = (
                        s.foreign.widget_as::<Button>().is_some(),
                        s.foreign.widget_as::<Widget>().is_some(),
                    );
                    s.read = Some(r);
                })
                .handle();
        });
    }
}

#[test]
fn a_dropped_widget_is_none_outside_a_callback_of_its_app_and_in_another_apps() {
    testing::run(|| {
        let mut ui = Headless::new(Lab::default()).unwrap();
        ui.drag("src", "zone");
        assert_eq!(ui.state().drops, [dropped("Item", true)]);
        let kept = ui.state().kept[0].clone();
        // outside every callback (the app is still running, its build replaced by the drop's rebuild, not dropped)
        assert_eq!(kept.widget_as::<Button>(), None);
        assert_eq!(kept.widget_as::<Widget>(), None);
        drop(ui);
        // in a callback of another app, at the same build and place as the Lab's drop: still none
        let mut other = Headless::new(Other {
            foreign: kept,
            read: None,
        })
        .unwrap();
        other.click("probe");
        assert_eq!(other.state().read, Some((false, false)));
    });
}

// The unplaced block makes ONE widget; a drag of a handle not of the build being written panics, naming it
struct Wrong(u8, Cell<Option<Handle<Button>>>);

impl App for Wrong {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Wrong", 200, 100).children(|ui| match self.0 {
            0 => {
                ui.unplaced(|ui| {
                    ui.text("a");
                    ui.text("b");
                });
            }
            _ => {
                // the first build's handle, kept, dragged by the second
                let item = ui.unplaced(|ui| ui.button("i").action(|_| {}).handle());
                let kept = self.1.get().unwrap_or(item);
                self.1.set(Some(item));
                ui.draggable(Some(DragData::widget(kept))).children(|ui| {
                    ui.text("drag");
                });
            }
        });
    }
}

#[test]
fn an_unplaced_block_makes_one_widget_and_a_drag_carries_a_handle_of_its_own_build() {
    testing::run(|| {
        let panics = |w: u8| {
            catch_unwind(AssertUnwindSafe(|| {
                Headless::new(Wrong(w, Cell::new(None))).map(|_| ())
            }))
            .map(|_| String::new())
            .unwrap_or_else(message)
        };
        assert!(
            panics(0).contains("`unplaced`'s block makes one widget: it wrote 2 elements"),
            "{}",
            panics(0)
        );
        // a headless app builds twice before its first act: the second build drags the first's handle
        let p = panics(1);
        assert!(
            p.contains("a drag of a widget carries a handle of the build being written")
                && p.contains("not one of build 1 in build 2"),
            "{p}"
        );
    });
}
