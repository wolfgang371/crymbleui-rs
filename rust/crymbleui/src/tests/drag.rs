// A drag of the app's own type read back by `DragData::get`: by the Rust type, as crymbleui's `as?` reads by the class,
// never by the data type alone; bytes its `Wire::get` misreads panic naming the type

use crate::{Drag, DragData, Reader, Wire};

crate::data! {
    #[derive(Debug, PartialEq)]
    struct FileA { path: String }
}

impl Drag for FileA {
    const DATA_TYPE: &'static str = "file";
}

crate::data! {
    // another type of the same data type whose fields read FileA's bytes
    #[derive(Debug, PartialEq)]
    struct FileB { name: String }
}

impl Drag for FileB {
    const DATA_TYPE: &'static str = "file";
}

crate::data! {
    // a type of crymbleui's text drag's data type
    #[derive(Debug, PartialEq)]
    struct Texty { body: String }
}

impl Drag for Texty {
    const DATA_TYPE: &'static str = "text";
}

// A drag type whose `get` reads `took` of the two bytes its `put` writes
struct Misread<const TOOK: usize>;

impl<const TOOK: usize> Wire for Misread<TOOK> {
    fn put(&self, o: &mut Vec<u8>) {
        o.extend_from_slice(&[1, 2]);
    }
    fn get(r: &mut Reader<'_>) -> Self {
        for _ in 0..TOOK {
            u8::get(r);
        }
        Misread
    }
}

impl<const TOOK: usize> Drag for Misread<TOOK> {
    const DATA_TYPE: &'static str = "misread";
}

fn panics<R>(f: impl FnOnce() -> R + std::panic::UnwindSafe) -> String {
    match std::panic::catch_unwind(f) {
        Ok(_) => "no panic".into(),
        Err(p) => super::decode::panic_text(&p),
    }
}

#[test]
fn two_drag_types_of_one_data_type_are_two_types_to_get_whatever_their_bytes() {
    let a = DragData::new(FileA { path: "doc.txt".into() });
    let b = DragData::new(FileB { name: "doc.txt".into() });
    assert_eq!(a.data_type(), b.data_type(), "one data type: the zones take both");
    assert_eq!(a.get::<FileB>(), None, "FileB's fields would read FileA's bytes");
    assert_eq!(b.get::<FileA>(), None);
    assert_eq!(a.get::<FileA>(), Some(FileA { path: "doc.txt".into() }));
    assert_eq!(b.get::<FileB>(), Some(FileB { name: "doc.txt".into() }));
}

#[test]
fn a_crymbleui_drag_of_the_types_data_type_is_none_of_the_apps_types() {
    // crymbleui's text drag carries no bytes of the app's: no `Texty`, though its data type is Texty's
    assert_eq!(DragData::text("hi").get::<Texty>(), None);
    assert_eq!(
        DragData::new(Texty { body: "hi".into() })
            .get::<Texty>()
            .map(|t| t.body),
        Some("hi".into())
    );
}

#[test]
fn bytes_its_get_misreads_panic_naming_the_rust_type() {
    let t = panics(|| DragData::new(Misread::<1>).get::<Misread<1>>().map(|_| ()));
    assert_eq!(
        t,
        "crymbleui: the data of a `crymbleui::tests::drag::Misread<1>`: 1 bytes left after its fields (its `Wire::get` \
         reads other than its `put` wrote)"
    );
    let t = panics(|| DragData::new(Misread::<3>).get::<Misread<3>>().map(|_| ()));
    assert_eq!(
        t,
        "crymbleui: the data of a `crymbleui::tests::drag::Misread<3>`: read 1 bytes at 2 of 2: the bytes do not \
         match their type (its `Wire::get` reads other than its `put` wrote)"
    );
    assert!(DragData::new(Misread::<2>).get::<Misread<2>>().is_some());
}

fn put(d: &DragData) -> Vec<u8> {
    let mut o = Vec::new();
    d.put(&mut o);
    o
}

fn read(b: &[u8]) -> DragData {
    let mut r = Reader::new(b);
    let d = <DragData as Wire>::get(&mut r);
    assert_eq!(r.rest(), 0, "every byte read");
    d
}

#[test]
fn a_text_drag_crosses_as_crymbleuis_text_drag_told_apart_by_the_wire_not_by_its_type() {
    // crymbleui's TextDragData.new("x"): its own tag, then its text
    let text = [0, 1, 0, 0, 0, b'x'];
    assert_eq!(put(&DragData::text("x")), text);
    assert_eq!(read(&text), DragData::text("x"));
    // a drag of another kind whose type is "text", with no bytes (a Crystal app's own subclass): not crymbleui's text
    let other = [1, 4, 0, 0, 0, b't', b'e', b'x', b't', 1, 1, 0, 0, 0, b'x', 0, 0, 0, 0];
    let d = read(&other);
    assert_eq!((d.data_type(), d.display_text()), ("text", Some("x")));
    assert_ne!(d, DragData::text("x"));
    assert_eq!(put(&d), other);
    assert_eq!(d.get::<Texty>(), None);
    let t = panics(|| read(&[3, 0, 0, 0, 0]));
    assert_eq!(t, "crymbleui: a drag's tag is 0 (a text), 1 or 2 (a widget), not 3");
}

// A drag of a widget crosses by its handle: into a build, the build's own (tag 2, generation, index); back, with its type
// and text. Made in Rust it is of type "widget" with no text and no widget yet; a handle of another build, of another
// app or outside a build panics naming why
#[test]
fn a_widget_drag_crosses_by_its_handle_of_the_build_being_written() {
    use crate::Handle;
    use crate::handle::{Running, Writing};
    use crate::widget::{Button, Text};
    let _running = Running::enter(1);
    let item = Handle::<Button>::new(1, 3, 2);
    let d = DragData::widget(item);
    assert_eq!((d.data_type(), d.display_text()), ("widget", None));
    {
        let _writing = Writing::start(3);
        assert_eq!(put(&d), [2, 3, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(
            d.widget_as::<Button>(),
            None,
            "the build being written made no widget yet"
        );
        assert_eq!(d.widget_as::<Text>(), None);
    }
    let other = panics(|| {
        let _writing = Writing::start(4);
        put(&d)
    });
    assert!(other.ends_with("not one of build 3 in build 4"), "{other}");
    let outside = panics(|| put(&d));
    assert!(
        outside.ends_with("not one of build 3 outside a build (a matrix's cell is written outside it)"),
        "{outside}"
    );
    let foreign = panics(|| {
        let _writing = Writing::start(3);
        put(&DragData::widget(Handle::<Button>::new(2, 3, 2)))
    });
    assert!(
        foreign.ends_with("not one of build 3 of another app (or none)"),
        "{foreign}"
    );
    // from the host: its handle, type and text; equal to the build's handle, and written back as it
    let back = [
        2, 3, 0, 0, 0, 2, 0, 0, 0, 6, 0, 0, 0, b'w', b'i', b'd', b'g', b'e', b't', 1, 4, 0, 0, 0, b'I', b't', b'e',
        b'm',
    ];
    let got = read(&back);
    assert_eq!((got.data_type(), got.display_text()), ("widget", Some("Item")));
    assert!(DragData::text("x").widget_as::<Button>().is_none());
}
