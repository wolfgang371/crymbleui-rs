// The runtime core above the boundary, through the trampolines as the library calls them (a fake table): the action
// table with payloads, unknown slots refused, panics in build and actions kept and poisoning the app, command blocks in
// the persistent space, the run-time handshake

use super::decode::panic_text;
use crate::app::{PERSISTENT, Runtime};
use crate::boundary::{Header, Table, check, fake};
use crate::{App, Commands, Error, State, TextInputEvent, Ui, Wire};
use std::time::Duration;

#[derive(Default)]
struct S {
    n: i32,
    name: String,
    log: Vec<String>,
    fail_build: bool,
}

impl App for S {
    fn build(&self, ui: &mut Ui<Self>) {
        assert!(!self.fail_build, "build failed on purpose");
        ui.vstack().children(|ui| {
            ui.button("inc").action(|s| s.n += 1);
            ui.text_input().on_event(|s, v, e| s.log.push(format!("{v}:{e:?}")));
            ui.text_input().action(|s, v| s.name = v);
            ui.combo_box().action(|s, i, v| s.log.push(format!("{i}={v}")));
            ui.button("boom").action(|_| panic!("boom in an action"));
            ui.button("later")
                .action(|s| s.after(Duration::from_millis(5), |s| s.n += 100));
            ui.button("quit").action(|s| s.quit());
        });
    }
}

fn payload(f: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut o = Vec::new();
    f(&mut o);
    o
}

#[test]
fn an_action_runs_with_the_state_and_its_payload() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(rt.actions(), 7);
    assert_eq!(fake::event(&rt, 0, &[]), 1, "1: rebuild");
    assert_eq!(fake::event(&rt, 0, &[]), 1);
    assert_eq!(rt.state().n, 2);
    assert_eq!(fake::event(&rt, 2, &payload(|o| "Ann".to_string().put(o))), 1);
    assert_eq!(rt.state().name, "Ann");
    assert_eq!(
        fake::event(
            &rt,
            1,
            &payload(|o| {
                "x".to_string().put(o);
                TextInputEvent::Submit.put(o);
            })
        ),
        1
    );
    assert_eq!(
        fake::event(
            &rt,
            3,
            &payload(|o| {
                2_i32.put(o);
                "Cherry".to_string().put(o);
            })
        ),
        1
    );
    assert_eq!(rt.state().log, ["x:Submit", "2=Cherry"]);
    assert!(!rt.poisoned());
}

#[test]
fn a_rebuild_replaces_the_actions() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let first = rt.output().to_vec();
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(rt.output().to_vec(), first, "the same state, the same bytes");
    assert_eq!(rt.actions(), 7);
    assert_eq!(fake::event(&rt, 0, &[]), 1);
    assert_eq!(rt.state().n, 1);
}

#[test]
fn a_slot_the_build_did_not_register_is_refused_and_poisons() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 7, &[]), -1);
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "crymbleui: action 7 is not of the current build (it has 7)"
    );
    assert!(rt.poisoned());
}

#[test]
fn a_payload_that_does_not_match_its_types_fails() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 2, &[9, 0, 0, 0, b'x']), -1);
    assert!(panic_text(&rt.take_failure().unwrap()).contains("the bytes do not match their type"));
}

#[test]
fn a_panic_in_an_action_is_kept_and_poisons_the_app() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 4, &[]), -1);
    assert_eq!(panic_text(&rt.take_failure().unwrap()), "boom in an action");
    assert!(rt.poisoned());
    // nothing runs any more: no build, no action, nothing kept again
    assert_eq!(fake::event(&rt, 0, &[]), -1);
    assert_eq!(fake::build(&rt), -1);
    assert_eq!(rt.state().n, 0);
    assert!(rt.take_failure().is_none());
}

#[test]
fn a_panic_in_build_is_kept_and_poisons_the_app() {
    let rt = Runtime::new(S {
        fail_build: true,
        ..S::default()
    });
    assert_eq!(fake::build(&rt), -1);
    assert_eq!(panic_text(&rt.take_failure().unwrap()), "build failed on purpose");
    assert!(rt.poisoned());
    assert_eq!(fake::event(&rt, 0, &[]), -1);
}

#[test]
fn a_command_registers_its_block_in_the_persistent_space_then_calls_crymbleui() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    // the call itself needs crymbleui's library: the fake table refuses it, after the block was registered
    assert_eq!(fake::event(&rt, 5, &[]), -1);
    let msg = panic_text(&rt.take_failure().unwrap());
    assert_eq!(msg, "crymbleui: `after`: no library: a table of the crate's tests");
    assert_eq!(rt.timers().pending(), 1);
}

