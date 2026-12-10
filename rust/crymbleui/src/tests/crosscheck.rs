// The Rust half of the cross-check (tools/crosscheck.sh; the Crystal half is host/spec/crosscheck/): each case's
// builds, through the generated API and the runtime core, written to `$CRYMBLEUI_CROSSCHECK_DIR/<case>.steps` with the
// events Rust expects the host to fire between them. One step a line: `build <hex>` (a build's stream) or
// `event <slot> <hex>` (a slot and its payload, run on the state; Rust rebuilds after each, as it answers 1). The host
// replays every build into crymbleui, compares pixels and drawn text with a twin written in the Crystal DSL, plays
// the same acts on both, and checks that the events crymbleui fires are these, byte for byte.
//
// Between them the cases use every wire kind and every case of the overload rule the dump has: the todo app (children
// nesting, actions in a loop, `checkbox` with a bool, `text_input` with `.action`, a nilable `max_height`, its gauge a
// custom widget with `.action`, answered on the host side by a Crystal gauge); `kinds` (enums, nilables given and absent, a value struct, `combo_box` items as an array, a
// `split`'s ratios, a `combo_box`'s colours); `variants` (`text_input` with `.on_event`, `checkbox` with a
// `CheckState`, `menu_item` without a block); `picks` (a multi-select `combo_box` with its set, a drag of an app's
// own type onto a drop zone, its `on_drop` payload); `images` (an `ImageSource` with its bytes, an image by its path);
// `handles` (a build's handles and the writes through them, in
// place and after the element below); `calls` (`every`, `Timer::cancel`, `local_time` as the generated code writes
// them); `tree` (the live-tree read: `root()`, `find_all` through a build's handle); `closes` (statements: the window's
// and a panel's `on_closed`, their hooks fired and told left; a function argument, `summary:`, answered: `answer <slot>
// <args> <answer>` lines after a build); `composites` (a composite of each composable builder but `decorated`, whose
// paint needs Rust: the tutorial-21 port shows it - named by its type, rebuilt with the state); `widgets` (an
// unplaced element and a drag of its handle, each build's own: builds one after the other, then the drop's payload);
// `themes` (`Theme::set` and `Theme::current` as the generated code writes them, `background <hex>`: the background an
// app answers); `binds` (bindings: a bound input, checkbox and combo box, their edits fired at `BOUND | place` with
// no rebuild, the build's values after its root).

use crate::app::Runtime;
use crate::boundary::fake;
use crate::todo::Todo;
use crate::{App, CheckState, Color, Commands, Drag, DragData, ScrollDirection, TextAlign, TextInputEvent, Ui, Wire};
use std::collections::BTreeSet;
use std::fmt::Write as _;

// An app's builds around its acts: each act is the events crymbleui is expected to fire (a wheel fires none)
fn steps<A: App>(app: A, acts: &[Vec<(u32, Vec<u8>)>]) -> String {
    let rt = Runtime::new(app);
    let mut out = String::new();
    let build = |out: &mut String| {
        assert_eq!(fake::build(&rt), 0, "a build of the cross-check fails in Rust");
        let hex: String = rt.output().iter().map(|b| format!("{b:02x}")).collect();
        writeln!(out, "build {hex}").unwrap();
    };
    build(&mut out);
    for act in acts {
        for (slot, payload) in act {
            // a bound edit writes its field and rebuilds nothing (answers 0); an action rebuilds
            let bound = slot & crate::binding::BOUND_MASK == crate::binding::BOUND;
            assert_eq!(fake::event(&rt, *slot, payload), i32::from(!bound), "slot {slot}");
            let hex: String = payload.iter().map(|b| format!("{b:02x}")).collect();
            writeln!(out, "event {slot} {hex}").unwrap();
            if !bound {
                build(&mut out);
            }
        }
    }
    out
}

fn click(slot: u32) -> Vec<(u32, Vec<u8>)> {
    vec![(slot, Vec::new())]
}

fn bytes(f: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut o = Vec::new();
    f(&mut o);
    o
}

// A text input's `.action` payload after each typed character
fn typed(slot: u32, text: &str) -> Vec<(u32, Vec<u8>)> {
    (1..=text.len())
        .map(|n| (slot, bytes(|o| text[..n].to_string().put(o))))
        .collect()
}

// `.on_event`'s payload: the text and the event
fn event(slot: u32, text: &str, e: TextInputEvent) -> (u32, Vec<u8>) {
    (
        slot,
        bytes(|o| {
            text.to_string().put(o);
            e.put(o)
        }),
    )
}

