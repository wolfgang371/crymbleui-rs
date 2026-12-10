// Builds through the generated API, read back by the test decoder: required arguments, setters at their slots,
// unset arguments absent, children, leaves, merged overloads, rule-2 variants, a required block refused, action
// slots; the painter; and the golden bytes of the todo tree.

use super::decode::{Decoder, dump, panic_text, tree};
use crate::boundary::fake;
use crate::generator::Set;
use crate::{App, CheckState, Color, Painter, Rect, ScrollDirection, Ui, Vec2};

struct F(fn(&mut Ui<F>));
impl App for F {
    fn build(&self, ui: &mut Ui<Self>) {
        (self.0)(ui)
    }
}

fn text(f: fn(&mut Ui<F>)) -> String {
    tree(F(f)).0
}

#[test]
fn required_arguments_in_order_and_setters_at_their_slots() {
    assert_eq!(
        text(|ui| {
            ui.window("W", 420, 400).children(|ui| {
                ui.button("Inc")
                    .id("inc")
                    .font_scale(2)
                    .text_align(crate::TextAlign::Right)
                    .action(|_| {});
            });
        }),
        "window#14 \"W\" 420 400\n  button#16 \"Inc\" id=\"inc\" font_scale=2 text_align=TextAlign::Right &block=@0\n"
    );
}

#[test]
fn an_unset_argument_is_not_written() {
    let (t, bytes, _) = tree(F(|ui| {
        ui.text("a");
    }));
    assert_eq!(t, "text#15 \"a\"\n");
    // op 15, "a", end of arguments: nothing for the five optional parameters
    assert_eq!(bytes, [15, 0, 1, 0, 0, 0, b'a', 0xFF]);
}

#[test]
fn setters_in_the_order_given() {
    assert_eq!(
        text(|ui| {
            ui.text("a").padding(2).id("x");
        }),
        "text#15 \"a\" padding=2.0 id=\"x\"\n"
    );
}

#[test]
fn every_setter_kind() {
    assert_eq!(
        text(|ui| {
            ui.scroll_view()
                .direction(ScrollDirection::Both)
                .max_height(90)
                .keep_content_width(true)
                .children(|ui| {
                    ui.combo_box()
                        .items(&["a", "b"])
                        .text_background_colors(&[Color::new(1, 2, 3)])
                        .selected(1);
                    ui.split().ratios(&[0.25, 0.75]);
                    ui.menu_item("M").checked(false).check_state(CheckState::Checked);
                    ui.statusbar();
                });
        }),
        "scroll_view#3 direction=ScrollDirection::Both max_height=90.0 keep_content_width=true\n\
         \x20 combo_box#5 items=[\"a\", \"b\"] text_background_colors=[Color(r: 1, g: 2, b: 3, a: 255)] selected=1\n\
         \x20 split#41 ratios=[0.25, 0.75]\n\
         \x20 menu_item#33 \"M\" checked=false check_state=CheckState::Checked\n\
         \x20 statusbar#17\n"
    );
}