#[test]
fn quit_is_a_call_too() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 6, &[]), -1);
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "crymbleui: `quit`: no library: a table of the crate's tests"
    );
}

#[test]
fn a_command_block_fires_once_outside_the_builds() {
    let rt = Runtime::new(S::default());
    assert_eq!(fake::build(&rt), 0);
    let slot = rt.timers().add(Box::new(|s: &mut State<'_, S>, _| s.n += 10));
    assert_eq!(slot, PERSISTENT, "bit 31, the first free index");
    assert_eq!(fake::build(&rt), 0, "a rebuild keeps it");
    assert_eq!(fake::event(&rt, slot, &[]), 1);
    assert_eq!(rt.state().n, 10);
    assert_eq!(rt.timers().pending(), 0, "freed when it fired");
    let again = rt.timers().add(Box::new(|s: &mut State<'_, S>, _| s.n += 1));
    assert_eq!(again, slot, "the freed index is reused");
    assert_eq!(fake::event(&rt, again, &[]), 1);
    assert_eq!(fake::event(&rt, again, &[]), -1, "a block fires once");
    assert_eq!(
        panic_text(&rt.take_failure().unwrap()),
        "crymbleui: command block 0 fired, but it is not pending (it fired before)"
    );
}

#[test]
fn a_command_block_outside_an_action_is_refused() {
    let r = std::panic::catch_unwind(|| S::default().after(Duration::ZERO, |_| {}));
    assert_eq!(
        panic_text(&r.unwrap_err()),
        "crymbleui: a command with a block runs inside a build, an action or a command block of a running app, and \
         none runs on this thread (before `run`, or off its GUI thread: a worker hands its work back through its \
         mailbox)"
    );
}

#[test]
fn the_command_encodes_its_arguments_and_block() {
    use super::decode::{Decoder, dump};
    use crate::generator::Set;
    let mut e = crate::rt::Encoder::default();
    e.put(&Duration::from_millis(5));
    e.slot_raw(1);
    e.u32(PERSISTENT);
    e.end_args();
    let d = dump();
    assert_eq!(
        Decoder::new(&d, &e.buf).call(Set::Command, 5),
        "after#5 5000000ns &block=@2147483648"
    );
}

#[test]
fn the_handshake_refuses_another_vocabulary_or_a_short_table() {
    let full = u32::try_from(size_of::<Table>()).unwrap();
    assert!(
        check(&Header {
            table_size: full,
            wire: crate::WIRE_REVISION,
            vocabulary: crate::VOCABULARY_HASH
        })
        .is_ok()
    );
    let Err(Error::Mismatch {
        crate_vocabulary,
        library_vocabulary,
        crate_wire,
        library_wire,
    }) = check(&Header {
        table_size: full + 8,
        wire: 3,
        vocabulary: 7,
    })
    else {
        panic!("a mismatch")
    };
    assert_eq!((crate_vocabulary, library_vocabulary), (crate::VOCABULARY_HASH, 7));
    assert_eq!((crate_wire, library_wire), (crate::WIRE_REVISION, 3));
    let short = check(&Header {
        table_size: full - 8,
        wire: crate::WIRE_REVISION,
        vocabulary: crate::VOCABULARY_HASH,
    })
    .unwrap_err();
    assert!(
        format!("{short:?}").contains("a library of another boundary version"),
        "{short:?}"
    );
    let m = format!(
        "{:?}",
        Error::Mismatch {
            crate_vocabulary: 1,
            library_vocabulary: 2,
            crate_wire: 14,
            library_wire: 14,
        }
    );
    assert!(
        m.contains("copy the library's libcrymbleui.vocab to rust/crymbleui/vocab.txt"),
        "{m}"
    );
    // the revisions named only when they differ; a library older than the header's field has none
    assert!(!m.contains("wire revision is"), "{m}");
    let m = |library_wire| {
        Error::Mismatch {
            crate_vocabulary: 1,
            library_vocabulary: 2,
            crate_wire: 14,
            library_wire,
        }
        .to_string()
    };
    assert!(
        m(13).contains("the library's wire revision is 13, this crate's 14"),
        "{}",
        m(13)
    );
    assert!(
        m(0).contains(
            "the library's wire revision is unknown (a library from before its header named it), this crate's 14"
        ),
        "{}",
        m(0)
    );
}

// The todo app: its actions, through the slots its build gave them (encode.rs's golden tree)
#[test]
fn the_todo_actions_change_the_state() {
    use crate::todo::Todo;
    let rt = Runtime::new(Todo::default());
    assert_eq!(fake::build(&rt), 0);
    assert_eq!(fake::event(&rt, 0, &[]), 1, "Inc");
    assert_eq!(
        fake::event(&rt, 2, &payload(|o| "Ann".to_string().put(o))),
        1,
        "the name"
    );
    assert_eq!(fake::event(&rt, 4, &[]), 1, "x of row c");
    {
        let s = rt.state();
        assert_eq!((s.count, s.name.as_str()), (1, "Ann"));
        let keys: Vec<&str> = s.items.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["a", "b", "d", "e", "f"]);
    }
    assert_eq!(fake::event(&rt, 1, &[]), 1, "Show done");
    assert_eq!(fake::build(&rt), 0);
    let d = super::decode::dump();
    let t = super::decode::Decoder::new(&d, &rt.output()).all(crate::generator::Set::Element);
    assert!(
        t.contains("text#15 \"Count: 1\"") && t.contains("text#15 \"Hello, Ann\""),
        "{t}"
    );
    assert!(
        t.contains("checkbox#20 \"Show done\" true") && t.contains("\"Item B\"") && !t.contains("\"Item C\""),
        "{t}"
    );
}

// The background at the answer callback's reserved slot: every app answers its `Option<Color>` at every ask, as
// crymbleui asks a Crystal app every frame - one without the method crymbleui's own (nil), one that hands on another
// app type's answer too (asked again, so its own colour shows when it has one); a panic there poisons the app
#[test]
fn the_background_answers_the_apps_colour_at_every_ask() {
    use crate::Color;
    use crate::app::BACKGROUND;
    use std::cell::Cell;
    struct Bg(Cell<Option<Color>>, bool);
    impl App for Bg {
        fn build(&self, _: &mut Ui<Self>) {}
        fn app_background_color(&self) -> Option<Color> {
            assert!(!self.1, "no colour");
            self.0.get()
        }
    }
    // another app's answer handed on until it has a colour of its own
    struct Outer(Cell<Option<Color>>, S);
    impl App for Outer {
        fn build(&self, _: &mut Ui<Self>) {}
        fn app_background_color(&self) -> Option<Color> {
            self.0.get().or_else(|| self.1.app_background_color())
        }
    }
    let rt = Runtime::new(S::default());
    assert_eq!(fake::answer(&rt, BACKGROUND, &[]), (0, vec![0]));
    assert_eq!(
        fake::answer(&rt, BACKGROUND, &[]),
        (0, vec![0]),
        "asked again: crymbleui's again"
    );
    assert!(!rt.poisoned());
    let rt = Runtime::new(Outer(Cell::new(None), S::default()));
    assert_eq!(fake::answer(&rt, BACKGROUND, &[]), (0, vec![0]));
    rt.state().0.set(Some(Color::new(0, 40, 0)));
    assert_eq!(fake::answer(&rt, BACKGROUND, &[]), (0, vec![1, 0, 40, 0, 255]));
    let rt = Runtime::new(Bg(Cell::new(None), false));
    assert_eq!(fake::answer(&rt, BACKGROUND, &[]), (0, vec![0]));
    rt.state().0.set(Some(Color::new(1, 2, 3)));
    assert_eq!(fake::answer(&rt, BACKGROUND, &[]), (0, vec![1, 1, 2, 3, 255]));
    let rt = Runtime::new(Bg(Cell::new(None), true));
    assert_eq!(fake::answer(&rt, BACKGROUND, &[]).0, -1);
    assert!(rt.poisoned());
    assert!(panic_text(&rt.take_failure().unwrap()).contains("no colour"));
}

// A function's slot is its place in the build's answer table; the background's reserved slot is never one
#[test]
fn a_function_slot_is_never_the_backgrounds_the_spans_nor_the_adapters() {
    use crate::rt::function_slot;
    assert_eq!(function_slot(0), 0);
    assert_eq!(function_slot(u32::MAX as usize - 3), u32::MAX - 3);
    for n in [
        crate::app::ADAPTER as usize,
        crate::app::SPANS as usize,
        crate::app::BACKGROUND as usize,
        u32::MAX as usize + 1,
    ] {
        let p = std::panic::catch_unwind(|| function_slot(n)).unwrap_err();
        assert_eq!(
            panic_text(&p),
            "crymbleui: a function slot collides with the reserved ones (0xFFFF_FFFD to 0xFFFF_FFFF): at most 2^32 - 3 \
             functions in one build"
        );
    }
}

// A PANIC CAUGHT INSIDE A BUILD THAT LEFT AN ELEMENT OPEN - the app caught it around the element, around a composite,
// or a builder dropped while an argument panicked: the build fails, naming the innermost element left open and the
// composite it is in; a panic caught where no element is open costs the build nothing
crate::data! {
    // 0 panics before its element; 1 places a text, then a plain vstack inside its hstack panics
    struct Torn { at: u8 = 0 }
}

impl crate::Composite for Torn {
    fn build<S: 'static>(self, at: crate::Slot<'_, S>) -> crate::Placed<'_> {
        if self.at == 0 {
            panic!("the composite fails before its element");
        }
        at.hstack().children(|ui| {
            ui.text("in");
            ui.vstack()
                .children(|_| panic!("a plain element inside the composite fails"));
        })
    }
}

fn boom() -> String {
    panic!("an argument fails")
}

// where the app catches the panic: 0 around a composite that panics before its element, 1 around a plain hstack whose
// children panic, 2 around a plain flow whose child composite's plain vstack panics, 3 around a text whose argument
// panics, 4 around an unplaced element whose block panics, 5 around a recursive_grid whose row panics, 6 inside a
// vstack's children around a panic that opens nothing (no element left open)
struct Caught(u8);

impl App for Caught {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.vstack().children(|ui| {
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match self.0 {
                0 => ui.compose(Torn { at: 0 }),
                1 => ui.hstack().children(|ui| {
                    ui.text("x");
                    panic!("a plain element's block fails");
                }),
                2 => ui.flow().children(|ui| ui.compose(Torn { at: 1 })),
                3 => {
                    ui.text("x").id(boom());
                }
                4 => {
                    ui.unplaced(|ui| {
                        ui.text("u");
                        let _ = boom();
                    });
                }
                5 => ui.recursive_grid().rows(|g| {
                    g.row(|ui| {
                        ui.text("c");
                        let _ = boom();
                    })
                }),
                _ => {
                    let _ = boom();
                }
            }));
            assert!(caught.is_err());
            ui.text("after");
        });
    }
}