// Bindings: an input, a checkbox and a combo box bound to the state's fields, a text the build computes from them,
// shown again by an action
#[derive(Default)]
pub(crate) struct Binds {
    name: String,
    on: bool,
    pick: i32,
    shows: i32,
}

impl App for Binds {
    fn build(&self, ui: &mut Ui<Self>) {
        let name = ui.bind(|s| &mut s.name);
        ui.window("Binds", 320, 220).children(|ui| {
            ui.vstack().id("main").spacing(4).padding(4).children(|ui| {
                ui.text_input().bind(name).id("entry").placeholder("type");
                let on = ui.bind(|s| &mut s.on);
                ui.checkbox("On", on).id("on");
                let pick = ui.bind(|s| &mut s.pick);
                ui.combo_box_items(&["x", "y", "z"], pick).id("pick").width(100);
                ui.text(format!("{} {} {} {}", self.name, self.on, self.pick, self.shows))
                    .id("shown");
                ui.button("Show").id("show").action(|s| s.shows += 1);
            });
        });
    }
}

#[derive(Default)]
pub(crate) struct Kinds {
    clicks: i32,
    fruit: i32,
}

impl App for Kinds {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Kinds", 320, 260).children(|ui| {
            ui.vstack()
                .id("main")
                .spacing(4)
                .padding(6)
                .background_color(Color::new(240, 236, 220))
                .children(|ui| {
                    ui.text("given")
                        .id("given")
                        .color(Color::new(200, 30, 30))
                        .background_color(Color::new(250, 250, 160))
                        .font_scale(1);
                    ui.text("absent").id("absent");
                    ui.hstack().spacing(3).children(|ui| {
                        ui.button("Left")
                            .id("left")
                            .text_align(TextAlign::Left)
                            .padding(4)
                            .background_color(Color::new(180, 200, 255))
                            .action(|s| s.clicks += 1);
                        ui.text(format!("clicks {}", self.clicks)).id("clicks");
                    });
                    ui.combo_box()
                        .id("fruit")
                        .items(&["Apple", "Banana", "Cherry"])
                        .selected(self.fruit)
                        .width(140)
                        .text_background_colors(&[Color::new(255, 220, 220), Color::WHITE, Color::new(220, 255, 220)])
                        .action(|s, i, _| s.fruit = i);
                    ui.scroll_view()
                        .id("strip")
                        .direction(ScrollDirection::Horizontal)
                        .max_width(200)
                        .children(|ui| {
                            ui.hstack().children(|ui| {
                                for i in 0..8 {
                                    ui.text(format!("cell {i}"));
                                }
                            });
                        });
                    ui.split().id("split").ratios(&[0.3, 0.7]).children(|ui| {
                        ui.text("one");
                        ui.text("two");
                    });
                });
        });
    }
}

#[derive(Default)]
pub(crate) struct Variants {
    entry: String,
    log: Vec<String>,
    tri: Option<bool>,
    flag: bool,
}

impl App for Variants {
    fn build(&self, ui: &mut Ui<Self>) {
        let state = match self.tri {
            None => CheckState::Indeterminate,
            Some(true) => CheckState::Checked,
            Some(false) => CheckState::Unchecked,
        };
        ui.window("Variants", 320, 220).children(|ui| {
            ui.vstack().spacing(4).padding(4).children(|ui| {
                ui.text_input()
                    .id("entry")
                    .value(&self.entry)
                    .placeholder("type")
                    .on_event(|s, v, e| {
                        s.log.push(format!("{v}:{e:?}"));
                        s.entry = v;
                    });
                ui.text(self.log.join(" ")).id("log");
                ui.checkbox("Tri", state).id("tri").action(|s| {
                    s.tri = match s.tri {
                        None => Some(true),
                        Some(true) => Some(false),
                        Some(false) => None,
                    }
                });
                ui.checkbox("Flag", self.flag).id("flag").action(|s| s.flag = !s.flag);
                ui.menu_item("plain item").id("item").shortcut("Ctrl+K");
            });
        });
    }
}

crate::data! {
    // A drag type of the app's own: its type "f", its ghost showing "x", its data one string
    pub(crate) struct Note { pub(crate) body: String }
}

impl Drag for Note {
    const DATA_TYPE: &'static str = "f";
    fn display_text(&self) -> Option<&str> {
        Some("x")
    }
}

#[derive(Default)]
pub(crate) struct Picks {
    picked: BTreeSet<i32>,
    dropped: String,
}

