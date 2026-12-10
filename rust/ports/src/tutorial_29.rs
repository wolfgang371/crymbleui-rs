// Tutorial 29: Testing it headless
// ================================
// A small to-do app and its use-case spec, which runs headless: no window, no pixels, no
// coordinates. The spec acts on widgets by id through the test Driver and reads what the user
// would see.
// Ported from crymbleui's `tutorials/tutorial-29.cr`.
//
// Key concepts:
// - Give every widget a user acts on an id: `testing::Headless` clicks, types and reads by it.
// - Derive an id from what the thing IS (here the item's number), never from its position or its
//   label: the spec's handles then survive removing the item above, or a rename.
//
// Run with: cargo run -p ports --bin port -- tutorial_29

use crymbleui::{App, State, Ui};

pub struct Item {
    pub number: i32,
    pub title: String,
    pub done: bool,
}

pub struct TodoApp {
    pub items: Vec<Item>,
    pub draft: String,
    pub next_number: i32,
}

impl Default for TodoApp {
    fn default() -> Self {
        TodoApp { items: Vec::new(), draft: String::new(), next_number: 1 }
    }
}

impl App for TodoApp {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 29: Testing it headless", 420, 320).children(|ui| {
            ui.vstack().spacing(8.0).padding(16.0).children(|ui| {
                ui.hstack().spacing(8.0).children(|ui| {
                    ui.text_input()
                        .value(&self.draft)
                        .placeholder("What needs doing?")
                        .width(260.0)
                        .id("new_title")
                        .action(|s, value| {
                            s.draft = value;
                        });
                    ui.button("Add").id("add").action(Self::add);
                });

                for item in &self.items {
                    // (the actions take the item's number, all of the item they read: an `i32` they copy)
                    let number = item.number;
                    ui.hstack().spacing(8.0).children(|ui| {
                        ui.checkbox(&item.title, item.done)
                            .id(format!("done_{number}"))
                            .action(move |s| Self::toggle(s, number));
                        ui.button("Remove").id(format!("remove_{number}")).action(move |s| Self::remove(s, number));
                    });
                }

                ui.text(format!("{} open", self.items.iter().filter(|item| !item.done).count())).id("open_count");
            });
        });
    }
}

// The original's private defs: each takes the state as an action hands it (`s`), so a branch that writes nothing
// (`add` with a blank draft) rebuilds nothing, as a Crystal method that calls no setter
impl TodoApp {
    fn add(s: &mut State<'_, Self>) {
        if s.draft.trim().is_empty() {
            return;
        }
        let item = Item { number: s.next_number, title: s.draft.trim().to_string(), done: false };
        s.items.push(item);
        s.next_number += 1;
        s.draft = String::new();
    }

    fn toggle(s: &mut State<'_, Self>, number: i32) {
        for i in s.items.iter_mut().filter(|i| i.number == number) {
            i.done = !i.done;
        }
    }

    fn remove(s: &mut State<'_, Self>, number: i32) {
        s.items.retain(|i| i.number != number);
    }
}
