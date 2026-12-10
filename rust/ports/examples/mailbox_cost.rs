// What a mailbox costs, in instructions the GUI thread retires (crymbleui's counters), headless: one `advance` of
// 10 ms (crymbleui's clock; one pass of its timers) of a small app with no mailbox (its pass alone), with a worker
// holding a mailbox and posting nothing (an idle tick: the timer, the crossing, the count and the empty drain), and
// with one post that reads the state (one message's cost without a rebuild) or writes it (with its rebuild and frame).
// The worker posts and waits; the GUI thread's counters see none of its work. Run under `setarch -R`, pinned (`taskset`).
//
//   cargo run -p ports --example mailbox_cost [--release] [-- <samples>]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{App, Mailbox, State, Ui};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const TICK: Duration = Duration::from_millis(10);

fn stats(mut xs: Vec<u64>) -> (String, u64) {
    xs.sort_unstable();
    let median = xs[xs.len() / 2];
    (
        format!("min {}  median {median}  max {}", xs[0], xs[xs.len() - 1]),
        median,
    )
}

// The worker: posts a read (0) or a write (1) when asked, acks
type Ask = Sender<u8>;

#[derive(Default)]
struct Small {
    n: u64,
    worker: bool,
    asks: Option<Ask>,
    acks: Option<Receiver<()>>,
}

impl App for Small {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Mailbox cost", 300, 200).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text(format!("n {}", self.n)).id("n");
                ui.button("Inc").id("inc").action(|s| s.n += 1);
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        if !s.worker {
            return;
        }
        let (ask_tx, ask_rx) = channel::<u8>();
        let (ack_tx, ack_rx) = channel();
        s.spawn(move |mb: Mailbox<Small>| {
            for a in ask_rx {
                if a == 1 {
                    mb.post(|s| s.n += 1);
                } else {
                    mb.post(|s| {
                        std::hint::black_box(s.n);
                    });
                }
                ack_tx.send(()).unwrap();
            }
        });
        s.asks = Some(ask_tx);
        s.acks = Some(ack_rx);
    }
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(15);
    testing::run(move || {
        let all = |c: Counters| c.instructions.expect("no perf counters here");
        let mut medians = Vec::new();
        // 0 no mailbox, 1 an idle tick, 2 a post that reads, 3 a post that writes
        for arm in 0..4u8 {
            let mut ui = Headless::new(Small {
                worker: arm > 0,
                ..Small::default()
            })
            .expect("the app starts");
            let (mut passes, mut reads) = (Vec::new(), Vec::new());
            for i in 0..n + 2 {
                if arm >= 2 {
                    let st = ui.state();
                    st.asks.as_ref().unwrap().send(arm - 2).unwrap();
                    st.acks.as_ref().unwrap().recv().unwrap();
                }
                let a = ui.counters();
                let b = ui.counters();
                let read = all(b) - all(a);
                let a = ui.counters();
                ui.advance(TICK);
                let b = ui.counters();
                assert_eq!(
                    b.actions - a.actions,
                    u64::from(arm > 0),
                    "one tick a pass while a mailbox lives"
                );
                assert_eq!(b.builds - a.builds, u64::from(arm == 3), "a rebuild only after a write");
                if i >= 2 {
                    reads.push(read);
                    passes.push(all(b) - all(a) - read);
                }
            }
            let (p, m) = stats(passes);
            println!(
                "advance 10 ms, {}: {n} samples",
                [
                    "no mailbox",
                    "a worker, nothing posted (idle tick)",
                    "one post that reads",
                    "one post that writes"
                ][arm as usize]
            );
            println!("  advance                         instructions {p}");
            println!("  two counter reads (subtracted)  instructions {}", stats(reads).0);
            medians.push(m);
            drop(ui);
        }
        let d = |i: usize, j: usize| medians[i] as i64 - medians[j] as i64;
        println!(
            "medians: an idle tick {} over no mailbox (x100 per idle second); one message that reads {} over an idle tick, \
             one that writes {} (its rebuild and frame)",
            d(1, 0),
            d(2, 1),
            d(3, 1)
        );
    });
}
