// Two-way binding through the real library, headless (public API only): a widget given a `Binding` edits its field
// at once with no rebuild (a keystroke, a click, a pick, a build's write through its handle); a write through its
// handle to the bound property while the app's code holds the state (an action, a timer, a hook, a post) is refused
// by name, and in the build is the build's value; the field written by an action, a timer or a mailbox's post shows
// in the widget at the next rebuild, once, with no event back (no loop, no second rebuild); the widget's value cell
// is kept across rebuilds (the caret and the edit survive) and dropped with the widget; two widgets on one binding
// share the edit; a build that stops binding the field leaves the widget to its value; a binding of another build or
// in a matrix's cell, and a panic in the lens, are refused by name; two apps one after the other each bind their own.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::widget::{Checkbox, ComboBox, TextInput};
use crymbleui::{App, Binding, Commands, Grid, Handle, Mailbox, Ui};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

// Counts its drops: a lens that captures one drops it with the build's table
struct Dropped(Rc<Cell<u32>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[derive(Default)]
struct Form {
    name: String,
    done: bool,
    pick: i32,
    count: i32,
    // the build places the bound input (else an unbound one, its value the field's)
    unbound: bool,
    // a second input on the name's binding; one on a second binding of the name
    twice: bool,
    bound_twice: bool,
    // the lens panics at its call number n (0: never)
    panic_at: u32,
    lens_calls: Rc<Cell<u32>>,
    // a binding kept from the last build, given again
    stale: Cell<Option<Binding<Form, String>>>,
    use_stale: bool,
    // the name written through the input's handle after the root, in the build
    write_in_build: Option<String>,
    // an unplaced bound input's handle
    unplaced: Cell<Option<Handle<TextInput>>>,
    builds: Cell<u32>,
    made: Rc<Cell<u32>>,
    dropped: Rc<Cell<u32>>,
    log: Vec<String>,
}

impl App for Form {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        let calls = self.lens_calls.clone();
        let at = self.panic_at;
        self.made.set(self.made.get() + 1);
        let guard = Dropped(self.dropped.clone());
        let name = ui.bind(move |s: &mut Form| {
            let _ = &guard;
            calls.set(calls.get() + 1);
            assert!(calls.get() != at, "the name's lens panics");
            &mut s.name
        });
        let done = ui.bind(|s| &mut s.done);
        let pick = ui.bind(|s| &mut s.pick);
        let name = if self.use_stale {
            self.stale.get().unwrap()
        } else {
            name
        };
        self.stale.set(Some(name));
        ui.window("Form", 500, 700).children(|ui| {
            ui.vstack().id("form").children(|ui| {
                ui.text(format!("Hello, {}", self.name)).id("hello");
                if self.unbound {
                    ui.text_input().value(&self.name).id("name");
                } else {
                    let h = ui.text_input().bind(name).id("name").handle();
                    if let Some(v) = &self.write_in_build {
                        h.set_value(v);
                    }
                }
                if self.twice {
                    ui.text_input().bind(name).id("name2");
                }
                if self.bound_twice {
                    let again = ui.bind(|s: &mut Form| &mut s.name);
                    ui.text_input().bind(again).id("name3");
                }
                ui.checkbox("Done", done).id("done");
                ui.combo_box_items(&["a", "b", "c"], pick).id("pick");
                ui.button("Inc").id("inc").action(|s| s.count += 1);
                ui.button("Write").id("write").action(|s| s.name = "written".into());
                // writes through the handles to the bound properties while the action holds the state: refused
                ui.button("Handles").id("handles").action(|s| {
                    s.find::<TextInput>("name").unwrap().set_value("by handle");
                });
                ui.button("HandleDone").id("handle_done").action(|s| {
                    s.find::<Checkbox>("done").unwrap().set_checked(true);
                });
                ui.button("HandlePick").id("handle_pick").action(|s| {
                    s.find::<ComboBox>("pick").unwrap().set_selected_index(2);
                });
                ui.button("Unplaced").id("unplaced").action(|s| {
                    let h = s.unplaced.get().unwrap();
                    assert!(h.set_value("off tree"));
                });
                ui.button("Later")
                    .id("later")
                    .action(|s| s.after(Duration::from_millis(100), |s| s.name = "timer".into()));
                ui.button("Post").id("post").action(|s| {
                    s.spawn(|mb: Mailbox<Form>| mb.post(|s| s.name = "posted".into()));
                });
                // the same writes from a post and from a hook (the window's close asked for)
                ui.button("PostHandle").id("post_handle").action(|s| {
                    s.spawn(|mb: Mailbox<Form>| {
                        mb.post(|s| {
                            s.find::<TextInput>("name").unwrap().set_value("by post");
                        })
                    });
                });
                ui.on_closed(|s| {
                    s.find::<TextInput>("name").unwrap().set_value("by hook");
                });
                ui.button("Log").id("log").action(|s| {
                    let v = s.find::<TextInput>("name").unwrap();
                    let line = format!("{:?} {:?}", v.value(), v.cursor_pos());
                    s.log.push(line);
                });
            });
            let u = ui.unplaced(|ui| ui.text_input().bind(name).handle());
            self.unplaced.set(Some(u));
        });
    }
}

