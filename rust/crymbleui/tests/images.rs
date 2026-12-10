// Images through the real library, headless (public API only): an `ImageSource` built in Rust - its key and the bytes
// the program carries - crosses with the build and is what crymbleui's `Image` holds (read back through a handle,
// byte for byte, with its tint); one by a plain path too (the `image` overloads); bytes written through a handle; bytes
// empty, large and with zeros inside cross whole. The headless renderer draws no image pixels (crymbleui's test
// backend only lays an image out), so what an image shows is checked here by what the widget holds and by the image
// log (`Headless::image_log`: each draw's key - with the bytes' size and digest -, rect and tint).
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::widget::{Image, Text, WindowPanel};
use crymbleui::{App, Color, Commands, ImageSource, State, Timer, Ui};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::time::Duration;

const LOGO: &[u8] = include_bytes!("../../ports/src/assets/tutorials/crystal_logo.png");

#[derive(Default)]
struct Pictures {
    // what the actions read back
    log: RefCell<Vec<String>>,
}

impl App for Pictures {
    fn build(&self, ui: &mut Ui<Self>) {
        // named once, shown by reference (no copy of the source per place it is shown)
        let logo = ImageSource::new("logo.png", Some(LOGO));
        ui.window("Pictures", 300, 200).children(|ui| {
            ui.hstack().children(|ui| {
                ui.image(&logo).id("small").width(8.0).height(8.0);
                ui.image(&logo).id("logo").width(32.0).height(32.0).tint(Color {
                    r: 255,
                    g: 100,
                    b: 100,
                    a: 128,
                });
                ui.image("by/path.png").id("path").width(16.0).height(16.0);
                ui.button("read").id("read").action(|s| {
                    let logo = s.find::<Image>("logo").expect("the logo is shown");
                    let src = logo.source().expect("a live handle reads");
                    let bytes = src.bytes.as_deref().unwrap_or_default();
                    s.log.borrow_mut().push(format!(
                        "{} {} {} {:?}",
                        src.key,
                        bytes.len(),
                        bytes == LOGO,
                        logo.tint()
                    ));
                    let path = s
                        .find::<Image>("path")
                        .expect("the path image is shown")
                        .source()
                        .unwrap();
                    s.log.borrow_mut().push(format!("{} {:?}", path.key, path.bytes));
                });
                ui.button("write").id("write").action(|s| {
                    // owned bytes, empty, large and with zeros inside, written into the live widget and read back
                    let logo = s.find::<Image>("logo").unwrap();
                    for n in [0_usize, 3, 1 << 20] {
                        let bytes: Vec<u8> = (0..n).map(|i| (i % 7) as u8).collect();
                        let sent = ImageSource {
                            key: format!("owned-{n}"),
                            bytes: Some(Cow::Owned(bytes)),
                        };
                        let wrote = logo.set_source(sent.clone());
                        let back = logo.source().unwrap();
                        s.log.borrow_mut().push(format!("{n} {wrote} {}", back == sent));
                    }
                });
            });
        });
    }
}

#[test]
fn an_image_source_built_in_rust_is_what_crymbleui_holds() {
    testing::run(|| {
        let mut ui = Headless::new(Pictures::default()).unwrap();
        assert!(ui.tree().contains("\nWindow/HStack/small\n"), "{}", ui.tree());
        assert!(ui.tree().contains("\nWindow/HStack/logo\n"), "{}", ui.tree());
        assert!(ui.tree().contains("\nWindow/HStack/path\n"), "{}", ui.tree());
        ui.click("read");
        ui.click("write");
        let s = ui.state();
        assert_eq!(
            *s.log.borrow(),
            [
                format!(
                    "logo.png {} true Some(Color {{ r: 255, g: 100, b: 100, a: 128 }})",
                    LOGO.len()
                ),
                "by/path.png None".to_string(),
                "0 true true".into(),
                "3 true true".into(),
                "1048576 true true".into(),
            ]
        );
    });
}

// The identity the image log gives a source with bytes: its key, their size and their FNV-1a 64 digest
fn identity(key: &str, bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    format!("{key} ({} bytes, fnv1a64 {h:016x})", bytes.len())
}