impl App for Picks {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Picks", 320, 240).children(|ui| {
            ui.vstack().spacing(4).padding(4).children(|ui| {
                ui.combo_box_items(&["a", "b", "c"], &self.picked)
                    .id("multi")
                    .width(140)
                    .action(|s, v| s.picked = v);
                ui.text(format!("picked {:?}", self.picked)).id("picked");
                ui.hstack().spacing(8).children(|ui| {
                    ui.draggable(Some(DragData::new(Note { body: "hi".into() })))
                        .id("file")
                        .children(|ui| {
                            ui.text("file");
                        });
                    ui.drop_zone(&["f"])
                        .id("zone")
                        .on_drop(|s, d, p| {
                            let body = d.get::<Note>().map(|n| n.body).unwrap_or_default();
                            s.dropped = format!(
                                "{} {} {} at {},{}",
                                d.data_type(),
                                d.display_text().unwrap_or(""),
                                body,
                                p.x as i32,
                                p.y as i32
                            )
                        })
                        .children(|ui| {
                            ui.text("zone");
                        });
                });
                ui.text(&self.dropped).id("dropped");
            });
        });
    }
}

// Handles: rust/ports/src/handles.rs without its Paint button (`find` asks the library, which this half runs without):
// a handle written right after its element, one written after the element below it
#[derive(Default)]
pub(crate) struct Handles {
    clicks: i32,
}

impl App for Handles {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Handles", 320, 220).children(|ui| {
            ui.vstack().id("main").spacing(6).padding(8.0).children(|ui| {
                let off = ui.button("Disabled").id("off").action(|_| {}).handle();
                off.set_enabled(false);
                let tinted = ui.button("Tinted").id("tinted").action(|_| {}).handle();
                ui.text(format!("Clicks: {}", self.clicks)).id("count");
                tinted.set_background_color(Some(Color::new(255, 165, 0)));
                ui.button("Count").id("count_button").action(|s| s.clicks += 1);
            });
        });
    }
}

// Images: one by its source (a key and the bytes the program carries), one by its path; a click makes the first larger
#[derive(Default)]
pub(crate) struct Images {
    big: bool,
}

const LOGO: &[u8] = include_bytes!("../../../ports/src/assets/tutorials/crystal_logo.png");

impl App for Images {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Images", 240, 160).children(|ui| {
            ui.hstack().spacing(6).padding(6).children(|ui| {
                ui.image(crate::ImageSource::new("logo.png", Some(LOGO)))
                    .id("logo")
                    .width(if self.big { 64.0 } else { 32.0 })
                    .height(32.0)
                    .tint(Color {
                        r: 255,
                        g: 100,
                        b: 100,
                        a: 128,
                    });
                ui.image("by/path.png").id("path").width(16.0).height(16.0);
                ui.button("Grow").id("grow").action(|s| s.big = !s.big);
            });
        });
    }
}

// Composites: one of each composable builder (decorated aside), each named by its type; a click retitles the card
#[derive(Default)]
pub(crate) struct Composed {
    clicks: i32,
}

crate::data! {
    struct Card { title: String = String::new() }
}

impl crate::Composite for Card {
    fn build<S: 'static>(self, at: crate::Slot<S>) -> crate::Placed {
        at.vstack()
            .spacing(5)
            .padding(10)
            .background_color(Color::new(60, 60, 80))
            .children(|ui| {
                ui.text(&self.title).font_scale(1).color(Color::new(255, 220, 100));
            })
    }
}

crate::data! {
    struct Row { n: i32 = 0 }
}

impl crate::Composite for Row {
    fn build<S: 'static>(self, at: crate::Slot<S>) -> crate::Placed {
        at.hstack().spacing(4).children(|ui| {
            for i in 0..self.n {
                ui.text(format!("r{i}"));
            }
        })
    }
}

crate::data! {
    struct Flowing { n: i32 = 0 }
}

impl crate::Composite for Flowing {
    fn build<S: 'static>(self, at: crate::Slot<S>) -> crate::Placed {
        at.flow().hspacing(6).children(|ui| {
            for i in 0..self.n {
                ui.text(format!("f{i}"));
            }
        })
    }
}

crate::data! {
    struct Tabbed { active: i32 = 0 }
}

impl crate::Composite for Tabbed {
    fn build<S: 'static>(self, at: crate::Slot<S>) -> crate::Placed {
        at.tabs().active(self.active).children(|ui| {
            ui.tab("one").children(|ui| {
                ui.text("page one");
            });
            ui.tab("two").children(|ui| {
                ui.text("page two");
            });
        })
    }
}

impl App for Composed {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Composed", 320, 240).children(|ui| {
            ui.vstack().spacing(6).padding(6).children(|ui| {
                ui.compose(Card {
                    title: format!("Card {}", self.clicks),
                });
                ui.compose(Row { n: self.clicks + 1 });
                ui.compose(Flowing { n: 3 });
                ui.compose(Tabbed { active: 1 });
                ui.button("Retitle").id("retitle").action(|s| s.clicks += 1);
            });
        });
    }
}

