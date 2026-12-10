// BoundRows: the proof of two-way binding (no original of crymbleui binds), against its Crystal twin
// `host/spec/twins/bound_rows.cr` (Sources the app keeps): a form whose two inputs (one binding), checkbox and combo
// box are bound to the state's fields, and a list whose rows (ids row_<key>) each bind an input to the row's own
// value; a timer rotates the rows, inserts one and removes one, in turn, every second. An edit writes its field at once
// and rebuilds nothing: what the build computes from a field (the greeting) shows at the next rebuild (Inc).
//
// Run with: cargo run -p ports --bin port -- bound_rows

use crymbleui::{App, Commands, State, Ui};
use std::time::Duration;

pub struct BoundRows {
    pub name: String,
    pub done: bool,
    pub pick: i32,
    // each row's key and its value
    pub rows: Vec<(String, String)>,
    pub ticks: i32,
    pub count: i32,
}

impl Default for BoundRows {
    fn default() -> Self {
        BoundRows {
            name: String::new(),
            done: false,
            pick: 1,
            rows: ["a", "b", "c"].iter().map(|k| (k.to_string(), format!("v{k}"))).collect(),
            ticks: 0,
            count: 0,
        }
    }
}

impl BoundRows {
    // each second in turn: the first row moves to the end, a new row comes second, the first row leaves
    fn tick(&mut self) {
        self.ticks += 1;
        match self.ticks % 3 {
            1 => self.rows.rotate_left(1),
            2 => {
                let k = format!("n{}", self.ticks);
                self.rows.insert(1, (k.clone(), format!("v{k}")));
            }
            _ => {
                self.rows.remove(0);
            }
        }
    }
}

impl App for BoundRows {
    fn start(s: &mut State<'_, Self>) {
        s.every(Duration::from_secs(1), |s| s.tick());
    }

    fn build(&self, ui: &mut Ui<Self>) {
        let name = ui.bind(|s| &mut s.name);
        let done = ui.bind(|s| &mut s.done);
        let pick = ui.bind(|s| &mut s.pick);
        ui.window("Bound rows", 420, 360).children(|ui| {
            ui.vstack().id("main").spacing(6.0).children(|ui| {
                ui.text(format!("Hello, {} ({}, {}, {})", self.name, self.count, self.done, self.pick))
                    .id("hello");
                ui.text_input().bind(name).id("name").placeholder("Name");
                ui.text_input().bind(name).id("echo").placeholder("Echo");
                ui.hstack().spacing(6.0).children(|ui| {
                    ui.checkbox("Done", done).id("done");
                    ui.combo_box_items(&["a", "b", "c"], pick).id("pick");
                    ui.button("Inc").id("inc").action(|s| s.count += 1);
                });
                ui.vstack().id("list").spacing(2.0).children(|ui| {
                    for (i, (k, _)) in self.rows.iter().enumerate() {
                        let value = ui.bind(move |s: &mut Self| &mut s.rows[i].1);
                        ui.hstack().id(format!("row_{k}")).spacing(4.0).children(|ui| {
                            ui.text(k);
                            ui.text_input().bind(value).id(format!("in_{k}")).width(120.0);
                        });
                    }
                });
            });
        });
    }
}