fn message(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

#[test]
fn a_bound_widget_writes_its_field_at_once_and_builds_nothing() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        let b0 = ui.counters().builds;
        ui.type_text("name", "Zed");
        assert_eq!(ui.state().name, "Zed", "each keystroke wrote the field");
        assert_eq!(ui.text("name"), "Zed");
        assert_eq!(
            ui.counters().builds,
            b0,
            "no rebuild: the widget shows the edit already"
        );
        assert_eq!(
            ui.text("hello"),
            "Hello, ",
            "what the build computed waits for the next rebuild"
        );
        ui.click("done");
        assert!(ui.state().done, "a click writes the checkbox's field");
        assert!(ui.checked("done"));
        assert_eq!(ui.counters().builds, b0);
        ui.click("inc");
        assert_eq!(ui.counters().builds, b0 + 1, "one rebuild, the action's");
        assert_eq!(ui.text("hello"), "Hello, Zed");
        assert_eq!(ui.text("name"), "Zed");
    });
}

#[test]
fn the_field_written_by_an_action_a_timer_a_post_or_the_test_shows_after_one_rebuild_with_no_edit_back() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        let b0 = ui.counters().builds;
        ui.click("write");
        assert_eq!(
            (ui.text("name"), ui.counters().builds),
            ("written".into(), b0 + 1),
            "one rebuild, no second"
        );
        ui.click("later");
        ui.advance(Duration::from_millis(150));
        assert_eq!(ui.text("name"), "timer");
        ui.click("post");
        for _ in 0..50 {
            ui.advance(Duration::from_millis(20));
            if ui.state().name == "posted" {
                break;
            }
        }
        ui.advance(Duration::from_millis(20));
        assert_eq!(ui.text("name"), "posted");
        let b1 = ui.counters().builds;
        ui.state_mut().done = true;
        assert!(ui.checked("done"));
        assert_eq!(ui.counters().builds, b1 + 1, "the test's write: one rebuild");
    });
}

// The line between the two: a write through a bound widget's handle is refused while the app's code holds the
// state, and the build's own write is the build's value (it is sent after the root and applied once the build is
// made, when no code of the app holds the state)
#[test]
fn a_builds_write_through_a_bound_widgets_handle_is_the_builds_value_and_writes_its_field() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        ui.state_mut().write_in_build = Some("in build".into());
        assert_eq!(
            ui.state().name,
            "in build",
            "the build's write, sent after its root, comes back as an edit"
        );
        assert_eq!(ui.text("name"), "in build");
        ui.click("inc");
        assert_eq!(ui.text("name"), "in build", "and stays through the next build's write");
    });
}