// A set's payload as crymbleui writes it: its members in its insertion order
fn set_payload(members: &[i32]) -> Vec<u8> {
    bytes(|o| members.to_vec().put(o))
}

#[test]
#[ignore = "writes the cross-check's builds: run by tools/crosscheck.sh"]
fn write_the_crosscheck_builds() {
    let dir = std::env::var("CRYMBLEUI_CROSSCHECK_DIR").expect("tools/crosscheck.sh sets CRYMBLEUI_CROSSCHECK_DIR");
    // the todo app: Inc 0, Show done 1, the name 2, then each visible row's x (a 3, c 4, d 5, f 6; all six with
    // done shown: a 3, b 4, ..; after b goes: a 3, c 4, ..), the gauge after the rows (with a gone: c 3 .. f 6, the
    // gauge 7)
    let todo = steps(
        Todo::default(),
        &[
            click(0),
            click(0),
            typed(2, "Ann"),
            click(1),
            click(4),
            vec![],
            click(3),
            click(7),
        ],
    );
    let kinds = steps(Kinds::default(), &[click(0), click(0), vec![]]);
    let variants = steps(
        Variants::default(),
        &[
            vec![
                event(0, "a", TextInputEvent::Change),
                event(0, "ab", TextInputEvent::Change),
            ],
            vec![event(0, "ab", TextInputEvent::Submit)],
            // the click on `tri` takes the keyboard from the entry: its Blur, then tri's action
            vec![event(0, "ab", TextInputEvent::Blur), (1, Vec::new())],
            click(1),
            click(2),
        ],
    );
    // the list opened (no event), its highlight on a; a typed space toggles the highlighted row: a, {0}; Down, a space:
    // b, {0, 1}; Up, a space: a off, {1}; a space: a on again, {1, 0} in crymbleui's order (its insertion order); then
    // Escape closes the list, and the note is dropped on the zone at its centre
    let drop = bytes(|o| {
        DragData::new(Note { body: "hi".into() }).put(o);
        crate::Vec2::new(DROP_X, DROP_Y).put(o)
    });
    let picks = steps(
        Picks::default(),
        &[
            vec![],
            vec![(0, set_payload(&[0]))],
            vec![(0, set_payload(&[0, 1]))],
            vec![(0, set_payload(&[1]))],
            vec![(0, set_payload(&[1, 0]))],
            vec![(1, drop)],
        ],
    );
    // the actions: "Disabled" 0, "Tinted" 1, "Count" 2
    let handles = steps(Handles::default(), &[click(2), click(2)]);
    let images = steps(Images::default(), &[click(0), click(0)]);
    let composites = steps(Composed::default(), &[click(0), click(0)]);
    // the bindings: the input 0, the checkbox 1 (their edits at BOUND | place, no rebuild); Show the action 0
    let bound = |place: u32, f: &dyn Fn(&mut Vec<u8>)| (crate::binding::BOUND | place, bytes(f));
    let binds = steps(
        Binds::default(),
        &[
            vec![
                bound(0, &|o| "a".to_string().put(o)),
                bound(0, &|o| "ab".to_string().put(o)),
            ],
            vec![bound(1, &|o| true.put(o))],
            click(0),
        ],
    );
    for (name, text) in [
        ("binds", binds),
        ("composites", composites),
        ("handles", handles),
        ("images", images),
        ("todo", todo),
        ("kinds", kinds),
        ("variants", variants),
        ("picks", picks),
        ("calls", calls()),
        ("tree", tree()),
        ("closes", closes()),
        ("widgets", widgets()),
        ("themes", themes()),
        ("hover", hover()),
        ("grids", grids()),
        ("defaults", defaults()),
    ] {
        let path = format!("{dir}/{name}.steps");
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
}

// `closes`: the window's `on_closed` and a panel's beside a multi-select combo_box with a `summary:`
#[derive(Default)]
pub(crate) struct Closes {
    closes: i32,
    panel_closes: i32,
    picked: BTreeSet<i32>,
}

impl App for Closes {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Closes", 320, 240).children(|ui| {
            ui.on_closed(|s| s.closes += 1);
            ui.vstack().spacing(4).padding(4).children(|ui| {
                ui.text(format!("closes {} panel {}", self.closes, self.panel_closes))
                    .id("count");
                ui.combo_box_items(&["a", "b", "c"], &self.picked)
                    .id("multi")
                    .width(140)
                    .summary(|set| format!("{} picked", set.len()))
                    .action(|s, v| s.picked = v);
            });
            ui.window_panel("Tools", 10.0, 120.0, 200.0, 100.0)
                .id("tools")
                .children(|ui| {
                    ui.on_closed(|s| s.panel_closes += 1);
                    ui.text("t");
                });
        });
    }
}

