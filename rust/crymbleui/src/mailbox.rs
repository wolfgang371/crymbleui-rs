//! Worker threads through a mailbox: [`State::spawn`] starts a thread with a [`Mailbox`], whose [`post`](Mailbox::post)
//! hands a closure over the state back to the GUI thread. Nothing crosses from a worker into crymbleui: a post is
//! pushed onto the app's queue and returns; the GUI thread drains the queue in a 10 ms `every` (crymbleui's timer,
//! [`Commands::every`]) that runs only while a mailbox lives off the GUI thread.
#![forbid(unsafe_code)]

use crate::app::{State, Timer, Timers};
use crate::{App, Commands};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often the GUI thread drains the queue while a mailbox lives
const TICK: Duration = Duration::from_millis(10);

type Post<A> = Box<dyn FnOnce(&mut State<'_, A>) + Send>;

// The app's queue, and whether its app ended (a post then is dropped)
struct Inbox<A> {
    posts: VecDeque<Post<A>>,
    closed: bool,
}

type Queue<A> = Arc<Mutex<Inbox<A>>>;

// The lock: a panic never happens while it is held (a push, a take), so a poisoned one holds a whole queue
fn lock<A>(q: &Queue<A>) -> MutexGuard<'_, Inbox<A>> {
    q.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A way back to the GUI thread from a worker thread ([`State::spawn`]): [`post`](Mailbox::post) a closure, and it
/// runs on the GUI thread with the app's state, as an action does. `Send + Clone`: clone it for another thread. It is
/// the one thing of the app a worker holds - a [`Handle`](crate::Handle), a [`Timer`], the [`Ui`](crate::Ui) or the
/// state itself cannot move into a worker (a compile error).
///
/// While any mailbox of an app lives, the app's GUI thread looks into it every 10 ms: an app with no worker pays
/// nothing, one with a worker 100 short ticks a second (no frame is drawn when nothing came, and a matrix's spans are
/// not asked again for such a tick; the window loop sleeps
/// until the next tick instead of waiting for input, so input too waits up to 10 ms). Once the last mailbox has
/// dropped, the next tick stops; a mailbox kept for the app's life (in a worker that runs as long, or a clone stored in
/// the state) keeps the ticks for that long. The queue has no bound (a worker that posts faster than the ticks run its
/// posts grows it); a post that panics fails the app, and the posts after it in its tick are dropped, never run.
///
/// ```
/// use crymbleui::{App, Mailbox, State, Ui};
/// #[derive(Default)]
/// struct Prices { rows: Vec<f64>, loading: bool }
/// fn fetch() -> Vec<f64> { (0..1000).map(f64::from).collect() } // slow work, off the GUI thread
/// impl App for Prices {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.window("Prices", 300, 120).children(|ui| {
///             ui.text(format!("{} rows{}", self.rows.len(), if self.loading { ", loading" } else { "" }));
///             ui.button("Load").action(|s| {
///                 s.loading = true;
///                 s.spawn(move |mb: Mailbox<Prices>| {
///                     let rows = fetch();
///                     mb.post(move |s| {
///                         s.rows = rows;
///                         s.loading = false;
///                     });
///                 });
///             });
///         });
///     }
/// }
/// ```
pub struct Mailbox<A> {
    queue: Queue<A>,
}

impl<A> Clone for Mailbox<A> {
    fn clone(&self) -> Self {
        Mailbox {
            queue: self.queue.clone(),
        }
    }
}

impl<A> std::fmt::Debug for Mailbox<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Mailbox")
    }
}

impl<A: 'static> Mailbox<A> {
    /// Hand `f` to the GUI thread: it runs there at the next tick (within 10 ms of crymbleui's clock and the loop's
    /// pass), with the state as an action gets it - a write rebuilds, `s.quit()` quits, a panic fails the app as an
    /// action's does. Posts run in the order they were made (of one thread; of several, in the order they got in), each
    /// once. `post` itself only queues and returns, on any thread. Once the app ended, `f` is dropped here and never
    /// runs.
    pub fn post(&self, f: impl FnOnce(&mut State<'_, A>) + Send + 'static) {
        let f: Post<A> = Box::new(f);
        let mut inbox = lock(&self.queue);
        if inbox.closed {
            drop(inbox);
            drop(f);
        } else {
            inbox.posts.push_back(f);
        }
    }
}

#[cfg(test)]
impl<A> Mailbox<A> {
    /// Whether the queue's lock is held now (a destructor run under it would see it held)
    pub(crate) fn held(&self) -> bool {
        self.queue.try_lock().is_err()
    }
}

/// An app's mailbox as its command space keeps it: the queue, and the timer of the tick that drains it
pub(crate) struct Mail<A> {
    queue: Queue<A>,
    timer: Option<Timer>,
}

impl<A> Drop for Mail<A> {
    // The app ended (or no mailbox is left): the queue is closed, the posts in it dropped (outside the lock)
    fn drop(&mut self) {
        let posts = {
            let mut inbox = lock(&self.queue);
            inbox.closed = true;
            std::mem::take(&mut inbox.posts)
        };
        drop(posts);
    }
}

