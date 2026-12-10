// The showcase in a window: `cargo run -p ports --bin showcase`
// On Windows a program of the GUI subsystem: started, it opens its window and no console beside it (the library makes
// the missing standard handles usable: a write to them goes nowhere)
#![cfg_attr(windows, windows_subsystem = "windows")]
fn main() -> Result<(), crymbleui::Error> {
    crymbleui::run(ports::showcase_demo::ShowcaseDemo::default)
}