// Its builds, each with the answer of its summary to its own selection (slot 0: the build's one function), around the
// acts: the panel's close fires build 1's panel hook (0xC000_0001; the window's is 0xC000_0000), and the build after it
// tells both of build 1's left - the window's replaced, the panel's with its build - in one HOOKS_LEFT, which Rust
// answers with no rebuild; the window's close then fires build 2's window hook (0xC000_0002), and build 3 tells build
// 2's two left (the freed slots 1 and 0 are build 3's)
fn closes() -> String {
    use crate::app::{HOOK, HOOKS_LEFT};
    let rt = Runtime::new(Closes {
        picked: BTreeSet::from([0, 2]),
        ..Closes::default()
    });
    let mut out = String::new();
    let hex = |b: &[u8]| -> String { b.iter().map(|b| format!("{b:02x}")).collect() };
    let build = |out: &mut String| {
        assert_eq!(fake::build(&rt), 0, "a build of the cross-check fails in Rust");
        writeln!(out, "build {}", hex(&rt.output())).unwrap();
        let args = set_payload(&rt.state().picked.iter().copied().collect::<Vec<_>>());
        let (rc, answer) = fake::answer(&rt, 0, &args);
        assert_eq!(rc, 0);
        writeln!(out, "answer 0 {} {}", hex(&args), hex(&answer)).unwrap();
    };
    build(&mut out);
    for (fired, left) in [(HOOK | 1, [HOOK, HOOK | 1]), (HOOK | 2, [HOOK | 2, HOOK | 3])] {
        assert_eq!(fake::event(&rt, fired, &[]), 1);
        writeln!(out, "event {fired} ").unwrap();
        build(&mut out);
        let payload = bytes(|o| {
            o.extend(2u32.to_le_bytes());
            left.iter().for_each(|s| o.extend(s.to_le_bytes()));
        });
        assert_eq!(fake::event(&rt, HOOKS_LEFT, &payload), 0);
        writeln!(out, "event {HOOKS_LEFT} {}", hex(&payload)).unwrap();
    }
    assert_eq!(rt.timers().hooks(), 2, "build 3's two kept, every other freed");
    out
}

// `calls`: an app's build, then the calls its actions make as the generated code writes them - `every` (its block's
// slot inside), `Timer::cancel` of the first timer the library answers in a process (handle 1), `local_time` - each `call <op> <hex>` (the
// fake table records a call, then refuses it: each from an app of its own, which the refusal poisons). The host
// replays them in a session of that build: every's answer, its block fired by an advance, the cancel, the time
#[derive(Default)]
struct Calls {
    n: i32,
    now: String,
}

impl App for Calls {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Calls", 200, 80).children(|ui| {
            ui.text(format!("{} {}", self.n, self.now));
            ui.button("every").action(|s| {
                s.every(std::time::Duration::from_millis(400), |s| s.n += 1);
            });
            ui.button("cancel").action(|_| {
                // the first timer the library answers in a process: handle 1 (the host's own numbering)
                let space = crate::app::CURRENT.with(|c| c.borrow().clone()).unwrap();
                crate::Timer::new(1, crate::app::PERSISTENT, &space).cancel()
            });
            ui.button("time").action(|s| s.now = crate::local_time("%H:%M:%S"));
        });
    }
}

fn calls() -> String {
    let mut out = String::new();
    for slot in 0..3 {
        let rt = Runtime::new(Calls::default());
        assert_eq!(fake::build(&rt), 0);
        if slot == 0 {
            let hex: String = rt.output().iter().map(|b| format!("{b:02x}")).collect();
            writeln!(out, "build {hex}").unwrap();
        }
        crate::boundary::fake::LAST_CALL.with(|c| c.borrow_mut().take());
        assert_eq!(fake::event(&rt, slot, &[]), -1, "the fake table refuses the call");
        let (op, args) = crate::boundary::fake::LAST_CALL
            .with(|c| c.borrow_mut().take())
            .expect("a call");
        let hex: String = args.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(out, "call {op} {hex}").unwrap();
    }
    out
}

// `tree`: an app's build, then the live-tree read's calls as the crate writes them - `root()` from an action, then
// `find_all::<Text>()` through the handle of the build's first text (build 1, place 0), from an action - each `call <op>
// <hex>` (the fake table records a call, then refuses it: each from an app of its own). The host replays them in that
// build: the root answered, the text's widgets of class Text (itself)
#[derive(Default)]
struct Tree {
    first: std::cell::Cell<Option<crate::Handle<crate::widget::Text>>>,
}