#[test]
fn a_caught_panic_that_left_an_element_open_fails_the_build_naming_the_innermost() {
    let named = [
        "`Torn`",
        "`hstack`",
        "`vstack`, in the composite `Torn`",
        "`text`",
        "`unplaced`",
        "`recursive_grid`",
    ];
    for (n, what) in named.iter().enumerate() {
        let rt = Runtime::new(Caught(n as u8));
        assert_eq!(fake::build(&rt), -1, "{n}: the build fails");
        let text = panic_text(&rt.take_failure().expect("its message"));
        assert_eq!(
            text,
            format!(
                "crymbleui: a panic left an element open: {what}; the app caught it, but a build cannot take back an \
                 element it began, so the build fails"
            ),
            "{n}"
        );
        assert!(rt.poisoned(), "{n}");
    }
    // nothing open where the panic was caught: the build goes on
    let rt = Runtime::new(Caught(6));
    assert_eq!(fake::build(&rt), 0);
    assert!(rt.take_failure().is_none());
}

// A BOUND WRITE TOLD WITH NO HANDLE WRITE BEHIND IT: the host tells a bound widget's edit while the app's code holds the
// state, during a call of the app that is no handle's write (here: the action's own call into the host, as any call of
// crymbleui may make a widget write its Source). The field is not written (the state is the action's), and the action
// that held the state fails the app by the guard's message - never silently dropped
#[derive(Default)]
struct Bound {
    name: String,
}