#[test]
fn children_nest_and_end() {
    let (t, bytes, _) = tree(F(|ui| {
        ui.vstack().children(|ui| {
            ui.hstack().children(|ui| {
                ui.text("a");
            });
            ui.text("b");
            ui.vstack();
        });
    }));
    assert_eq!(
        t,
        "vstack#0\n  hstack#1\n    text#15 \"a\"\n  text#15 \"b\"\n  vstack#0\n"
    );
    // vstack: op 0, end args, [hstack: op 1, end args, [text], end], [text], [vstack, empty], end
    let mut e = vec![0, 0, 0xFF, 1, 0, 0xFF, 15, 0, 1, 0, 0, 0, b'a', 0xFF, 0xFF, 0xFF];
    e.extend_from_slice(&[15, 0, 1, 0, 0, 0, b'b', 0xFF, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(bytes, e);
}

#[test]
fn rows_carry_their_cells_each_an_element_with_its_children() {
    let (t, bytes, n) = tree(F(|ui| {
        ui.recursive_grid().spacing(5.0).rows(|g| {
            g.row(|ui| {
                ui.button("A").action(|_| {});
                ui.vstack().children(|ui| {
                    ui.text("b1");
                    ui.text("b2");
                });
            });
            g.row(|ui| {
                ui.text("C");
                ui.recursive_grid().rows(|g| {
                    g.row(|ui| {
                        ui.button("D1").action(|_| {});
                    });
                    g.row(|ui| {
                        ui.button("D2").action(|_| {});
                    });
                });
            });
        });
    }));
    assert_eq!(
        t,
        "recursive_grid#13 spacing=5.0\n  [\n    [\n      button#16 \"A\" &block=@0\n      vstack#0\n        text#15 \"b1\"\n        \
         text#15 \"b2\"\n    ]\n    [\n      text#15 \"C\"\n      recursive_grid#13\n        [\n          [\n            \
         button#16 \"D1\" &block=@1\n          ]\n          [\n            button#16 \"D2\" &block=@2\n          ]\n        ]\n    \
         ]\n  ]\n"
    );
    assert_eq!(n, 3, "the cells' actions in build order");
    // op 13, spacing (slot 1) 5.0, end args; 2 rows; row 1: 2 cells (button, vstack with its two texts)
    let mut e = vec![13, 0, 1];
    e.extend_from_slice(&5.0f64.to_le_bytes());
    e.extend_from_slice(&[0xFF, 2, 0, 0, 0, 2, 0, 0, 0]);
    assert_eq!(bytes[..e.len()], e);
}

#[test]
fn rows_not_given_and_a_row_with_no_cell_are_written_empty() {
    let (t, bytes, _) = tree(F(|ui| {
        ui.recursive_grid();
    }));
    assert_eq!(t, "recursive_grid#13\n  [\n  ]\n");
    assert_eq!(bytes, [13, 0, 0xFF, 0, 0, 0, 0]);
    let (t, _, _) = tree(F(|ui| {
        ui.recursive_grid().rows(|g| g.row(|_| {}));
    }));
    assert_eq!(t, "recursive_grid#13\n  [\n    [\n    ]\n  ]\n");
}

#[test]
fn actions_take_slots_in_build_order() {
    let (t, _, n) = tree(F(|ui| {
        ui.button("a").action(|_| {});
        ui.text_input().action(|_, _| {});
        ui.button("b").action(|_| {});
        ui.menu_item("c");
    }));
    assert_eq!(
        t,
        "button#16 \"a\" &block=@0\ntext_input#23 &block=@1\nbutton#16 \"b\" &block=@2\nmenu_item#33 \"c\"\n"
    );
    assert_eq!(n, 3);
}

#[test]
fn a_merged_overload_is_the_one_covering_the_setters_given() {
    assert_eq!(
        text(|ui| {
            ui.text_input().placeholder("p").action(|_, _| {});
        }),
        "text_input#23 placeholder=\"p\" &block=@0\n"
    );
    assert_eq!(
        text(|ui| {
            ui.text_input().multiline(true).on_event(|_, _, _| {});
        }),
        "text_input#24 multiline=true on_event=@0\n"
    );
    // multiline is slot 13 in overload 23 and 15 in 24: the slot follows the overload chosen at the close
    assert_eq!(
        text(|ui| {
            ui.text_input().multiline(true).action(|_, _| {});
        }),
        "text_input#23 multiline=true &block=@0\n"
    );
    assert_eq!(
        text(|ui| {
            ui.text_input().value("v");
        }),
        "text_input#24 value=\"v\"\n"
    );
    assert_eq!(
        text(|ui| {
            ui.menu_item("m").action(|_| {});
        }),
        "menu_item#32 \"m\" &block=@0\n"
    );
    assert_eq!(
        text(|ui| {
            ui.menu_item("m").id("i");
        }),
        "menu_item#33 \"m\" id=\"i\"\n"
    );
    assert_eq!(
        text(|ui| {
            ui.combo_box().action(|_, _, _| {});
        }),
        "combo_box#4 &block=@0\n"
    );
}

#[test]
fn a_combination_no_overload_takes_is_refused_at_the_build_naming_both() {
    let rt = crate::app::Runtime::new(F(|ui| {
        ui.text_input().action(|_, _| {}).on_event(|_, _, _| {});
    }));
    assert_eq!(fake::build(&rt), -1);
    assert!(rt.poisoned());
    let msg = panic_text(&rt.take_failure().unwrap());
    assert!(
        msg.starts_with(
            "crymbleui: no overload of `text_input` takes .action with .on_event together; crymbleui has text_input(value"
        ),
        "{msg}"
    );
    assert!(msg.contains(") : TextInput (block: cb(Str)) and text_input("), "{msg}");
}

// `ui.button("x")` without its `.action`: crymbleui's button requires its block (the host refuses the stream too),
// so the build panics naming it; a rule-1 overload without a required block covers instead (`text_input().value(..)`)
#[test]
fn a_required_block_not_given_is_refused_at_the_build() {
    let rt = crate::app::Runtime::new(F(|ui| {
        ui.button("x").id("b");
    }));
    assert_eq!(fake::build(&rt), -1);
    assert!(rt.poisoned());
    let msg = panic_text(&rt.take_failure().unwrap());
    assert!(
        msg.starts_with("crymbleui: `button` needs .action: crymbleui's `button(label : str, "),
        "{msg}"
    );
    assert!(
        msg.ends_with("&block) : Button (block: cb())` requires its block"),
        "{msg}"
    );
}

#[test]
fn rule_two_variants_write_their_own_op() {
    assert_eq!(
        text(|ui| {
            ui.checkbox("a", true).id("x").action(|_| {});
            ui.checkbox("b", CheckState::Indeterminate).spacing(1).action(|_| {});
            ui.image("logo.png").tint(Color::new(1, 1, 1));
            ui.image(String::from("p"));
        }),
        "checkbox#20 \"a\" true id=\"x\" &block=@0\ncheckbox#21 \"b\" CheckState::Indeterminate spacing=1.0 &block=@1\n\
         image#18 \"logo.png\" tint=Color(r: 1, g: 1, b: 1, a: 255)\nimage#18 \"p\"\n"
    );
}

#[test]
fn the_painter_writes_the_emitters() {
    let mut p = Painter {
        enc: crate::rt::Encoder::default(),
    };
    p.fill_rect(Rect::new(0, 0, 10, 2), Color::new(0x20, 0x20, 0x20));
    p.draw_text("50%", Vec2::new(4, 2), Color::WHITE).font_scale(-1);
    p.draw_circle(Vec2::ZERO, 3, Color::WHITE);
    let d = dump();
    assert_eq!(
        Decoder::new(&d, &p.enc.buf).all(Set::Paint),
        "fill_rect#1 Rect(x: 0.0, y: 0.0, width: 10.0, height: 2.0) Color(r: 32, g: 32, b: 32, a: 255)\n\
         draw_text#3 \"50%\" Vec2(x: 4.0, y: 2.0) Color(r: 255, g: 255, b: 255, a: 255) font_scale=-1\n\
         draw_circle#11 Vec2(x: 0.0, y: 0.0) 3.0 Color(r: 255, g: 255, b: 255, a: 255)\n"
    );
}

#[test]
fn a_builder_dropped_while_unwinding_writes_nothing() {
    fn boom() -> &'static str {
        panic!("boom in an argument")
    }
    let rt = crate::app::Runtime::new(F(|ui| {
        ui.button("x").id(boom());
    }));
    assert_eq!(fake::build(&rt), -1);
    assert_eq!(panic_text(&rt.take_failure().unwrap()), "boom in an argument");
}

// The golden: the todo app (ports/src/todo.rs, the very file), its first build as bytes and as the
// decoded tree. A change of the encoding or of the generated API's wiring fails here first.
#[test]
fn the_todo_tree_is_golden() {
    let (t, bytes, n) = tree(crate::todo::Todo::default());
    let expect_tree = include_str!("../../tests/fixtures/todo.tree");
    assert_eq!(t, expect_tree, "the decoded todo tree");
    assert_eq!(n, 8, "Inc, Show done, the input, four visible x, the gauge");
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        hex,
        include_str!("../../tests/fixtures/todo.hex").trim(),
        "the todo tree's bytes"
    );
}

#[test]
fn an_image_by_its_source_or_by_its_path_the_two_overloads_of_one_method() {
    assert_eq!(
        text(|ui| {
            ui.image(crate::ImageSource::new("k", Some(&[0, 7]))).width(8.0);
            ui.image("p.png").tint(Color::new(1, 2, 3));
        }),
        "image#19 ImageSource(key: \"k\", bytes: bytes[0, 7]) width=8.0\nimage#18 \"p.png\" tint=Color(r: 1, g: 2, b: 3, a: 255)\n"
    );
}