impl App for Tree {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tree", 200, 80).children(|ui| {
            self.first.set(Some(ui.text("a").handle()));
            ui.text("b");
            ui.button("root").action(|s| {
                s.root();
            });
            ui.button("texts").action(|s| {
                s.first.get().unwrap().find_all::<crate::widget::Text>();
            });
        });
    }
}

fn tree() -> String {
    let mut out = String::new();
    for slot in 0..2 {
        let rt = Runtime::new(Tree::default());
        assert_eq!(fake::build(&rt), 0);
        if slot == 0 {
            let hex: String = rt.output().iter().map(|b| format!("{b:02x}")).collect();
            writeln!(out, "build {hex}").unwrap();
        }
        crate::boundary::fake::LAST_CALL.with(|c| c.borrow_mut().take());
        assert_eq!(fake::event(&rt, slot, &[]), -1, "the fake table refuses the call");
        let (op, args) = crate::boundary::fake::LAST_CALL
            .with(|c| c.borrow_mut().take())
            .expect("a call");
        let hex: String = args.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(out, "call {op} {hex}").unwrap();
    }
    out
}

// `widgets`: an unplaced button dragged by its handle (tutorial-19's widget item). Each build carries its own
// generation in the drag, so the steps are four builds one after the other (the host takes one a build) and no event:
// the host's half plays the drop and reads its payload against its own table
#[derive(Default)]
pub(crate) struct Widgets {
    dropped: String,
}

impl App for Widgets {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Widgets", 240, 160).children(|ui| {
            ui.vstack().spacing(4).padding(4).children(|ui| {
                let item = ui.unplaced(|ui| ui.button("Item").action(|_| {}).handle());
                ui.draggable(Some(DragData::widget(item))).id("src").children(|ui| {
                    ui.text("Widget");
                });
                ui.drop_zone(&["widget"])
                    .id("zone")
                    .on_drop(|s, d, _| s.dropped = d.display_text().unwrap_or("").to_string())
                    .children(|ui| {
                        ui.text("Drop here");
                    });
                ui.text(&self.dropped).id("dropped");
            });
        });
    }
}

fn widgets() -> String {
    let rt = Runtime::new(Widgets::default());
    let mut out = String::new();
    for _ in 0..4 {
        assert_eq!(fake::build(&rt), 0, "a build of the cross-check fails in Rust");
        let hex: String = rt.output().iter().map(|b| format!("{b:02x}")).collect();
        writeln!(out, "build {hex}").unwrap();
    }
    out
}

// Where crymbleui drops on the zone: its centre (the testing Driver's drag), in the window (read off crymbleui's
// layout: the cross-check fails naming the payload when it moves)
const DROP_X: f64 = 70.40234375;
const DROP_Y: f64 = 65.0;

// `themes`: an app's build, then `Theme::set(ThemeName::Dark)` and `Theme::current()` as the generated code writes
// them (each from an action of an app of its own: the fake table records the call, then refuses it), then `background
// <hex>`: what the app answers at the answer callback's background slot (Color(0, 40, 0))
#[derive(Default)]
struct Themes;

impl App for Themes {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Themes", 200, 80).children(|ui| {
            ui.button("dark").action(|_| crate::Theme::set(crate::ThemeName::Dark));
            ui.button("read").action(|_| {
                crate::Theme::current();
            });
        });
    }

    fn app_background_color(&self) -> Option<Color> {
        Some(Color::new(0, 40, 0))
    }
}

fn themes() -> String {
    let hex = |b: &[u8]| -> String { b.iter().map(|b| format!("{b:02x}")).collect() };
    let mut out = String::new();
    for slot in 0..2 {
        let rt = Runtime::new(Themes);
        assert_eq!(fake::build(&rt), 0);
        if slot == 0 {
            writeln!(out, "build {}", hex(&rt.output())).unwrap();
        }
        crate::boundary::fake::LAST_CALL.with(|c| c.borrow_mut().take());
        assert_eq!(fake::event(&rt, slot, &[]), -1, "the fake table refuses the call");
        let (op, args) = crate::boundary::fake::LAST_CALL
            .with(|c| c.borrow_mut().take())
            .expect("a call");
        writeln!(out, "call {op} {}", hex(&args)).unwrap();
    }
    let rt = Runtime::new(Themes);
    let (rc, answer) = fake::answer(&rt, crate::app::BACKGROUND, &[]);
    assert_eq!(rc, 0);
    writeln!(out, "background {}", hex(&answer)).unwrap();
    out
}