thread_local! {
    // what the action calls: the host's side of a call that makes the bound input write its value
    static DURING: std::cell::RefCell<Option<Box<dyn Fn()>>> = const { std::cell::RefCell::new(None) };
}

impl App for Bound {
    fn build(&self, ui: &mut Ui<Self>) {
        let name = ui.bind(|s: &mut Bound| &mut s.name);
        ui.vstack().children(|ui| {
            ui.button("go")
                .action(|_| DURING.with(|d| d.borrow().as_ref().expect("a call is set")()));
            ui.text_input().bind(name);
        });
    }
}

#[test]
fn a_bound_write_told_while_an_action_holds_the_state_without_a_handle_write_fails_the_app_by_name() {
    let rt = std::rc::Rc::new(Runtime::new(Bound::default()));
    assert_eq!(fake::build(&rt), 0);
    let inner = rt.clone();
    DURING.with(|d| {
        *d.borrow_mut() = Some(Box::new(move || {
            let mut v = Vec::new();
            "typed".to_string().put(&mut v);
            assert_eq!(
                inner.event(crate::binding::BOUND, &v),
                0,
                "told, and refused: no rebuild"
            );
        }))
    });
    let rc = fake::event(&rt, 0, &[]);
    DURING.with(|d| d.borrow_mut().take());
    assert_eq!(rc, -1, "the action fails");
    assert!(rt.poisoned(), "and poisons the app");
    assert_eq!(
        panic_text(&rt.take_failure().expect("the panic is kept")),
        "crymbleui: a bound widget's value was written while the app's code held the state: write the field (the \
         binding shows it)"
    );
    assert_eq!(rt.state().name, "", "the field is not written");
}