#[test]
fn a_write_through_a_bound_widgets_handle_is_refused_by_name_in_an_action_a_post_and_a_hook() {
    testing::run(|| {
        let check = |ui: &Headless<Form>, what: &str, m: String, refusal: &str| {
            assert!(
                m.contains(&format!("{refusal} is bound to a field: write the field")),
                "{what}: {m}"
            );
            let s = ui.state();
            assert_eq!(
                (s.name.as_str(), s.done, s.pick),
                ("", false, 0),
                "{what}: no field written"
            );
        };
        for (button, refusal) in [
            ("handles", "TextInput \"name\"'s value"),
            ("handle_done", "Checkbox \"done\"'s checked"),
            ("handle_pick", "ComboBox \"pick\"'s selected_index"),
            ("unplaced", "a TextInput's value"),
        ] {
            let mut ui = Headless::new(Form::default()).unwrap();
            let r = catch_unwind(AssertUnwindSafe(|| ui.click(button)));
            check(&ui, button, message(r.expect_err("refused")), refusal);
        }
        let mut ui = Headless::new(Form::default()).unwrap();
        ui.click("post_handle");
        let r = catch_unwind(AssertUnwindSafe(|| {
            for _ in 0..50 {
                ui.advance(Duration::from_millis(20));
            }
        }));
        check(
            &ui,
            "a post",
            message(r.expect_err("refused")),
            "TextInput \"name\"'s value",
        );
        drop(ui);
        let mut ui = Headless::new(Form::default()).unwrap();
        let r = catch_unwind(AssertUnwindSafe(|| ui.close()));
        check(
            &ui,
            "a hook",
            message(r.expect_err("refused")),
            "TextInput \"name\"'s value",
        );
    });
}

#[test]
fn the_widget_keeps_its_caret_and_edit_across_rebuilds_and_two_widgets_share_one_binding() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        ui.type_text("name", "abcd");
        ui.click("log");
        ui.click("inc");
        ui.click("log");
        let log = ui.state().log.clone();
        assert_eq!(log[0], log[1], "value and caret as before the rebuild");
        ui.state_mut().twice = true;
        ui.type_text("name2", "!");
        assert_eq!(ui.text("name"), "abcd!", "the other widget shows the edit at once");
        assert_eq!(ui.state().name, "abcd!");
    });
}

#[test]
fn two_bindings_to_one_field_are_refused_by_name() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        let r = catch_unwind(AssertUnwindSafe(|| ui.state_mut().bound_twice = true));
        let m = message(r.expect_err("refused"));
        assert!(
            m.contains(
                "two bindings to one field (a String, given to text_input and text_input): bind once and pass the \
                 binding to both"
            ),
            "{m}"
        );
    });
}

#[test]
fn a_build_that_stops_binding_the_field_leaves_the_widget_to_its_value() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        ui.type_text("name", "kept");
        ui.state_mut().unbound = true;
        ui.type_text("name", "?");
        assert_eq!(ui.state().name, "kept", "an unbound input writes nothing");
        assert_eq!(ui.text("name"), "kept?");
        ui.click("done");
        assert!(
            ui.state().done,
            "the checkbox's place is 0 now: the live build's table writes it"
        );
        ui.state_mut().unbound = false;
        assert_eq!(ui.text("name"), "kept", "bound again: the field's value");
    });
}

#[test]
fn the_lenses_of_each_build_drop_with_its_table_no_growth_over_1000_rebuilds() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        for i in 0..1000 {
            ui.state_mut().count = i;
        }
        let (made, dropped) = (ui.state().made.get(), ui.state().dropped.get());
        assert_eq!(made - dropped, 1, "only the live build's lens is kept");
        assert_eq!(ui.text("name"), "");
        drop(ui);
    });
}

#[test]
fn a_binding_of_another_build_panics_by_name() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        let r = catch_unwind(AssertUnwindSafe(|| ui.state_mut().use_stale = true));
        let m = message(r.expect_err("refused"));
        assert!(m.contains("is of another build"), "{m}");
    });
}

