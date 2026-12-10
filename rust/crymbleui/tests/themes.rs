// Themes and the window's background, through the real library, headless (public API only): `Theme::current` field
// by field, `Theme::set` from an action, a menu action, a timer and the start, refused by name in the build and where no
// app runs; what a build that reads the theme's colours sees after a switch (the next rebuild's), what a widget that
// follows the theme shows (the next frame's); `App::app_background_color` asked every frame, an app that hands on another
// app type's answer too; and the next app of the process, which starts in the light theme whatever the one before left.
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, Color, Commands, State, Theme, ThemeData, ThemeName, Ui};
use std::cell::{Cell, RefCell};
use std::time::Duration;

#[derive(Default)]
struct Shade {
    // a write: the app rebuilds
    n: i32,
    // a theme the build switches to before it reads the theme
    in_build: Option<ThemeName>,
    // the theme each build read: its name and panel_background
    seen: RefCell<Vec<String>>,
    // the background the app answers (a Cell: set by an action without a rebuild), and how often it was asked
    bg: Cell<Option<Color>>,
    asked: Cell<u32>,
}

fn rgb(c: Color) -> String {
    format!("{} {} {} {}", c.r, c.g, c.b, c.a)
}

impl App for Shade {
    fn build(&self, ui: &mut Ui<Self>) {
        if let Some(t) = self.in_build {
            Theme::set(t);
        }
        let t = Theme::current();
        self.seen
            .borrow_mut()
            .push(format!("{} {}", t.name, rgb(t.panel_background)));
        ui.window("Shade", 300, 200).children(|ui| {
            ui.menubar().children(|ui| {
                ui.menu("Theme").children(|ui| {
                    ui.menu_item("Dark").action(|_| Theme::set(ThemeName::Dark));
                });
            });
            ui.text(format!("panel {}", rgb(t.panel_background))).id("panel");
            ui.button("dark").action(|_| Theme::set(ThemeName::Dark));
            ui.button("dark and write").action(|s| {
                Theme::set(ThemeName::Dark);
                s.n += 1;
            });
            ui.button("later").action(|s| {
                s.after(Duration::from_millis(100), |_| Theme::set(ThemeName::Dark));
            });
            ui.button("nothing").action(|_| {});
        });
    }

    fn app_background_color(&self) -> Option<Color> {
        self.asked.set(self.asked.get() + 1);
        self.bg.get()
    }
}

// The same app without an answer of its own: crymbleui's background
#[derive(Default)]
struct Plain;

impl App for Plain {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Plain", 300, 200).children(|ui| {
            ui.button("nothing").action(|_| {});
        });
    }
}

// the window's last pixel (bottom right: no widget there, the menubar takes the top)
fn corner(ui: &Headless<impl App>) -> [u8; 4] {
    let p = ui.pixels();
    p[p.len() - 4..].try_into().unwrap()
}

fn panel(t: &ThemeData) -> String {
    format!("panel {}", rgb(t.panel_background))
}

// Every field the dump lists for ThemeData reaches Rust, by its name (the struct is generated from that line: a field
// crymbleui adds is one more here, by regeneration alone); the two themes differ, and their names are crymbleui's
#[test]
fn theme_current_answers_every_field_of_the_theme_now() {
    testing::run(|| {
        let _ui = Headless::new(Plain).unwrap();
        let light = Theme::current();
        let shown = format!("{light:?}");
        let line = include_str!("../vocab.txt")
            .lines()
            .find(|l| l.starts_with("struct ThemeData "))
            .unwrap();
        let fields: Vec<&str> = line.split(' ').skip(2).map(|f| f.split(':').next().unwrap()).collect();
        assert_eq!(fields.len(), 58);
        for f in &fields {
            assert!(shown.contains(&format!("{f}: ")), "{f} in {shown}");
        }
        assert_eq!(light.name, "Light");
        Theme::set(ThemeName::Dark);
        let dark = Theme::current();
        assert_eq!(dark.name, "Dark");
        assert_ne!(rgb(dark.app_background), rgb(light.app_background));
        assert_ne!(rgb(dark.text_default), rgb(light.text_default));
        assert!(dark.brightness_hover > 0.0);
        Theme::set(ThemeName::Light);
        assert_eq!(
            format!("{:?}", Theme::current()),
            shown,
            "back to light: every field again"
        );
        assert_eq!(format!("{} {}", ThemeName::Light, ThemeName::Dark), "light dark");
    });
}

