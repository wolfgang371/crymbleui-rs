// A worker's post where the other parts of the crate meet it, through the real library, headless (public API only): a
// post that switches the theme (the rebuild it asks reads the new one), one that writes while a drag is held (the
// rebuild under the held drag, which still drops), one whose write makes the next build fail by a caught panic (the
// posts of that tick have all run; the build fails by name; a post after it is dropped at the app's end, never run), a
// hover hook that starts a worker (its post runs at the next tick), and a post that reads the hovered widget and its
// user data (the live build's, as an action reads them).
#![forbid(unsafe_code)]

use crymbleui::testing::{self, Headless};
use crymbleui::{App, Commands, Composite, DragData, Placed, Slot, State, Theme, ThemeName, Ui};
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(10);

type Post = Box<dyn FnOnce(&mut State<'_, Mixed>) + Send>;

crymbleui::data! {
    // its build panics inside its element
    struct Bang { n: i32 = 0 }
}

impl Composite for Bang {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.vstack().children(|ui| {
            ui.text("lost");
            panic!("the composite fails")
        })
    }
}

#[derive(Default)]
struct Mixed {
    log: Vec<String>,
    n: i32,
    // the build catches a composite's panic (the build then fails by name)
    boom: bool,
    // the hover hook starts a worker (once)
    hover_spawns: bool,
    spawned: bool,
    // what a post read: the hovered widget's user data
    seen: Option<Option<String>>,
    // the serving worker's channels (the test's ends), and the workers to join
    asks: Option<Sender<Post>>,
    acks: Option<Receiver<()>>,
    workers: RefCell<Vec<JoinHandle<()>>>,
}

impl App for Mixed {
    fn build(&self, ui: &mut Ui<Self>) {
        let theme = Theme::current().name;
        ui.window("Mixed", 400, 300).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(format!("n {} {theme}", self.n)).id("n");
                ui.button("Save")
                    .id("save")
                    .user_data(&[("hover_text", "Save the file")])
                    .action(|_| {});
                ui.button("hire").action(|s| {
                    let (ask_tx, ask_rx) = channel::<Post>();
                    let (ack_tx, ack_rx) = channel();
                    let w = s.spawn(move |mb| {
                        for p in ask_rx {
                            mb.post(p);
                            let _ = ack_tx.send(());
                        }
                    });
                    s.workers.borrow_mut().push(w);
                    s.asks = Some(ask_tx);
                    s.acks = Some(ack_rx);
                });
                ui.draggable(Some(DragData::text("x"))).id("src").children(|ui| {
                    ui.text("drag me");
                });
                ui.drop_zone(&["text"])
                    .id("zone")
                    .on_drop(|s, _, _| s.log.push("dropped".into()))
                    .children(|ui| {
                        ui.text("Drop here");
                    });
                if self.boom {
                    let caught = catch_unwind(AssertUnwindSafe(|| ui.compose(Bang::default())));
                    assert!(caught.is_err());
                }
            });
        });
        ui.on_hover_change(|s| {
            if s.hover_spawns && !s.spawned {
                s.spawned = true;
                let w = s.spawn(|mb| mb.post(|s| s.log.push("from the hover's worker".into())));
                s.workers.borrow_mut().push(w);
            }
        });
    }
}

// The app with its serving worker
fn app() -> Headless<Mixed> {
    let mut ui = Headless::new(Mixed::default()).unwrap();
    ui.click("hire");
    ui
}

