//! Dev-only: crymbleui apps ported to Rust, compiled as a dependent compiles them (public API only; no `unsafe`: the
//! manifest forbids it for every target). `todo` is the README's todo app with its gauge (`gauge`, a custom widget);
//! `badges` an app of `badge`s, a custom widget that measures its text; `tutorial_*` are crymbleui's tutorials, each a
//! file that mirrors its Crystal original.
//!
//! Every app here is a PORT of the sweep (`tests/sweep.rs`): it is played by its steps file (`steps/<module>.steps`)
//! and compared with its original at every `snap`. Adding a port is its file, its steps file and its line below.

/// What visits every port: its module's name (its steps file's) and its app
pub trait Visit {
    /// One port: `name` is its module's (and its steps file's) name, `A` its app, started as `A::default()`
    fn port<A: crymbleui::App + Default>(&mut self, name: &'static str);
}

macro_rules! ports {
    ($($module:ident::$app:ident),* $(,)?) => {
        $(pub mod $module;)*

        /// Visit every port, in the order of the list
        pub fn each_port(visit: &mut impl Visit) {
            $(visit.port::<$module::$app>(stringify!($module));)*
        }
    };
}

/// What two windows' pixels (RGBA rows, `width` pixels a row) differ in: how many, and the box around them; None when
/// they are the same. The one comparer of the port sweep and the real-window check (`window_check`)
pub fn pixel_difference(expected: &[u8], got: &[u8], width: usize) -> Option<String> {
    if expected.len() != got.len() {
        return Some(format!(
            "the window's size: {} bytes, against {}",
            expected.len(),
            got.len()
        ));
    }
    let differ: Vec<usize> = (0..expected.len() / 4)
        .filter(|i| expected[i * 4..i * 4 + 4] != got[i * 4..i * 4 + 4])
        .collect();
    let (&first, &last) = (differ.first()?, differ.last()?);
    let xs = differ.iter().map(|i| i % width);
    let (x0, x1) = (xs.clone().min().unwrap(), xs.max().unwrap());
    let (y0, y1) = (first / width, last / width);
    Some(format!(
        "{} pixels differ, in x {x0}..={x1}, y {y0}..={y1}",
        differ.len()
    ))
}

/// The window's width, from a tree's first line (`window <width>x<height> ..`, `Headless::tree`: the window's size
/// now); 1 when the line says none
pub fn window_width(tree: &str) -> usize {
    let size = tree.strip_prefix("window ").and_then(|t| t.split_once('x'));
    size.and_then(|(w, _)| w.parse().ok()).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::{pixel_difference, window_width};

    // A blind comparer would pass the sweep and the real-window check alike
    #[test]
    fn pixel_difference_says_how_many_where_and_a_size_apart() {
        let frame: Vec<u8> = (0..3 * 2 * 4).map(|i| i as u8).collect(); // 3 x 2 pixels
        assert_eq!(pixel_difference(&frame, &frame, 3), None);
        let mut one = frame.clone();
        one[(3 + 2) * 4 + 1] ^= 1; // x 2, y 1: its green
        assert_eq!(
            pixel_difference(&frame, &one, 3).as_deref(),
            Some("1 pixels differ, in x 2..=2, y 1..=1")
        );
        let mut two = one.clone();
        two[3] ^= 1; // x 0, y 0: its alpha
        assert_eq!(
            pixel_difference(&frame, &two, 3).as_deref(),
            Some("2 pixels differ, in x 0..=2, y 0..=1")
        );
        assert_eq!(
            pixel_difference(&frame, &frame[..12], 3).as_deref(),
            Some("the window's size: 24 bytes, against 12")
        );
    }

    #[test]
    fn window_width_reads_the_trees_first_line() {
        assert_eq!(window_width("window 640x420 \"Prices\" quits 0\nWindow\n"), 640);
        assert_eq!(window_width("Window\n"), 1);
    }
}

// The custom widgets the ports place (no ports themselves)
pub mod badge;
pub mod gauge;

// An app of no original: the prices table fetched by a worker thread (a mailbox)
pub mod fetch;

// THE LIST of ports: `<module>::<App>`, one line each, in the order of the names
ports! {
    badges::Badges,
    bound_rows::BoundRows,
    checkbox_demo::CheckboxDemo,
    combo_box_demo::ComboBoxDemo,
    drag_drop_demo::DragDropDemo,
    expanded_demo::ExpandedDemo,
    handles::Handles,
    hello_world::HelloWorld,
    menubar_demo::MenuBarDemo,
    merged::Merged,
    multi_combo_box_demo::MultiComboBoxDemo,
    overlay_demo::OverlayDemo,
    panels_demo::PanelsDemo,
    prices::Prices,
    recursive_grid_demo::RecursiveGridDemo,
    scroll_view_demo::ScrollViewDemoApp,
    showcase_demo::ShowcaseDemo,
    statusbar_demo::StatusBarApp,
    sticky::Sticky,
    sticky_write::EditWrite,
    stress_panel_demo::StressPanelDemo,
    stress_test::StressTest,
    text_input_demo::TextInputDemo,
    todo::Todo,
    tutorial_01::HelloWorld,
    tutorial_02::ButtonDemo,
    tutorial_03::VStackDemo,
    tutorial_04::HStackDemo,
    tutorial_05::CounterApp,
    tutorial_06::CheckboxDemo,
    tutorial_07::TextInputDemo,
    tutorial_08::ComboBoxDemo,
    tutorial_09::ExpandedDemo,
    tutorial_10::ScrollViewDemo,
    tutorial_11::StylingDemo,
    tutorial_12::WindowPanelDemo,
    tutorial_13::MenuBarDemo,
    tutorial_14::PopupDemo,
    tutorial_15::StatusBarDemo,
    tutorial_16::FocusDemo,
    tutorial_17::ShortcutsDemo,
    tutorial_18::RecursiveGridDemo,
    tutorial_19::DragDropDemo,
    tutorial_20::LayersDemo,
    tutorial_21::CustomWidgetDemo,
    tutorial_22::Tutorial22App,
    tutorial_23::Tutorial23App,
    tutorial_24::Tutorial24App,
    tutorial_25::Tutorial25App,
    tutorial_26::Tutorial26App,
    tutorial_27::Tutorial27App,
    tutorial_28::Tutorial28App,
    tutorial_29::TodoApp,
    tutorial_30::ClockApp,
    virtual_matrix_demo::VirtualMatrixDemoApp,
}
