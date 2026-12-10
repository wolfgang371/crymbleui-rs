// The todo app in a window, driving itself: from its start, timers (`after`) change it step by step as its buttons
// and its input would - Inc twice, a name typed, row b deleted, the done items shown - each step a rebuild in the
// window; the last step checks the state, prints it and quits (`quit`), and `run` returns. Then a second `run` is
// refused. With `--panic` a timer block panics instead: the window closes and the panic comes back to `main`; with
// `--panic-in-paint` a custom widget's paint does (its own small app: the todo app's gauge cannot fail).
//
//   cargo run -p ports --bin todo_drive [-- --panic | --panic-in-paint]
use crymbleui::{App, BoxConstraints, Color, Commands, CustomWidget, Error, Painter, Rect, Size, State, Ui};
use ports::todo::Todo;
use std::time::Duration;

const STEP: Duration = Duration::from_millis(250);

fn script(s: &mut State<'_, Todo>) {
    s.after(STEP, |s| {
        s.count += 1;
        s.after(STEP, |s| {
            s.count += 1;
            s.after(STEP, |s| {
                s.name = "Ann".into();
                s.after(STEP, |s| {
                    s.items.retain(|i| i.key != "b");
                    s.after(STEP, |s| {
                        s.show_done = !s.show_done;
                        s.after(STEP, |s| check_and_quit(s));
                    });
                });
            });
        });
    });
}

fn check_and_quit(s: &mut Todo) {
    let keys: String = s.items.iter().map(|i| i.key.as_str()).collect();
    println!(
        "todo_drive: count={} name={:?} show_done={} items={keys}",
        s.count, s.name, s.show_done
    );
    assert_eq!(
        (s.count, s.name.as_str(), s.show_done, keys.as_str()),
        (2, "Ann", true, "acdef")
    );
    s.quit();
}

fn panicking(s: &mut State<'_, Todo>) {
    s.after(STEP, |s| {
        s.count += 1;
        s.after(STEP, |_| panic!("todo_drive: a timer block panics on purpose"));
    });
}

crymbleui::data! {
    // A widget whose paint panics once it is armed
    struct Fuse { armed: bool = false }
}

impl CustomWidget for Fuse {
    fn measure(&self, c: BoxConstraints) -> Size {
        c.constrain(Size::new(60, 20))
    }
    fn paint(&self, b: Rect, p: &mut Painter) {
        assert!(!self.armed, "todo_drive: a custom widget's paint panics on purpose");
        p.fill_rect(Rect::new(0, 0, b.width, b.height), Color::new(0x30, 0x80, 0xff));
    }
}

// Its app: a timer arms the fuse (a rebuild, a repaint, the panic); should the window not quit, a later timer says so
#[derive(Default)]
struct Fused {
    armed: bool,
}

impl App for Fused {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Fused", 200, 80).children(|ui| {
            ui.custom(Fuse { armed: self.armed });
        });
    }
    fn start(s: &mut State<'_, Self>) {
        s.after(STEP, |s| s.armed = true);
        s.after(STEP * 8, |s| {
            println!("todo_drive: the window did not quit on the paint's panic");
            s.quit();
        });
    }
}

fn main() -> Result<(), Error> {
    if std::env::args().any(|a| a == "--panic-in-paint") {
        return crymbleui::run(Fused::default);
    }
    let drive = if std::env::args().any(|a| a == "--panic") {
        panicking
    } else {
        script
    };
    crymbleui::run(move || Todo {
        drive: Some(drive),
        ..Todo::default()
    })?;
    let again = crymbleui::run(Todo::default);
    assert!(matches!(again, Err(Error::Runtime(_))), "{again:?}");
    println!(
        "todo_drive: the window closed by itself; a second run: {}",
        again.unwrap_err()
    );
    Ok(())
}