// The worker posts `f` (queued: it runs at the next tick)
fn post(ui: &Headless<Mixed>, f: impl FnOnce(&mut State<'_, Mixed>) + Send + 'static) {
    ui.state().asks.as_ref().unwrap().send(Box::new(f)).unwrap();
    ui.state().acks.as_ref().unwrap().recv().unwrap();
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

#[test]
fn a_post_that_switches_the_theme_and_writes_rebuilds_with_the_new_theme() {
    testing::run(|| {
        let mut ui = app();
        assert_eq!(ui.text("n"), "n 0 Light");
        post(&ui, |s| {
            Theme::set(ThemeName::Dark);
            assert_eq!(Theme::current().name, "Dark", "at once, as in an action");
            s.n += 1;
        });
        ui.advance(TICK);
        assert_eq!(ui.text("n"), "n 1 Dark");
    });
}

#[test]
fn a_post_that_writes_while_a_drag_is_held_rebuilds_under_it_and_the_drag_still_drops() {
    testing::run(|| {
        let mut ui = app();
        post(&ui, |s| s.n = 5);
        ui.hold("src", "zone");
        ui.advance(TICK);
        assert_eq!(ui.text("n"), "n 5 Light", "rebuilt while the drag is held");
        ui.release();
        assert_eq!(ui.state().log, ["dropped"], "the drag still drops");
    });
}

// The rule: the posts of a tick all run, in order, as the tick's work; the rebuild their writes ask follows the tick,
// and a build that fails (here by a caught panic that left an element open) fails the app as any build does. A post
// queued after that never runs: it is dropped with the app
#[test]
fn a_post_whose_write_fails_the_next_build_runs_with_its_tick_and_a_later_post_is_dropped() {
    testing::run(|| {
        let mut ui = app();
        let asks = ui.state().asks.clone().unwrap();
        let acks = ui.state_mut().acks.take().unwrap();
        let send = |f: Post| {
            asks.send(f).unwrap();
            acks.recv().unwrap();
        };
        send(Box::new(|s| s.boom = true));
        send(Box::new(|s| s.log.push("same tick".into())));
        let m = panic_text(catch_unwind(AssertUnwindSafe(|| ui.advance(TICK))).unwrap_err());
        assert_eq!(
            m,
            "crymbleui: a panic left an element open: `vstack`, in the composite `Bang`; the app caught it, but a build \
             cannot take back an element it began, so the build fails"
        );
        assert_eq!(
            ui.state().log,
            ["same tick"],
            "the tick's later post ran before the build"
        );
        let later = Arc::new(AtomicUsize::new(0));
        let counted = Counted(later.clone());
        send(Box::new(move |s| {
            let _c = &counted;
            s.log.push("never".into());
        }));
        assert!(
            catch_unwind(AssertUnwindSafe(|| ui.advance(TICK))).is_err(),
            "the failed app runs nothing more"
        );
        assert_eq!(later.load(Ordering::SeqCst), 0, "kept in the queue");
        drop(ui);
        assert_eq!(later.load(Ordering::SeqCst), 1, "dropped with the app, never run");
    });
}

struct Counted(Arc<AtomicUsize>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_hover_hook_that_starts_a_worker_gets_its_post_at_the_next_tick() {
    testing::run(|| {
        let mut ui = app();
        ui.state_mut().hover_spawns = true;
        ui.hover("save");
        let w = ui
            .state()
            .workers
            .borrow_mut()
            .pop()
            .expect("the hook started a worker");
        w.join().unwrap();
        assert!(ui.state().log.is_empty());
        ui.advance(TICK);
        assert_eq!(ui.state().log, ["from the hover's worker"]);
    });
}

#[test]
fn a_post_reads_the_hovered_widget_and_its_user_data() {
    testing::run(|| {
        let mut ui = app();
        ui.hover("save");
        post(&ui, |s| {
            let read = s.hovered_widget().map(|w| w.user_data("hover_text"));
            s.seen = Some(read.flatten());
        });
        ui.advance(TICK);
        assert_eq!(ui.state().seen, Some(Some("Save the file".to_string())));
        ui.hover("hire");
        post(&ui, |s| {
            s.seen = Some(s.hovered_widget().and_then(|w| w.user_data("hover_text")))
        });
        ui.advance(TICK);
        assert_eq!(ui.state().seen, Some(None), "a widget without user data");
    });
}