#[test]
fn a_panic_in_a_lens_poisons_its_app_only_and_the_next_app_binds_its_own() {
    testing::run(|| {
        let mut ui = Headless::new(Form::default()).unwrap();
        let n = ui.state().lens_calls.get();
        ui.state_mut().count = 1; // rebuild: one read
        assert_eq!(ui.state().lens_calls.get(), n + 1);
        let calls = ui.state().lens_calls.clone();
        ui.state_mut().panic_at = calls.get() + 3; // its rebuild reads (+1); the keystrokes write (+2, +3)
        let r = catch_unwind(AssertUnwindSafe(|| ui.type_text("name", "xyz")));
        assert!(message(r.expect_err("the lens panicked")).contains("the name's lens panics"));
        drop(ui);
        let mut other = Headless::new(Form::default()).unwrap();
        other.type_text("name", "ok");
        assert_eq!(other.state().name, "ok");
    });
}

// A matrix whose cell binds a field: refused by name (crymbleui asks for a cell outside the build)
struct Cells;

impl Grid<Celled> for Cells {
    fn row_count(&self) -> usize {
        1
    }
    fn col_count(&self) -> usize {
        1
    }
    fn cell_paint(&self, _: usize, _: usize, ui: &mut Ui<Celled>) {
        let b = ui.bind(|s| &mut s.name);
        ui.text_input().bind(b);
    }
}

#[derive(Default)]
struct Celled {
    name: String,
    cells: Option<Cells>,
}

impl App for Celled {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Celled", 300, 200).children(|ui| {
            ui.expanded().children(|ui| {
                ui.virtual_matrix(|s| s.cells.as_ref().unwrap()).id("m");
            });
        });
    }
}

#[test]
fn a_binding_in_a_matrix_cell_is_refused_by_name() {
    testing::run(|| {
        let r = catch_unwind(AssertUnwindSafe(|| {
            Headless::new(Celled {
                cells: Some(Cells),
                ..Celled::default()
            })
            .map(|_| ())
        }));
        let m = message(r.expect_err("refused"));
        assert!(m.contains("a binding in a matrix's cell"), "{m}");
    });
}

// Rows with ids, each with a bound input of its own value: the rows move, insert and leave; each row's input keeps its
// edit and caret (the host keeps its cell by the row's id)
#[derive(Default)]
struct Rows {
    rows: Vec<(String, String)>,
    log: Vec<String>,
}

impl App for Rows {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Rows", 400, 300).children(|ui| {
            ui.vstack().id("list").children(|ui| {
                for (i, (k, _)) in self.rows.iter().enumerate() {
                    let v = ui.bind(move |s: &mut Rows| &mut s.rows[i].1);
                    // a key starting with `_`: a row without an id (its input keyed by its place in the list)
                    let row = ui.hstack();
                    let row = if k.starts_with('_') {
                        row
                    } else {
                        row.id(format!("row_{k}"))
                    };
                    row.children(|ui| {
                        ui.text_input().bind(v).id(format!("in_{k}")).width(80.0);
                    });
                }
                ui.button("Log").id("log").action(|s| {
                    let line: Vec<String> = s
                        .rows
                        .iter()
                        .map(|(k, _)| {
                            let h = s.find::<TextInput>(&format!("in_{k}")).unwrap();
                            format!("{k}={}@{}", h.value().unwrap(), h.cursor_pos().unwrap())
                        })
                        .collect();
                    s.log.push(line.join(" "));
                });
            });
        });
    }
}

fn rows(keys: &[&str]) -> Rows {
    Rows {
        rows: keys.iter().map(|k| (k.to_string(), format!("v{k}"))).collect(),
        log: Vec::new(),
    }
}

#[test]
fn keyed_rows_keep_each_rows_edit_and_caret_through_insert_remove_and_reorder() {
    testing::run(|| {
        let mut ui = Headless::new(rows(&["a", "b", "c"])).unwrap();
        ui.type_text("in_b", "12");
        ui.click("log");
        {
            let mut s = ui.state_mut();
            s.rows.reverse();
            s.rows.insert(1, ("z".into(), "vz".into()));
        }
        ui.click("log");
        ui.state_mut().rows.retain(|(k, _)| k != "c");
        ui.click("log");
        let log = ui.state().log.clone();
        assert_eq!(log[0], "a=va@2 b=vb12@4 c=vc@2");
        // the caret of a row not typed into is where its first build put it, the end of its value
        assert_eq!(
            log[1], "c=vc@2 z=vz@2 b=vb12@4 a=va@2",
            "each row's input moved with its row"
        );
        assert_eq!(log[2], "z=vz@2 b=vb12@4 a=va@2");
        ui.type_text("in_b", "!");
        assert_eq!(
            ui.state().rows[1],
            ("b".to_string(), "vb12!".to_string()),
            "the moved row's field"
        );
    });
}