// `hover`: two buttons with user data (A at place 0; B, given it twice, at place 2, after a text's `.handle()` at 1) and
// the app's `on_hover_change`, whose hook asks `hovered_widget()` - the build, the places Rust took, the hook's slot,
// the call it makes (no arguments). The host plays a hover onto each button: its hook fires, and the call answers the
// place Rust took for it
#[derive(Default)]
struct Hover {
    places: std::cell::RefCell<Vec<u32>>,
}

impl App for Hover {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Hover", 300, 200).children(|ui| {
            let a = ui.button("A").id("a").user_data(&[("k", "a")]).action(|_| {}).handle();
            let t = ui.text("t").handle();
            let b = ui
                .button("B")
                .id("b")
                .user_data(&[("k", "b")])
                .user_data(&[("k", "b2")])
                .action(|_| {})
                .handle();
            self.places.replace(vec![a.index, t.index, b.index]);
            ui.on_hover_change(|s| {
                s.hovered_widget();
            });
        });
    }
}

fn hover() -> String {
    let rt = Runtime::new(Hover::default());
    assert_eq!(fake::build(&rt), 0);
    let hex = |b: &[u8]| -> String { b.iter().map(|b| format!("{b:02x}")).collect() };
    let mut out = format!("build {}\n", hex(&rt.output()));
    let places: Vec<String> = rt.state().places.borrow().iter().map(u32::to_string).collect();
    writeln!(out, "places {}", places.join(" ")).unwrap();
    crate::boundary::fake::LAST_CALL.with(|c| c.borrow_mut().take());
    assert_eq!(
        fake::event(&rt, crate::app::HOOK, &[]),
        -1,
        "the fake table refuses the call"
    );
    writeln!(out, "hook {}", crate::app::HOOK).unwrap();
    let (op, args) = crate::boundary::fake::LAST_CALL
        .with(|c| c.borrow_mut().take())
        .expect("a call");
    writeln!(out, "call {op} {}", hex(&args)).unwrap();
    out
}

// `grids`: a matrix's build, then what its grid answers as the host asks it - `structure <answer>`, `spans <question>
// <answer>` (the first tile, 16 x 3 cells from (0, 0)), `adapter <question> <answer>` (cell_get_name of (3, 1), answered;
// of (4, 1), its default; cell_assign of (4, 1) "ab") - then `call <op> <hex>`: the announcement `invalidate_cell(5,
// 1)` through the matrix's handle (build 1, place 1), from an action. The host replays the build, asks its own questions
// (each must be one Rust answered) and makes the announcement in that build
#[derive(Default)]
struct Grids {
    matrix: std::cell::Cell<Option<crate::Handle<crate::widget::VirtualMatrix>>>,
    grid: Ledger,
}

#[derive(Default)]
struct Ledger;

impl crate::Grid<Grids> for Ledger {
    fn row_count(&self) -> usize {
        40
    }
    fn col_count(&self) -> usize {
        3
    }
    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Grids>) {
        ui.text(format!("{row}.{col}"));
    }
    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if row == 3 && col <= 1 {
            ((3, 0), (3, 1))
        } else {
            ((row, col), (row, col))
        }
    }
    fn cell_get_name(&self, row: usize, col: usize) -> String {
        if row != 3 {
            return crate::grid::default::<(), _>(crate::GRID_DEF_CELL_GET_NAME, String::new); // handed on to another type's default
        }
        format!("R{row}C{col}")
    }
    fn cell_assign(&self, row: usize, col: usize, value: &str) -> (usize, usize) {
        (row + value.len(), col)
    }
    // the per-frame four: a highlight on every cell, its alpha 10 x row + col
    fn start_frame(&self) {}
    fn cell_read(&self, row: usize, col: usize) -> String {
        format!("{row}.{col}")
    }
    fn has_active_highlights(&self) -> bool {
        true
    }
    fn cell_highlight_alpha(&self, row: usize, col: usize) -> u8 {
        u8::try_from(10 * row + col).unwrap_or(255)
    }
}

impl App for Grids {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Grids", 300, 300).children(|ui| {
            ui.button("announce").action(|s| {
                s.matrix.get().unwrap().invalidate_cell(5, 1);
            });
            self.matrix
                .set(Some(ui.virtual_matrix(|s: &Grids| &s.grid).id("grid").handle()));
        });
    }
}

// `defaults`: what each adapter def a grid does not write answers when the app's code calls it - crymbleui's default
// for it, generated - for a sample of cells of a 10 x 6 grid: a line a call, `<def> <arguments> <value>` (each in hex, as
// it crosses), compared with crymbleui's own default on a Crystal adapter of the same counts
struct Sample;

