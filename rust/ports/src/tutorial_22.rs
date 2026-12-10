// Tutorial 22: VirtualMatrix with Sticky Headers
// ================================================
// VirtualMatrix widget with arbitrary sized matrix, arbitrary cell widgets and fully flexible automatic sticky headers
//
// Grouped hierarchical headers: level 0 spans 4, level 1 spans 2 data cells.
// Ported from crymbleui's `tutorials/tutorial-22.cr`.
// Run with: cargo run -p ports --bin port -- tutorial_22

use crymbleui::{Alignment, App, Color, Grid, State, TextInputMode, Ui};
use std::cell::RefCell;
use std::collections::HashMap;

pub struct TutorialAdapter {
    data_rows: usize,
    total_rows: usize,
    total_cols: usize,
    // an edit written back without a state write, as the original's hash keeps it
    data: RefCell<HashMap<(usize, usize), String>>,
}

impl TutorialAdapter {
    fn new(data_rows: usize, data_cols: usize) -> Self {
        TutorialAdapter {
            data_rows,
            total_rows: 2 + data_rows,
            total_cols: 2 + data_cols,
            data: RefCell::new(HashMap::new()),
        }
    }

    // the original's `@data[{row, col}]`: a Hash whose default block stores the default value on first read
    fn data(&self, row: usize, col: usize) -> String {
        let mut data = self.data.borrow_mut();
        data.entry((row, col)).or_insert_with(|| default_value(row, col)).clone()
    }
}

impl Grid<Tutorial22App> for TutorialAdapter {
    fn row_count(&self) -> usize {
        self.total_rows
    }

    fn col_count(&self) -> usize {
        self.total_cols
    }

    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        ((2..self.total_rows).chain([1, 0]).collect(), (2..self.total_cols).chain([1, 0]).collect())
    }

    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        (
            (0..self.total_rows).map(|r| if r < 2 { 1.5 } else { 1.0 }).collect(),
            (0..self.total_cols).map(|c| if c < 2 { 3.0 } else { 5.0 }).collect(),
        )
    }

    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        if row < 2 && col < 2 {
            ((row, 0), (row, 1))
        } else if col < 2 && row >= 2 {
            let span = if col == 0 { 4 } else { 2 };
            let start = 2 + ((row - 2) / span) * span;
            ((start, col), (start + span - 1, col))
        } else if row < 2 && col >= 2 {
            let span = if row == 0 { 4 } else { 2 };
            let start = 2 + ((col - 2) / span) * span;
            ((row, start), (row, start + span - 1))
        } else {
            ((row, col), (row, col))
        }
    }

    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<Tutorial22App>) {
        let white = Color { r: 255, g: 255, b: 255, a: 255 };
        if row < 2 && col < 2 {
            ui.text(self.data(row, col)).background_color(white).padding(4.0);
            return;
        }
        if col < 2 {
            ui.text(self.data(row, col))
                .color(Color { r: 60, g: 90, b: 180, a: 255 })
                .background_color(white)
                .padding(4.0);
            return;
        }
        if row < 2 {
            ui.text(self.data(row, col))
                .color(Color { r: 180, g: 100, b: 40, a: 255 })
                .background_color(white)
                .padding(4.0);
            return;
        }
        if row == 10 && col == 5 {
            ui.checkbox("Check", false).background_color(white).action(|_| {});
            return;
        }
        if row == 11 && col == 5 {
            ui.button("Click").action(|s| s.checked = !s.checked);
            return;
        }
        ui.text_input()
            .value(self.data(row, col))
            .mode(TextInputMode::QuickEntry)
            .action(move |s, v| {
                s.adapter.data.borrow_mut().insert((row, col), v);
            });
    }
}

fn default_value(row: usize, col: usize) -> String {
    if row < 2 && col < 2 {
        return String::new();
    }
    if col < 2 {
        return format!("r{}{}", col + 1, idx_letter((row - 2) / if col == 0 { 4 } else { 2 }));
    }
    if row < 2 {
        return format!("c{}{}", row + 1, idx_letter((col - 2) / if row == 0 { 4 } else { 2 }));
    }
    format!("({},{})", row - 2, col - 2)
}

fn idx_letter(i: usize) -> String {
    let mut r = "a".to_string();
    for _ in 0..i {
        r = succ(&r);
    }
    r
}

// Crystal's `String#succ` over lowercase letters: the last letter's next, "z" carrying into a new "a"
fn succ(s: &str) -> String {
    let mut b = s.as_bytes().to_vec();
    for i in (0..b.len()).rev() {
        if b[i] < b'z' {
            b[i] += 1;
            return String::from_utf8(b).unwrap();
        }
        b[i] = b'a';
    }
    b.insert(0, b'a');
    String::from_utf8(b).unwrap()
}

pub struct Tutorial22App {
    grid_size: usize,
    checked: bool,
    adapter: TutorialAdapter,
}

impl Default for Tutorial22App {
    fn default() -> Self {
        Tutorial22App {
            grid_size: 100,
            checked: false,
            adapter: TutorialAdapter::new(100, 100),
        }
    }
}

impl Tutorial22App {
    // the original's `build` makes the adapter again when the size changed; `build` reads only, so the action that
    // writes the size does it after the write
    fn ensure_adapter(s: &mut State<'_, Self>) {
        if s.adapter.data_rows != s.grid_size {
            s.adapter = TutorialAdapter::new(s.grid_size, s.grid_size);
        }
    }
}

impl App for Tutorial22App {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Tutorial 22: VirtualMatrix + Sticky Headers", 900, 600).children(|ui| {
            ui.aligned_layer(Alignment::TopRight).margin(10.0).z_index(100).children(|ui| {
                ui.cpu_monitor();
            });
            ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                ui.text(format!(
                    "Grid: {}×{} data cells, 2 sticky row + 2 sticky col headers",
                    self.grid_size, self.grid_size
                ));
                ui.hstack().spacing(10.0).children(|ui| {
                    for size in [100, 1000, 10000] {
                        ui.button(format!("{size}²")).action(move |s| {
                            s.grid_size = size;
                            Self::ensure_adapter(s);
                        });
                    }
                    ui.checkbox("Toggled by grid button", self.checked).action(|_| {});
                });
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.adapter)
                        .id("matrix")
                        .content_background_color(Color { r: 200, g: 200, b: 205, a: 255 })
                        .cursor_highlight_delta(-40);
                });
            });
        });
    }
}