// Keyed rows whose actions write through a bound widget's handle while they hold the state - after removing a row,
// after inserting one, before writing the field - and one that writes the field itself; a timer that writes through
// the handle; an action that writes another property of a bound widget
#[derive(Default)]
struct Keyed {
    rows: Vec<(String, String)>,
    name: String,
}

impl Keyed {
    fn new(keys: &[&str]) -> Self {
        Keyed {
            rows: keys.iter().map(|k| (k.to_string(), format!("v{k}"))).collect(),
            name: String::new(),
        }
    }

    fn row(&mut self, k: &str) -> &mut String {
        &mut self.rows.iter_mut().find(|(key, _)| key == k).unwrap().1
    }
}

impl App for Keyed {
    fn build(&self, ui: &mut Ui<Self>) {
        let name = ui.bind(|s: &mut Keyed| &mut s.name);
        ui.window("Keyed", 400, 400).children(|ui| {
            ui.vstack().id("main").children(|ui| {
                ui.text_input().bind(name).id("name");
                ui.vstack().id("list").children(|ui| {
                    for (i, (k, _)) in self.rows.iter().enumerate() {
                        let v = ui.bind(move |s: &mut Keyed| &mut s.rows[i].1);
                        ui.hstack().id(format!("row_{k}")).children(|ui| {
                            ui.text_input().bind(v).id(format!("in_{k}")).width(80.0);
                        });
                    }
                });
                ui.button("RemoveThenWrite").id("rtw").action(|s| {
                    s.rows.remove(0);
                    s.find::<TextInput>("in_c").unwrap().set_value("X");
                });
                ui.button("InsertThenWrite").id("itw").action(|s| {
                    s.rows.insert(0, ("z".into(), "vz".into()));
                    s.find::<TextInput>("in_b").unwrap().set_value("B!");
                });
                ui.button("HandleThenField").id("htf").action(|s| {
                    s.find::<TextInput>("name").unwrap().set_value("Y");
                    s.name = "X".into();
                });
                ui.button("RemoveThenField").id("rtf").action(|s| {
                    s.rows.remove(0);
                    *s.row("c") = "X".into();
                });
                ui.button("Placeholder").id("ph").action(|s| {
                    let h = s.find::<TextInput>("in_b").unwrap();
                    assert!(h.set_placeholder("type here"));
                    assert!(h.set_enabled(false));
                });
                ui.button("Later").id("later").action(|s| {
                    s.after(Duration::from_millis(100), |s| {
                        s.find::<TextInput>("name").unwrap().set_value("by timer");
                    })
                });
            });
        });
    }
}

// The refusal of a write through a bound widget's handle while the app's code holds the state
fn refused(ui: &mut Headless<Keyed>, target: &str) -> String {
    message(catch_unwind(AssertUnwindSafe(|| ui.click(target))).expect_err("refused by name"))
}

fn values(ui: &Headless<Keyed>) -> Vec<(String, String)> {
    ui.state().rows.clone()
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(k, x)| (k.to_string(), x.to_string())).collect()
}

#[test]
fn a_handle_write_to_a_bound_property_after_a_row_left_is_refused_by_name_not_written_to_another_row() {
    testing::run(|| {
        let mut ui = Headless::new(Keyed::new(&["a", "b", "c", "d"])).unwrap();
        let m = refused(&mut ui, "rtw");
        assert!(
            m.contains("TextInput \"in_c\"'s value is bound to a field: write the field"),
            "{m}"
        );
        // a Crystal app shows [b, c:X, d:vd] (its handle writes row c's Source); here no row got X - row d least
        assert_eq!(values(&ui), pairs(&[("b", "vb"), ("c", "vc"), ("d", "vd")]));
    });
}

