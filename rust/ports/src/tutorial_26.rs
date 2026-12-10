// Tutorial 26: FlowLayout
// =======================
// Wrap-aware horizontal layout. Arranges children left-to-right and
// automatically wraps to the next row when they don't fit the available
// width. Think CSS flex-wrap, or a tag cloud that reflows on resize.
// Ported from crymbleui's `tutorials/tutorial-26.cr`.
//
// Key concepts:
// - `ui.flow().hspacing(..).vspacing(..).padding(..).children(|ui| ..)` wraps children
//   adaptively based on container width
// - Resize the window and watch the rows re-pack — no manual chunking
//   or fixed column counts
// - `.hspacing(..)` controls gap between items on the same row
// - `.vspacing(..)` controls gap between rows
//
// Run with: cargo run -p ports --bin port -- tutorial_26

use crymbleui::{App, Ui};

const TAGS: [&str; 21] = [
    "crystal",
    "ruby",
    "python",
    "rust",
    "go",
    "java",
    "c++",
    "typescript",
    "javascript",
    "elixir",
    "haskell",
    "scala",
    "kotlin",
    "swift",
    "lua",
    "perl",
    "ocaml",
    "clojure",
    "racket",
    "zig",
    "nim",
];

#[derive(Default)]
pub struct Tutorial26App {
    pub check_count: i32,
}

impl App for Tutorial26App {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 26: FlowLayout", 600, 400).children(|ui| {
            ui.vstack().padding(15.0).spacing(12.0).children(|ui| {
                ui.text("Resize the window — the tags below reflow automatically.").font_scale(1);

                // Plain flow of buttons. No chunking, no max-per-row — the flow
                // measures each child against the available width and wraps as needed.
                ui.flow().hspacing(8.0).vspacing(6.0).children(|ui| {
                    for tag in TAGS {
                        ui.button(tag).padding(4.0).action(|s| s.check_count += 1);
                    }
                });

                ui.text(format!("Clicks: {}", self.check_count)).font_scale(-1);

                ui.text("Mixed widths also wrap correctly:").font_scale(1);
                ui.flow().hspacing(8.0).vspacing(6.0).children(|ui| {
                    for s in [
                        "short",
                        "a somewhat longer chip",
                        "tiny",
                        "medium length",
                        "an even longer one that takes a lot of width",
                        "x",
                        "another",
                        "final entry",
                    ] {
                        ui.button(s).padding(4.0).action(|_| {});
                    }
                });
            });
        });
    }
}
