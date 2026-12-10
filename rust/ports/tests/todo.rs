// The todo app end to end: driven headless through the real boundary, as a user drives it (click by target, read
// what is shown, type, delete a row, toggle the checkbox), several tests on the one runtime of this process. Its
// comparison with its Crystal twin (host/spec/twins/todo.cr) is the port sweep's (tests/sweep.rs, steps/todo.steps).

use crymbleui::testing::{self, Headless};
use ports::todo::{Todo, ids};

fn todo() -> Headless<Todo> {
    Headless::new(Todo::default()).expect("the todo app starts")
}

#[test]
fn it_starts_with_what_its_state_says() {
    testing::run(|| {
        let ui = todo();
        assert_eq!(ui.text(ids::COUNT), "Count: 0");
        assert_eq!(ui.text(ids::HELLO), "Hello, nobody");
        assert!(!ui.checked(ids::SHOW_DONE));
        let shown: Vec<bool> = "abcdef"
            .chars()
            .map(|k| ui.present(&ids::row(&k.to_string())))
            .collect();
        assert_eq!(shown, [true, false, true, true, false, true], "done items hidden");
    });
}

#[test]
fn inc_counts_and_the_state_follows() {
    testing::run(|| {
        let mut ui = todo();
        ui.click(ids::INC);
        ui.click(ids::INC);
        assert_eq!(ui.text(ids::COUNT), "Count: 2");
        assert_eq!(ui.state().count, 2);
    });
}

#[test]
fn typing_a_name_greets_it() {
    testing::run(|| {
        let mut ui = todo();
        ui.type_text(ids::NAME, "Ann");
        assert_eq!(ui.text(ids::NAME), "Ann");
        assert_eq!(ui.text(ids::HELLO), "Hello, Ann");
        assert_eq!(ui.state().name, "Ann");
    });
}

#[test]
fn x_deletes_its_row() {
    testing::run(|| {
        let mut ui = todo();
        ui.click(&ids::del("c"));
        assert!(!ui.present(&ids::row("c")));
        assert!(ui.present(&ids::row("d")));
        let keys: Vec<String> = ui.state().items.iter().map(|i| i.key.clone()).collect();
        assert_eq!(keys, ["a", "b", "d", "e", "f"]);
    });
}

#[test]
fn the_checkbox_shows_and_hides_the_done_items() {
    testing::run(|| {
        let mut ui = todo();
        ui.click(ids::SHOW_DONE);
        assert!(ui.checked(ids::SHOW_DONE));
        assert!(ui.present(&ids::row("b")) && ui.present(&ids::row("e")));
        ui.click(ids::SHOW_DONE);
        assert!(!ui.checked(ids::SHOW_DONE));
        assert!(!ui.present(&ids::row("b")));
    });
}

#[test]
fn a_change_from_the_test_rebuilds_and_every_act_builds_once() {
    testing::run(|| {
        let mut ui = todo();
        let start = ui.counters().builds;
        ui.state_mut().count = 41;
        assert_eq!(ui.text(ids::COUNT), "Count: 41");
        ui.click(ids::INC);
        assert_eq!(ui.text(ids::COUNT), "Count: 42");
        let c = ui.counters();
        assert_eq!((c.builds - start, c.actions), (2, 1), "{c:?}");
    });
}

#[test]
fn a_row_scrolled_out_of_view_is_not_clicked() {
    testing::run(|| {
        let mut ui = todo();
        ui.click(ids::SHOW_DONE);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ui.click(&ids::del("f"))));
        let message = r.expect_err("refused").downcast::<String>().expect("a message");
        assert!(
            message.contains("del_f: its centre") && message.contains("shows"),
            "{message}"
        );
        assert_eq!(ui.state().items.len(), 6, "nothing deleted");
        ui.wheel(ids::LIST, -10.0);
        assert!(ui.scroll_y(ids::LIST) > 0.0);
        ui.click(&ids::del("f"));
        assert!(!ui.present(&ids::row("f")));
    });
}