#[test]
fn a_handle_write_to_a_bound_property_after_a_row_came_is_refused_by_name() {
    testing::run(|| {
        let mut ui = Headless::new(Keyed::new(&["a", "b", "c"])).unwrap();
        let m = refused(&mut ui, "itw");
        assert!(
            m.contains("TextInput \"in_b\"'s value is bound to a field: write the field"),
            "{m}"
        );
        assert_eq!(
            values(&ui),
            pairs(&[("z", "vz"), ("a", "va"), ("b", "vb"), ("c", "vc")])
        );
    });
}

#[test]
fn a_handle_write_to_a_bound_property_whose_row_index_is_past_the_end_is_refused_by_name_not_an_index_panic() {
    testing::run(|| {
        let mut ui = Headless::new(Keyed::new(&["a", "b", "c"])).unwrap();
        let m = refused(&mut ui, "rtw");
        assert!(
            m.contains("TextInput \"in_c\"'s value is bound to a field: write the field"),
            "{m}"
        );
        assert!(!m.contains("index out of bounds"), "{m}");
    });
}

#[test]
fn a_handle_write_to_a_bound_property_before_the_field_write_is_refused_by_name() {
    testing::run(|| {
        let mut ui = Headless::new(Keyed::new(&["a"])).unwrap();
        let m = refused(&mut ui, "htf");
        assert!(
            m.contains("TextInput \"name\"'s value is bound to a field: write the field"),
            "{m}"
        );
        assert_eq!(
            ui.state().name,
            "",
            "nothing written: the action stopped at the refusal"
        );
    });
}

#[test]
fn a_timers_handle_write_to_a_bound_property_is_refused_by_name() {
    testing::run(|| {
        let mut ui = Headless::new(Keyed::new(&["a"])).unwrap();
        ui.click("later");
        let r = catch_unwind(AssertUnwindSafe(|| ui.advance(Duration::from_millis(150))));
        let m = message(r.expect_err("refused by name"));
        assert!(
            m.contains("TextInput \"name\"'s value is bound to a field: write the field"),
            "{m}"
        );
    });
}

#[test]
fn the_field_written_instead_shows_in_its_own_rows_widget_and_other_properties_take_handle_writes() {
    testing::run(|| {
        let mut ui = Headless::new(Keyed::new(&["a", "b", "c", "d"])).unwrap();
        ui.click("rtf");
        assert_eq!(values(&ui), pairs(&[("b", "vb"), ("c", "X"), ("d", "vd")]));
        assert_eq!(
            (ui.text("in_b"), ui.text("in_c"), ui.text("in_d")),
            ("vb".into(), "X".into(), "vd".into()),
            "what a Crystal app shows"
        );
        ui.click("ph");
        ui.type_text("in_c", "!");
        assert_eq!(
            ui.state().rows[1].1,
            "X!",
            "a bound widget's other properties are its handle's"
        );
    });
}

// Rows behind a RefCell: an action that only reads the state removes the last (no rebuild), so the last input's lens
// indexes past the end at the user's next edit
#[derive(Default)]
struct Shared {
    rows: RefCell<Vec<String>>,
}

impl App for Shared {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Shared", 300, 300).children(|ui| {
            ui.vstack().id("list").children(|ui| {
                for i in 0..self.rows.borrow().len() {
                    let v = ui.bind(move |s: &mut Shared| &mut s.rows.get_mut()[i]);
                    ui.text_input().bind(v).id(format!("in_{i}"));
                }
                ui.button("Pop").id("pop").action(|s| {
                    s.rows.borrow_mut().pop();
                });
            });
        });
    }
}

