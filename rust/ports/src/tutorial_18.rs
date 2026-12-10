// Tutorial 18: RecursiveGrid
// ============================
// 2D grid layout with array-based DSL.
// Ported from crymbleui's `tutorials/tutorial-18.cr`.
//
// Key concepts:
// - `ui.recursive_grid().rows(|g| ..)` where each row (`g.row(|ui| ..)`) is array of widgets
// - Nested grids auto-span: cell with 2-row subgrid spans 2 rows
// - `.spacing(..)`: gap between cells
// - Great for forms and tabular layouts
//
// Syntax:
//   ui.recursive_grid().rows(|g| {
//       g.row(|ui| { widget; widget; }); // Row 1
//       g.row(|ui| { widget; widget; }); // Row 2
//   });
//
// Run with: cargo run -p ports --bin port -- tutorial_18

use crymbleui::{App, Ui};

#[derive(Default)]
pub struct RecursiveGridDemo;

impl App for RecursiveGridDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("RecursiveGrid Demo", 500, 350).children(|ui| {
            ui.vstack().spacing(20.0).padding(20.0).children(|ui| {
                ui.text("Simple 2x2 grid:");

                ui.recursive_grid().spacing(5.0).rows(|g| {
                    g.row(|ui| {
                        ui.button("A").action(|_| {});
                        ui.button("B").action(|_| {});
                    });
                    g.row(|ui| {
                        ui.button("C").action(|_| {});
                        ui.button("D").action(|_| {});
                    });
                });

                ui.text("Grid with nested subgrid (A spans 2 rows):");

                ui.recursive_grid().spacing(5.0).rows(|g| {
                    g.row(|ui| {
                        ui.button("A").padding(20.0).action(|_| {});
                        ui.recursive_grid().spacing(3.0).rows(|g| {
                            g.row(|ui| {
                                ui.button("B1").action(|_| {});
                            });
                            g.row(|ui| {
                                ui.button("B2").action(|_| {});
                            });
                        });
                    });
                });
            });
        });
    }
}
