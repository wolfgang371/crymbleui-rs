// Any port in a window, by its name: `cargo run -p ports --bin port -- tutorial_05` (the names: `ports::each_port`).
// A console program on Windows too: it is started from a command line with a port's name, and an unknown name is
// reported on standard error.
use crymbleui::{App, Error};
use ports::Visit;

struct Open {
    name: String,
    ran: Option<Result<(), Error>>,
}

impl Visit for Open {
    fn port<A: App + Default>(&mut self, name: &'static str) {
        if name == self.name {
            self.ran = Some(crymbleui::run(A::default));
        }
    }
}

fn main() -> Result<(), Error> {
    let name = std::env::args().nth(1).unwrap_or_default();
    let mut open = Open { name, ran: None };
    ports::each_port(&mut open);
    open.ran.unwrap_or_else(|| {
        Err(Error::Runtime(format!(
            "no port is named {:?} (see ports::each_port)",
            open.name
        )))
    })
}