#[test]
fn a_lens_that_panics_at_a_users_edit_fails_the_app_naming_the_binding() {
    testing::run(|| {
        let mut ui = Headless::new(Shared {
            rows: RefCell::new(vec!["a".into(), "b".into(), "c".into()]),
        })
        .unwrap();
        let b = ui.counters().builds;
        ui.click("pop");
        assert_eq!(ui.counters().builds, b, "the action read the state: no rebuild");
        let r = catch_unwind(AssertUnwindSafe(|| ui.type_text("in_2", "x")));
        let m = message(r.expect_err("the lens panicked"));
        assert!(m.contains("text_input's binding to a String"), "{m}");
        assert!(m.contains("index out of bounds"), "{m}");
        let again = catch_unwind(AssertUnwindSafe(|| ui.type_text("in_0", "x")));
        assert!(again.is_err(), "the app failed: every further act is refused");
    });
}

// Inputs with ids of their own right in the list (no row container with an id)
#[derive(Default)]
struct Flat {
    rows: Vec<(String, String)>,
    log: Vec<String>,
}

impl App for Flat {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Flat", 300, 300).children(|ui| {
            ui.vstack().id("list").children(|ui| {
                for (i, (k, _)) in self.rows.iter().enumerate() {
                    let v = ui.bind(move |s: &mut Flat| &mut s.rows[i].1);
                    ui.text_input().bind(v).id(format!("in_{k}"));
                }
                ui.button("Log").id("log").action(|s| {
                    let h = s.find::<TextInput>("in_a").unwrap();
                    let line = format!("{}@{}", h.value().unwrap(), h.cursor_pos().unwrap());
                    s.log.push(line);
                });
            });
        });
    }
}

#[test]
fn inputs_with_ids_of_their_own_keep_their_edit_and_caret_through_reorders() {
    testing::run(|| {
        let mut ui = Headless::new(Flat {
            rows: ["a", "b", "c"]
                .iter()
                .map(|k| (k.to_string(), format!("v{k}")))
                .collect(),
            log: Vec::new(),
        })
        .unwrap();
        ui.type_text("in_a", "1");
        ui.click("log");
        for _ in 0..3 {
            ui.state_mut().rows.reverse();
        }
        ui.click("log");
        ui.type_text("in_a", "2");
        let s = ui.state();
        assert_eq!(s.log, ["va1@3", "va1@3"]);
        assert_eq!(s.rows[2], ("a".to_string(), "va12".to_string()));
    });
}

// crymbleui warns when a bound widget's Source changes on two rebuilds in a row ("pass a STABLE Source"): advice for a
// Crystal app, which a Rust app cannot follow - the host keys the Sources. This file's tests, run again in a child
// process, must make it warn nowhere
#[test]
fn no_test_here_makes_crymbleui_warn_that_a_bound_widgets_source_changed() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--test-threads=1", "--skip", "no_test_here_makes_crymbleui_warn"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the tests failed in the child: {stderr}");
    let warned: Vec<&str> = stderr.lines().filter(|l| l.contains("WARNING: bind:")).collect();
    assert!(warned.is_empty(), "{warned:#?}");
}

#[test]
fn duplicate_keys_and_rows_without_ids_beside_keyed_ones_show_and_edit_their_own_rows() {
    testing::run(|| {
        let mut ui = Headless::new(rows(&["a", "_u", "c"])).unwrap();
        ui.type_text("in__u", "1");
        // an id-less row inserted before it: crymbleui pairs id-less rows by place, and so does the host's key (its
        // ordinal under the list): the edit state stays at the place, the value is each row's own
        ui.state_mut().rows.insert(0, ("_w".into(), "vw".into()));
        assert_eq!(ui.text("in__w"), "vw");
        assert_eq!(ui.text("in__u"), "v_u1");
        ui.type_text("in__u", "2");
        assert_eq!(ui.state().rows[2].1, "v_u12");
        // a key given twice: crymbleui warns and pairs them in order; each input still edits its own row
        ui.state_mut().rows.push(("c".into(), "vc2".into()));
        ui.type_text("in_c#2", "!");
        let s = ui.state();
        assert_eq!((s.rows[3].1.as_str(), s.rows[4].1.as_str()), ("vc", "vc2!"));
    });
}