// The image log names each image drawn: a source with bytes by its key, their size and digest, one by a path by its
// key; the rect it was drawn into, its tint; in drawing order, each draw once, and what was asked is not told again
#[test]
fn the_image_log_names_each_image_drawn_by_its_key_bytes_rect_and_tint() {
    testing::run(|| {
        let mut ui = Headless::new(Pictures::default()).unwrap();
        let drawn: Vec<(String, f64, f64, Color)> = ui
            .image_log()
            .into_iter()
            .map(|(key, at, tint)| (key, at.width, at.height, tint))
            .collect();
        let logo = identity("logo.png", LOGO);
        let pink = Color {
            r: 255,
            g: 100,
            b: 100,
            a: 128,
        };
        assert_eq!(
            drawn,
            [
                (logo.clone(), 8.0, 8.0, Color::WHITE),
                (logo, 32.0, 32.0, pink),
                ("by/path.png".to_string(), 16.0, 16.0, Color::WHITE),
            ]
        );
        assert_eq!(ui.image_log(), [], "told once");
        // the same key over other bytes is another image: the write button's last source
        ui.click("write");
        let big: Vec<u8> = (0..1 << 20).map(|i| (i % 7) as u8).collect();
        let keys: Vec<String> = ui.image_log().into_iter().map(|d| d.0).collect();
        assert_eq!(keys, [identity("owned-1048576", &big)]);
    });
}

#[test]
fn image_source_new_borrows_the_bytes_the_program_carries() {
    let src = ImageSource::new("logo.png", Some(LOGO));
    assert!(
        matches!(src.bytes, Some(Cow::Borrowed(b)) if std::ptr::eq(b, LOGO)),
        "no copy of the bytes"
    );
    assert_eq!(ImageSource::new("disk.png", None::<Vec<u8>>).bytes, None);
}

#[test]
fn image_source_new_takes_bytes_read_at_run_time_without_a_copy() {
    let read: Vec<u8> = LOGO.to_vec(); // as `std::fs::read` answers them
    let at = read.as_ptr();
    let src = ImageSource::new("read.png", Some(read));
    assert!(
        matches!(&src.bytes, Some(Cow::Owned(b)) if b.as_ptr() == at),
        "the vector itself, not a copy"
    );
}

// ---- Images with the live-tree read and the close acts (both features of the merged tree at once)

// A gallery: an image by its source (bytes and a tint), one by a path, a text; a tick writes through a handle what
// `mode` says (0 nothing, 1 a source, 2 a tint, 3 the text), so a frame is made with no click and no rebuild
#[derive(Default)]
struct Gallery {
    mode: Cell<u8>,
    builds: Cell<u32>,
    log: RefCell<Vec<String>>,
    timer: Option<Timer>,
}

impl App for Gallery {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        let logo = ImageSource::new("logo.png", Some(LOGO));
        ui.window("Gallery", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.hstack().children(|ui| {
                    ui.image(&logo).id("a").width(32.0).height(32.0).tint(PINK);
                    ui.image("by/path.png").id("b").width(16.0).height(16.0);
                });
                ui.text("t").id("t");
                ui.button("look").id("look").action(|s| {
                    // every image of the live tree, read through the handles find_all answers
                    let all = s.root().expect("a live tree").find_all::<Image>();
                    for h in &all {
                        let src = h.source().expect("a live handle reads");
                        let bytes = src.bytes.as_deref().map(|b| (b.len(), b == LOGO));
                        s.log(format!("{} {bytes:?} {:?}", src.key, h.tint()));
                    }
                });
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        s.timer = Some(s.every(Duration::from_millis(400), |s| {
            let images = s.root().expect("a live tree").find_all::<Image>();
            let wrote = match s.mode.get() {
                1 => images[1].set_source(ImageSource::new("new.png", Some(LOGO))),
                2 => images[0].set_tint(Color::WHITE),
                3 => s.find::<Text>("t").expect("its text").set_text("tock"),
                _ => true,
            };
            assert!(wrote, "a live handle writes");
        }));
    }
}

impl Gallery {
    fn log(&self, s: String) {
        self.log.borrow_mut().push(s)
    }
}

const PINK: Color = Color {
    r: 255,
    g: 100,
    b: 100,
    a: 128,
};

// One tick of `mode`: a write through a handle from a timer, with no click and no rebuild
fn tick(ui: &mut Headless<Gallery>, mode: u8) {
    ui.state().mode.set(mode);
    let builds = ui.state().builds.get();
    ui.advance(Duration::from_millis(400));
    assert_eq!(
        ui.state().builds.get(),
        builds,
        "a write through a handle does not rebuild"
    );
}