// A switch in an action that writes nothing: at once (the app reads it back), the widgets that follow the theme repaint
// at the next frame, and what the build read keeps its value until the next rebuild, as in Crystal
#[test]
fn a_switch_in_an_action_repaints_at_once_and_the_build_sees_it_at_its_next_rebuild() {
    testing::run(|| {
        let mut ui = Headless::new(Shade::default()).unwrap();
        let light = Theme::current();
        let before = ui.pixels();
        let builds = ui.state().seen.borrow().len();
        ui.click("dark");
        assert_eq!(Theme::current().name, "Dark");
        assert_ne!(ui.pixels(), before, "the widgets that follow the theme repaint");
        assert_eq!(ui.text("panel"), panel(&light), "no rebuild: the colour the build read");
        assert_eq!(ui.state().seen.borrow().len(), builds);
        ui.click("dark and write");
        let dark = Theme::current();
        assert_eq!(ui.text("panel"), panel(&dark), "the rebuild reads the dark theme");
        assert_eq!(
            ui.state().seen.borrow().last().unwrap(),
            &format!("Dark {}", rgb(dark.panel_background))
        );
    });
}

#[test]
fn a_switch_in_a_menu_action() {
    testing::run(|| {
        let mut ui = Headless::new(Shade::default()).unwrap();
        ui.click("menu#1");
        ui.click("menuitem#1");
        assert_eq!(Theme::current().name, "Dark");
    });
}

#[test]
fn a_switch_in_a_timer() {
    testing::run(|| {
        let mut ui = Headless::new(Shade::default()).unwrap();
        ui.click("later");
        assert_eq!(Theme::current().name, "Light", "not yet");
        ui.advance(Duration::from_millis(200));
        assert_eq!(Theme::current().name, "Dark");
    });
}

// A switch in the app's start, before its first frame
#[test]
fn a_switch_in_the_start() {
    struct Starts;
    impl App for Starts {
        fn build(&self, ui: &mut Ui<Self>) {
            ui.window("Starts", 100, 100);
        }
        fn start(_: &mut State<'_, Self>) {
            Theme::set(ThemeName::Dark);
        }
    }
    testing::run(|| {
        let _ui = Headless::new(Starts).unwrap();
        assert_eq!(Theme::current().name, "Dark");
    });
}

// A switch in the build is refused by name: crymbleui replays the build after it returns, so the switch would reach
// the elements written before it (`cpu_monitor`'s colour), where in Crystal it would not. The theme stays
#[test]
fn a_switch_in_the_build_is_refused_by_name() {
    testing::run(|| {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Headless::new(Shade {
                in_build: Some(ThemeName::Dark),
                ..Shade::default()
            })
        }));
        let p = r.err().expect("the first build fails");
        let msg = p.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(
            msg.starts_with("crymbleui: Theme::set belongs in a callback or in start, not in build: "),
            "{msg}"
        );
        assert_eq!(Theme::current().name, "Light");
    });
}

// Where no app runs (on a thread of its own: as before `run`), a call names itself and where it belongs
#[test]
fn a_switch_where_no_app_runs_names_where_it_belongs() {
    std::thread::spawn(|| {
        let p = std::panic::catch_unwind(|| Theme::set(ThemeName::Dark)).unwrap_err();
        let msg = p.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(
            msg.starts_with("crymbleui: `Theme::set` needs a running app on this thread"),
            "{msg}"
        );
        assert!(msg.contains("`App::start`"), "{msg}");
    })
    .join()
    .unwrap();
}

// Asked every frame: a colour the state holds shows at the next frame without a rebuild, None is crymbleui's (white
// headless); an app that does not answer keeps crymbleui's
#[test]
fn the_background_is_asked_every_frame() {
    testing::run(|| {
        let mut ui = Headless::new(Shade::default()).unwrap();
        assert_eq!(corner(&ui), [255, 255, 255, 255]);
        let asked = ui.state().asked.get();
        let builds = ui.state().seen.borrow().len();
        assert!(asked >= 1);
        ui.state().bg.set(Some(Color::new(0, 40, 0)));
        ui.click("nothing");
        assert_eq!(corner(&ui), [0, 40, 0, 255]);
        assert!(ui.state().asked.get() > asked);
        assert_eq!(ui.state().seen.borrow().len(), builds, "no rebuild");
        ui.state().bg.set(None);
        ui.click("nothing");
        assert_eq!(corner(&ui), [255, 255, 255, 255]);
        let mut plain = (drop(ui), Headless::new(Plain).unwrap()).1;
        plain.click("nothing");
        assert_eq!(corner(&plain), [255, 255, 255, 255]);
    });
}

// An answer handed on from another app type (crymbleui's own, None) is asked again at every frame, as crymbleui asks:
// the app's own colour shows once it has one
#[test]
fn a_background_handed_on_from_another_app_is_asked_again() {
    #[derive(Default)]
    struct Outer {
        green: Cell<bool>,
        inner: Plain,
    }
    impl App for Outer {
        fn build(&self, ui: &mut Ui<Self>) {
            ui.window("Outer", 300, 200).children(|ui| {
                ui.button("nothing").action(|_| {});
            });
        }
        fn app_background_color(&self) -> Option<Color> {
            if self.green.get() {
                Some(Color::new(0, 40, 0))
            } else {
                self.inner.app_background_color()
            }
        }
    }
    testing::run(|| {
        let mut ui = Headless::new(Outer::default()).unwrap();
        assert_eq!(corner(&ui), [255, 255, 255, 255]);
        ui.state().green.set(true);
        ui.click("nothing");
        assert_eq!(corner(&ui), [0, 40, 0, 255]);
    });
}

