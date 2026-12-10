// ports/src/todo.rs (`unsafe_code` forbidden for every target of `ports`). The README's todo app, its gauge a custom
// widget written in Rust (gauge.rs).
use crate::gauge::Gauge;
use crymbleui::{App, State, Ui};
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub title: String,
    pub done: bool,
}
pub struct Todo {
    pub count: i32,
    pub show_done: bool,
    pub name: String,
    pub level: f64,
    pub gauge_size: f64,
    pub items: Vec<Item>,
    pub clicks: Vec<f64>,
    // What runs when the app starts (a self-driving variant asks for its timers there); none in the app itself
    pub drive: Option<fn(&mut State<'_, Todo>)>,
}
pub mod ids {
    // MAIN, COUNT, INC, G, SHOW_DONE, NAME, HELLO, LIST alike
    pub const MAIN: &str = "main";
    pub const COUNT: &str = "count";
    pub const INC: &str = "inc";
    pub const G: &str = "g";
    pub const SHOW_DONE: &str = "show_done";
    pub const NAME: &str = "name";
    pub const HELLO: &str = "hello";
    pub const LIST: &str = "list";
    pub fn row(key: &str) -> String {
        format!("row_{key}")
    }
    pub fn del(key: &str) -> String {
        format!("del_{key}")
    }
}
impl App for Todo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Todo", 420, 400).children(|ui| {
            ui.vstack().id(ids::MAIN).spacing(6).children(|ui| {
                ui.text(format!("Count: {}", self.count)).id(ids::COUNT);
                ui.hstack().children(|ui| {
                    ui.button("Inc").id(ids::INC).action(|s| s.count += 1);
                    ui.checkbox("Show done", self.show_done)
                        .id(ids::SHOW_DONE)
                        .action(|s| s.show_done = !s.show_done);
                });
                ui.text_input()
                    .value(&self.name)
                    .id(ids::NAME)
                    .placeholder("Name")
                    .action(|s, v| s.name = v);
                let hello = if self.name.is_empty() {
                    "Hello, nobody".into()
                } else {
                    format!("Hello, {}", self.name)
                };
                ui.text(hello).id(ids::HELLO);
                ui.scroll_view().id(ids::LIST).max_height(90).children(|ui| {
                    ui.vstack().spacing(2).children(|ui| {
                        for item in self.items.iter().filter(|i| self.show_done || !i.done) {
                            let key = item.key.clone();
                            ui.hstack().id(ids::row(&item.key)).children(|ui| {
                                ui.text(&item.title);
                                ui.button("x")
                                    .id(ids::del(&item.key))
                                    .action(move |s| s.items.retain(|i| i.key != key));
                            });
                        }
                    });
                });
                let level = self.level;
                ui.custom(Gauge {
                    value: self.level,
                    size: self.gauge_size,
                    ..Gauge::default()
                })
                .id(ids::G)
                .action(move |s| s.clicks.push(level));
            });
        });
    }

    fn start(s: &mut State<'_, Self>) {
        if let Some(drive) = s.drive {
            drive(s)
        }
    }
}

// The state the app starts with
impl Default for Todo {
    fn default() -> Self {
        let items = ('a'..='f').enumerate().map(|(i, k)| Item {
            key: k.to_string(),
            title: format!("Item {}", k.to_ascii_uppercase()),
            done: i % 3 == 1,
        });
        Todo {
            count: 0,
            show_done: false,
            name: String::new(),
            level: 0.25,
            gauge_size: 1.0,
            items: items.collect(),
            clicks: Vec::new(),
            drive: None,
        }
    }
}