impl<S: 'static> Timers<S> {
    /// A mailbox of this app: of its queue, whose tick `start` starts (`every`) when none runs
    pub(crate) fn mailbox(&self, start: impl FnOnce() -> Timer) -> Mailbox<S> {
        if let Some(m) = &*self.mail.borrow() {
            return Mailbox { queue: m.queue.clone() };
        }
        let queue: Queue<S> = Arc::new(Mutex::new(Inbox {
            posts: VecDeque::new(),
            closed: false,
        }));
        let mut mail = Mail {
            queue: queue.clone(),
            timer: None,
        };
        mail.timer = Some(start());
        *self.mail.borrow_mut() = Some(mail);
        Mailbox { queue }
    }

    /// The tick's work: the posts queued now, taken. It reads how many mailboxes live FIRST, then drains, and stops its
    /// own timer (`cancel`) only when none but the app's own was left: a worker's last post precedes the drop of its
    /// last mailbox, which precedes the count read here (the read sees the count lowered only after it happened), so
    /// that post is in this drain. Draining first would lose a post made between the drain and the count
    pub(crate) fn collect(&self, cancel: impl FnOnce(Timer)) -> VecDeque<Post<S>> {
        let mut mail = self.mail.borrow_mut();
        let Some(m) = mail.as_mut() else {
            return VecDeque::new();
        };
        let others = Arc::strong_count(&m.queue) - 1;
        #[cfg(test)]
        between::run();
        let posts = std::mem::take(&mut lock(&m.queue).posts);
        if others == 0 {
            let mut gone = mail.take().expect("the mail just read");
            drop(mail);
            if let Some(t) = gone.timer.take() {
                cancel(t);
            }
        }
        posts
    }

    /// The tick's slot while one runs
    #[cfg(test)]
    pub(crate) fn tick_slot(&self) -> Option<u32> {
        self.mail
            .borrow()
            .as_ref()
            .and_then(|m| m.timer.as_ref())
            .map(|t| t.slot)
    }
}

/// The tick: the posts queued now, run in order on the state as the tick's own work (stopping the tick with `cancel`
/// when no mailbox is left, before any post runs: a post that spawns again starts a new one). A tick that found none
/// ran none of the app's code, and its event says so (`idle_tick`: the host keeps its matrices' span memos)
pub(crate) fn tick_with<A: 'static>(s: &mut State<'_, A>, cancel: fn(Timer)) {
    let posts = crate::rt::space::<A, _>(|t, _| {
        let posts = t.collect(cancel);
        t.idle_tick.set(posts.is_empty());
        posts
    });
    for post in posts {
        post(s);
    }
}

fn tick<A: App>(s: &mut State<'_, A>) {
    tick_with(s, Timer::cancel)
}

impl<A: App> State<'_, A> {
    /// Start a worker thread running `work` with a [`Mailbox`] of this app (std's `thread::spawn`; its `JoinHandle`
    /// answers what `work` returns, or its panic). From the app's code with a state - an action, [`App::start`], a
    /// command block, a hook, a post -, never inside `build`.
    ///
    /// What a worker may touch: what it was given (moved in: `Send` values), and the mailbox. Not the state, a
    /// [`Handle`](crate::Handle), a [`Timer`], the [`Ui`](crate::Ui) - none of them can move into it (a compile error) -,
    /// and nothing of crymbleui, which runs on the GUI thread only: a call (`local_time`, `Theme::current`,
    /// `measure_text`, `quit`) and a command with a block (`after`, `every`) panic on a worker, naming the thread; the
    /// reads that answer an `Option` (`find`, `root`, `hovered_widget`) answer `None` there. Everything that reads or
    /// changes the app goes through [`post`](Mailbox::post). A worker's panic is its thread's: the app runs on, `join`
    /// answers it.
    ///
    /// ```
    /// use crymbleui::{App, Mailbox, State, Ui};
    /// #[derive(Default)]
    /// struct Sum { total: u64 }
    /// impl App for Sum {
    ///     fn build(&self, ui: &mut Ui<Self>) {
    ///         ui.window("Sum", 200, 80).children(|ui| {
    ///             ui.text(format!("{}", self.total));
    ///         });
    ///     }
    ///     fn start(s: &mut State<'_, Self>) {
    ///         let n = 1_000_000u64;
    ///         s.spawn(move |mb: Mailbox<Sum>| {
    ///             let total = (1..=n).sum();
    ///             mb.post(move |s| s.total = total);
    ///         });
    ///     }
    /// }
    /// ```
    pub fn spawn<T: Send + 'static>(&self, work: impl FnOnce(Mailbox<A>) -> T + Send + 'static) -> JoinHandle<T> {
        let mb = crate::rt::space::<A, _>(|t, _| t.mailbox(|| self.every(TICK, tick::<A>)));
        std::thread::spawn(move || work(mb))
    }
}

/// What a unit test runs inside `collect` between the count read and the drain: a worker's last post and drop there
#[cfg(test)]
pub(crate) mod between {
    use std::cell::RefCell;

    thread_local! {
        static HOOK: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    }

    pub(crate) fn set(f: impl FnOnce() + 'static) {
        HOOK.with(|h| *h.borrow_mut() = Some(Box::new(f)));
    }

    pub(super) fn run() {
        if let Some(f) = HOOK.with(|h| h.borrow_mut().take()) {
            f()
        }
    }
}