// (a) find_all::<Image>() on a tree with images answers them in tree order; source() and tint() read what each holds,
// the bytes whole; a source and a tint written through such a handle from a tick are held (read back by the next
// find_all) and the next frame draws the image again with them (the image log), laid out as before - an image's size
// is its width and height, never its source's - so the tree and the frame stay those of the build
#[test]
fn find_all_answers_the_images_and_a_source_written_through_one_is_held_in_the_next_frame() {
    testing::run(|| {
        let mut ui = Headless::new(Gallery::default()).unwrap();
        ui.click("look");
        assert_eq!(
            *ui.state().log.borrow(),
            [
                format!("logo.png Some(({}, true)) Some({PINK:?})", LOGO.len()),
                format!("by/path.png None Some({:?})", Color::WHITE),
            ]
        );
        let (tree, pixels) = (ui.tree(), ui.pixels());
        drop(ui.image_log());
        let at = |log: Vec<(String, crymbleui::Rect, Color)>| -> Vec<(String, Color)> {
            log.into_iter().map(|(key, _, tint)| (key, tint)).collect()
        };
        tick(&mut ui, 1);
        let new = identity("new.png", LOGO);
        assert_eq!(
            at(ui.image_log()),
            [(new, Color::WHITE)],
            "the second image again, its new source"
        );
        tick(&mut ui, 2);
        let logo = identity("logo.png", LOGO);
        assert_eq!(
            at(ui.image_log()),
            [(logo, Color::WHITE)],
            "the first image again, its new tint"
        );
        assert_eq!(ui.tree(), tree, "the same tree");
        assert!(ui.pixels() == pixels, "the same frame: the images laid out as before");
        ui.state().log.borrow_mut().clear();
        ui.click("look");
        assert_eq!(
            *ui.state().log.borrow(),
            [
                format!("logo.png Some(({}, true)) Some({:?})", LOGO.len(), Color::WHITE),
                format!("new.png Some(({}, true)) Some({:?})", LOGO.len(), Color::WHITE),
            ]
        );
        // a text written the same way changes the frame: the frame above was compared, not merely taken again
        tick(&mut ui, 3);
        assert!(ui.pixels() != pixels, "a text written through a handle shows");
    });
}

// (c) The window's close and a panel's close on an app that shows images: the close quits (counted); the closed panel
// stays in the live tree, closed, with its image (find_all answers both; a handle of the tree before the close's
// rebuild answers nothing);
// the next app starts clean - its first build is its first, its images are its own (the panel's too), a handle of the
// closed app reads and writes nothing in it
#[derive(Default)]
struct Shows {
    builds: Cell<u32>,
    log: RefCell<Vec<String>>,
}

thread_local! {
    static CLOSED: RefCell<Option<crymbleui::Handle<Image>>> = const { RefCell::new(None) };
}

impl App for Shows {
    fn build(&self, ui: &mut Ui<Self>) {
        self.builds.set(self.builds.get() + 1);
        let logo = ImageSource::new("logo.png", Some(LOGO));
        ui.window("Shows", 400, 300).children(|ui| {
            ui.vstack().children(|ui| {
                ui.image(&logo).id("w").width(32.0).height(32.0);
                ui.button("look").id("look").action(|s| {
                    let all = s.root().expect("a live tree").find_all::<Image>();
                    let keys: Vec<String> = all.iter().filter_map(|h| h.source()).map(|src| src.key).collect();
                    // the first look's handle, kept past the panel's close (a rebuild) and past this app
                    let old = CLOSED.with(|c| {
                        c.borrow()
                            .map(|h| (h.source().map(|src| src.key), h.set_tint(Color::WHITE)))
                    });
                    CLOSED.with(|c| {
                        c.borrow_mut().get_or_insert(all[0]);
                    });
                    let closed = s.find::<WindowPanel>("p").and_then(|p| p.closed());
                    s.log
                        .borrow_mut()
                        .push(format!("{keys:?} closed {closed:?} old {old:?}"));
                });
            });
            ui.window_panel("P", 10.0, 150.0, 150.0, 100.0).id("p").children(|ui| {
                ui.image(&ImageSource::new("panel.png", Some(&LOGO[..10])))
                    .id("pi")
                    .width(8.0)
                    .height(8.0);
            });
        });
    }
}

#[test]
fn the_close_acts_on_an_app_that_shows_images_leave_nothing_to_the_next_app() {
    testing::run(|| {
        let mut ui = Headless::new(Shows::default()).unwrap();
        let first = ui.state().builds.get();
        ui.click("look");
        ui.close_panel("p");
        ui.click("look");
        ui.close();
        assert!(
            ui.tree().starts_with("window 400x300 \"Shows\" quits 1\n"),
            "{}",
            ui.tree()
        );
        assert_eq!(
            *ui.state().log.borrow(),
            [
                "[\"logo.png\", \"panel.png\"] closed Some(false) old None",
                "[\"logo.png\", \"panel.png\"] closed Some(true) old Some((None, false))",
            ]
        );
        drop(ui);
        let mut next = Headless::new(Shows::default()).unwrap();
        assert_eq!(next.state().builds.get(), first, "it starts as the closed app started");
        assert!(
            next.tree().starts_with("window 400x300 \"Shows\" quits 0\n"),
            "{}",
            next.tree()
        );
        next.click("look");
        assert_eq!(
            *next.state().log.borrow(),
            ["[\"logo.png\", \"panel.png\"] closed Some(false) old Some((None, false))"],
            "the closed app's handle reads and writes nothing in the next app"
        );
    });
}