impl crate::Grid<Grids> for Sample {
    fn row_count(&self) -> usize {
        10
    }
    fn col_count(&self) -> usize {
        6
    }
    fn cell_paint(&self, _: usize, _: usize, _: &mut Ui<Grids>) {}
}

fn defaults() -> String {
    use crate::grid::Cross;
    fn put<T: Cross>(v: T) -> Vec<u8> {
        let mut o = Vec::new();
        v.put(&mut o);
        o
    }
    let hex = |b: &[u8]| -> String { b.iter().map(|b| format!("{b:02x}")).collect() };
    let g: &dyn crate::Grid<Grids> = &Sample;
    let mut out = String::new();
    let mut line =
        |def: &str, args: Vec<u8>, value: Vec<u8>| writeln!(out, "{def} {} {}", hex(&args), hex(&value)).unwrap();
    g.start_frame();
    line("start_frame", vec![], vec![]);
    line("get_scrollorder", vec![], put(g.scrollorder()));
    line("get_sizes", vec![], put(g.sizes()));
    line("has_active_highlights?", vec![], put(g.has_active_highlights()));
    for (r, c) in [(0, 0), (3, 4), (9, 5)] {
        let at = put((r, c));
        line("cell_read", at.clone(), put(g.cell_read(r, c)));
        line("cell_has_content?", at.clone(), put(g.cell_has_content(r, c)));
        line("cell_get_bounding_box", at.clone(), put(g.cell_get_bounding_box(r, c)));
        line(
            "cell_get_drag_bounding_box",
            at.clone(),
            put(g.cell_get_drag_bounding_box(r, c)),
        );
        line("cell_get_header_info", at.clone(), put(g.cell_get_header_info(r, c)));
        line("cell_get_name", at.clone(), put(g.cell_get_name(r, c)));
        line("cell_highlight_alpha", at.clone(), put(g.cell_highlight_alpha(r, c)));
        let mut assign = at;
        assign.extend(put("v".to_string()));
        line("cell_assign", assign, put(g.cell_assign(r, c, "v")));
        line(
            "cell_move",
            put(((1usize, 2usize), (r, c))),
            put(g.cell_move(1, 2, r, c)),
        );
    }
    out
}

fn grids() -> String {
    let hex = |b: &[u8]| -> String { b.iter().map(|b| format!("{b:02x}")).collect() };
    let le = |v: &[i32]| -> Vec<u8> { v.iter().flat_map(|v| v.to_le_bytes()).collect() };
    let mut out = String::new();
    let rt = Runtime::new(Grids::default());
    assert_eq!(fake::build(&rt), 0);
    writeln!(out, "build {}", hex(&rt.output())).unwrap();
    let (rc, structure) = fake::grid(&rt, 0, -1, -1);
    assert_eq!(rc, 0);
    writeln!(out, "structure {}", hex(&structure)).unwrap();
    // every tile of the 40 x 3 matrix, of both span defs (the drag box's the grid does not write: none), so the host
    // answers each tile it asks as Rust did
    for k in 0..2 {
        for (row, rows) in [(0, 16), (16, 16), (32, 8)] {
            let tile = le(&[0, k, row, 0, rows, 3]);
            let (rc, spans) = fake::answer(&rt, crate::app::SPANS, &tile);
            assert_eq!(rc, 0);
            writeln!(out, "spans {} {}", hex(&tile), hex(&spans)).unwrap();
        }
    }
    // cell_get_name is def 6 of the answer and write lines, cell_assign def 3; the per-frame four start_frame 0,
    // cell_read 1 and cell_highlight_alpha 7 (each cell's: the host asks those shown), has_active_highlights? 8 (the
    // dump's order)
    let name = |row| le(&[0, 6, row, 1]);
    let mut assign = le(&[0, 3, 4, 1, 2]);
    assign.extend(b"ab");
    let mut asked = vec![name(3), name(4), assign, le(&[0, 0]), le(&[0, 8])];
    for k in [1, 7] {
        for row in 0..40 {
            for col in 0..3 {
                asked.push(le(&[0, k, row, col]));
            }
        }
    }
    for q in asked {
        let (rc, a) = fake::answer(&rt, crate::app::ADAPTER, &q);
        assert_eq!(rc, 0);
        writeln!(out, "adapter {} {}", hex(&q), hex(&a)).unwrap();
    }
    crate::boundary::fake::LAST_CALL.with(|c| c.borrow_mut().take());
    assert_eq!(fake::event(&rt, 0, &[]), -1, "the fake table refuses the call");
    let (op, args) = crate::boundary::fake::LAST_CALL
        .with(|c| c.borrow_mut().take())
        .expect("a call");
    writeln!(out, "call {op} {}", hex(&args)).unwrap();
    out
}