// The next app of the process starts in the light theme, whatever the one before left (crymbleui's headless session
// resets it; `run`'s window keeps crymbleui's theme: one per process)
#[test]
fn the_next_app_starts_light() {
    testing::run(|| {
        let mut ui = Headless::new(Shade::default()).unwrap();
        ui.click("dark");
        drop(ui);
        assert_eq!(Theme::current().name, "Dark", "the theme is the process's");
        let _ui = Headless::new(Plain).unwrap();
        assert_eq!(Theme::current().name, "Light");
    });
}

// A panic in the app's background answer is the app's failure, as in an action
#[test]
fn a_panic_in_the_background_answer_fails_the_app() {
    struct Bad;
    impl App for Bad {
        fn build(&self, ui: &mut Ui<Self>) {
            ui.window("Bad", 100, 100);
        }
        fn app_background_color(&self) -> Option<Color> {
            panic!("no colour")
        }
    }
    testing::run(|| {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Headless::new(Bad)));
        let p = r.err().expect("the start fails");
        assert_eq!(p.downcast_ref::<&str>(), Some(&"no colour"));
    });
}

// THEMES MEET A WIDGET DRAG AND THE HOOKS: `Theme::set` in a drop's callback and in `on_closed` (both outside the build:
// allowed); the widgets that follow the theme repaint; an unplaced widget made under one theme and dropped after a
// switch is still its build's (a switch is no rebuild); the background is asked at every frame while a drag is held
#[derive(Default)]
struct Dropper {
    // the drops: whether the drop named the build's item, and the theme then
    drops: Vec<(bool, String)>,
    closed: bool,
    bg: Cell<Option<Color>>,
    asked: Cell<u32>,
}

impl App for Dropper {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.on_closed(|s| {
            Theme::set(ThemeName::Dark);
            s.closed = true;
        });
        let item = ui.unplaced(|ui| ui.button("Item").id("item").action(|_| {}).handle());
        ui.window("Dropper", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.draggable(Some(crymbleui::DragData::widget(item)))
                    .id("src")
                    .children(|ui| {
                        ui.text("Widget");
                    });
                ui.drop_zone(&["widget"])
                    .id("zone")
                    .on_drop(move |s, data, _| {
                        let mine = data.widget_as::<crymbleui::widget::Button>() == Some(item);
                        s.drops.push((mine, Theme::current().name));
                        Theme::set(ThemeName::Dark);
                    })
                    .children(|ui| {
                        ui.text("Zone");
                    });
                ui.button("later").action(|s| {
                    s.after(Duration::from_millis(100), |_| Theme::set(ThemeName::Dark));
                });
            });
        });
    }

    fn app_background_color(&self) -> Option<Color> {
        self.asked.set(self.asked.get() + 1);
        self.bg.get()
    }
}

#[test]
fn a_switch_in_a_drops_callback_repaints_and_the_dropped_item_is_its_builds() {
    testing::run(|| {
        let mut ui = Headless::new(Dropper::default()).unwrap();
        let light = ui.pixels();
        ui.drag("src", "zone");
        assert_eq!(Theme::current().name, "Dark", "the drop's callback switched");
        assert_eq!(ui.state().drops, [(true, "Light".to_string())]);
        assert_ne!(ui.pixels(), light, "the widgets that follow the theme repaint");
    });
}

#[test]
fn an_unplaced_widget_made_under_one_theme_and_dropped_after_a_switch_is_still_its_builds() {
    testing::run(|| {
        let mut ui = Headless::new(Dropper::default()).unwrap();
        ui.click("later");
        ui.hold("src", "zone");
        let asked = ui.state().asked.get();
        // while the drag is held: the timer switches the theme (no rebuild), and every frame asks the background
        ui.state().bg.set(Some(Color::new(0, 40, 0)));
        ui.advance(Duration::from_millis(200));
        assert_eq!(Theme::current().name, "Dark");
        assert!(ui.state().asked.get() > asked, "asked while the drag is held");
        assert_eq!(corner(&ui), [0, 40, 0, 255], "the answer shows while the drag is held");
        ui.release();
        assert_eq!(
            ui.state().drops,
            [(true, "Dark".to_string())],
            "the item made under Light, dropped under Dark"
        );
    });
}

#[test]
fn a_switch_in_on_closed_repaints() {
    testing::run(|| {
        let mut ui = Headless::new(Dropper::default()).unwrap();
        let light = ui.pixels();
        ui.close();
        assert!(ui.state().closed);
        assert_eq!(Theme::current().name, "Dark", "on_closed switched");
        assert_ne!(ui.pixels(), light, "the widgets that follow the theme repaint");
    });
}
