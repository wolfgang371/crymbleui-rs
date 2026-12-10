// VirtualMatrixDemoApp
// Ported from crymbleui's `examples/virtual_matrix_demo.cr`, with the adapter it requires
// (`src/testing/configurable_matrix_adapter.cr`, `ConfigurableMatrixAdapter`) ported into this file below the app.
// The original's `scroll_autotest` driver (a compile flag, off in its run) is left out.
//
// Run with: cargo run -p ports --bin port -- virtual_matrix_demo

use crymbleui::matrix_adapter::{DEFAULT_COLUMN_WIDTH, DEFAULT_ROW_HEIGHT};
use crymbleui::{Alignment, App, Color, Grid, State, TextInputMode, Ui};
use std::cell::RefCell;
use std::collections::HashMap;

pub struct VirtualMatrixDemoApp {
    num_col_header_levels: i32,
    num_row_header_levels: i32,
    num_row_header_span: i32,
    num_col_header_span: i32,
    leaf_row_span: i32,
    leaf_col_span: i32,
    adapter: ConfigurableMatrixAdapter,
}

impl Default for VirtualMatrixDemoApp {
    fn default() -> Self {
        let config = (2, 2, 3, 3, 10, 10);
        VirtualMatrixDemoApp {
            num_col_header_levels: 2,
            num_row_header_levels: 2,
            num_row_header_span: 3,
            num_col_header_span: 3,
            leaf_row_span: 10,
            leaf_col_span: 10,
            adapter: ConfigurableMatrixAdapter::new(config),
        }
    }
}

impl VirtualMatrixDemoApp {
    fn current_config(&self) -> (i32, i32, i32, i32, i32, i32) {
        (
            self.num_row_header_levels,
            self.num_col_header_levels,
            self.num_row_header_span,
            self.num_col_header_span,
            self.leaf_row_span,
            self.leaf_col_span,
        )
    }

    // `build` makes the adapter again when the configuration changed; `build` reads only, so an action that writes
    // the configuration does it after the write
    fn ensure_adapter(s: &mut State<'_, Self>) {
        let config = s.current_config();
        if s.adapter.config != config {
            s.adapter = ConfigurableMatrixAdapter::new(config);
        }
    }
}

impl App for VirtualMatrixDemoApp {
    fn build(&self, ui: &mut Ui<Self>) {
        let adapter = &self.adapter;

        ui.window("VirtualMatrix Demo", 1400, 900).children(|ui| {
            ui.aligned_layer(Alignment::TopRight).margin(10.0).z_index(100).children(|ui| {
                ui.cpu_monitor();
            });

            ui.vstack().padding(10.0).spacing(5.0).children(|ui| {
                ui.text("VirtualMatrix Demo").color(Color { r: 0, g: 0, b: 0, a: 255 }).font_scale(2);

                ui.hstack().spacing(10.0).children(|ui| {
                    config_control(ui, "col_hdr_levels", self.num_col_header_levels, |s, v| {
                        s.num_col_header_levels = v.clamp(0, 5)
                    });
                    config_control(ui, "col_hdr_span", self.num_col_header_span, |s, v| {
                        s.num_col_header_span = v.clamp(1, 9)
                    });
                });
                ui.hstack().spacing(10.0).children(|ui| {
                    config_control(ui, "row_hdr_levels", self.num_row_header_levels, |s, v| {
                        s.num_row_header_levels = v.clamp(0, 5)
                    });
                    config_control(ui, "row_hdr_span", self.num_row_header_span, |s, v| {
                        s.num_row_header_span = v.clamp(1, 9)
                    });
                });
                ui.hstack().spacing(10.0).children(|ui| {
                    config_control(ui, "leaf_row_span", self.leaf_row_span, |s, v| s.leaf_row_span = v.clamp(1, 99));
                    config_control(ui, "leaf_col_span", self.leaf_col_span, |s, v| s.leaf_col_span = v.clamp(1, 99));
                });

                // Size summary
                ui.text(format!(
                    "Size: {}x{} ({} data cols + {} hdr cols, {} data rows + {} hdr rows)",
                    adapter.total_cols,
                    adapter.total_rows,
                    adapter.data_cols,
                    self.num_row_header_levels,
                    adapter.data_rows,
                    self.num_col_header_levels
                ));

                // The matrix
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s: &Self| &s.adapter)
                        .id("config_matrix")
                        .cursor_highlight_delta(-30)
                        .content_background_color(Color { r: 230, g: 230, b: 230, a: 255 });
                });

                // Keyboard help
                ui.hstack().spacing(20.0).children(|ui| {
                    ui.text("Arrow keys: Navigate | Type: Direct edit | Enter: Full edit | Esc: Cancel | Scroll: Mouse wheel");
                });
            });
        });
    }
}

// Helper: renders "name: value [-] [+]" control group
fn config_control(ui: &mut Ui<VirtualMatrixDemoApp>, name: &str, value: i32, block: fn(&mut State<'_, VirtualMatrixDemoApp>, i32)) {
    ui.hstack().spacing(3.0).children(|ui| {
        ui.text(format!("{name}: {value}")).color(Color { r: 0, g: 0, b: 0, a: 255 });
        ui.button("-").padding(5.0).action(move |s| {
            block(s, value - 1);
            VirtualMatrixDemoApp::ensure_adapter(s);
        });
        ui.button("+").padding(5.0).action(move |s| {
            block(s, value + 1);
            VirtualMatrixDemoApp::ensure_adapter(s);
        });
    });
}

// Configurable matrix adapter that generates hierarchical headers with merged cells.
//
// Grid math (given config nrhl, nchl, rhs, chs, lrs, lcs):
//   data_rows = rhs^nrhl * lrs
//   data_cols = chs^nchl * lcs
//   total_rows = nchl + data_rows   (col header rows + data rows)
//   total_cols = nrhl + data_cols   (row header cols + data cols)
//
// Header merges at level l (0-indexed, 0=outermost):
//   Row headers (col l, rows nchl..total_rows-1): each spans rhs^(nrhl-1-l) * lrs rows
//   Col headers (row l, cols nrhl..total_cols-1): each spans chs^(nchl-1-l) * lcs cols
//
// Corner cells (row < nchl AND col < nrhl): empty.
pub struct ConfigurableMatrixAdapter {
    config: (i32, i32, i32, i32, i32, i32),
    data_rows: usize,
    data_cols: usize,
    total_rows: usize,
    total_cols: usize,
    // Header config per axis: {num_levels, branching_factor, leaf_span}
    row_hdr: (usize, usize, usize),
    col_hdr: (usize, usize, usize),
    data: RefCell<HashMap<(usize, usize), String>>,
}

impl ConfigurableMatrixAdapter {
    fn new(config: (i32, i32, i32, i32, i32, i32)) -> Self {
        let (nrhl, nchl, rhs, chs, lrs, lcs) = config;
        let [nrhl, nchl, rhs, chs, lrs, lcs] = [nrhl, nchl, rhs, chs, lrs, lcs].map(|v| v as usize);
        let data_rows = rhs.pow(nrhl as u32) * lrs;
        let data_cols = chs.pow(nchl as u32) * lcs;
        ConfigurableMatrixAdapter {
            config,
            row_hdr: (nrhl, rhs, lrs),
            col_hdr: (nchl, chs, lcs),
            data_rows,
            data_cols,
            total_rows: nchl + data_rows,
            total_cols: nrhl + data_cols,
            data: RefCell::new(HashMap::new()),
        }
    }

    fn nrhl(&self) -> usize {
        self.row_hdr.0
    }

    fn nchl(&self) -> usize {
        self.col_hdr.0
    }

    // the original's `@data` is a Hash whose default block stores the default value on first read
    fn value(&self, row: usize, col: usize) -> String {
        let mut data = self.data.borrow_mut();
        data.entry((row, col)).or_insert_with(|| self.default_value(row, col)).clone()
    }

    fn default_value(&self, row: usize, col: usize) -> String {
        let (nrhl, nchl) = (self.nrhl(), self.nchl());
        if row < nchl && col < nrhl {
            String::new()
        } else if row < nchl {
            let level = row;
            let span = header_span(self.col_hdr, level);
            format!("c{}{}", level + 1, index_to_letters((col - nrhl) / span))
        } else if col < nrhl {
            let level = col;
            let span = header_span(self.row_hdr, level);
            format!("r{}{}", level + 1, index_to_letters((row - nchl) / span))
        } else {
            format!("({},{})", row - nchl, col - nrhl)
        }
    }
}

impl Grid<VirtualMatrixDemoApp> for ConfigurableMatrixAdapter {
    fn row_count(&self) -> usize {
        self.total_rows
    }

    fn col_count(&self) -> usize {
        self.total_cols
    }

    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<VirtualMatrixDemoApp>) {
        let (nrhl, nchl) = (self.nrhl(), self.nchl());
        let bg = if row < nchl && col < nrhl {
            Color { r: 180, g: 180, b: 180, a: 255 }
        } else if row < nchl {
            Color { r: 255, g: 220, b: 180, a: 255 }
        } else if col < nrhl {
            Color { r: 180, g: 210, b: 255, a: 255 }
        } else {
            Color { r: 255, g: 255, b: 255, a: 255 }
        };
        ui.text_input()
            .value(self.value(row, col))
            .mode(TextInputMode::QuickEntry)
            .background_color(bg)
            .action(move |s, value| {
                s.adapter.data.borrow_mut().insert((row, col), value);
            });
    }

    // Data rows/cols scroll out first, then header rows/cols at tail (sticky).
    // Tail must be descending [n-1, ..., 1, 0] so derive_sticky_count
    // sees 0 first (reverse scan) and builds {0} → {0,1} → … → {0..n-1}.
    fn scrollorder(&self) -> (Vec<usize>, Vec<usize>) {
        let (nrhl, nchl) = (self.nrhl(), self.nchl());
        let rows = if nchl == 0 {
            (0..self.total_rows).collect()
        } else {
            (nchl..self.total_rows).chain((0..nchl).rev()).collect()
        };
        let cols = if nrhl == 0 {
            (0..self.total_cols).collect()
        } else {
            (nrhl..self.total_cols).chain((0..nrhl).rev()).collect()
        };
        (rows, cols)
    }

    fn sizes(&self) -> (Vec<f64>, Vec<f64>) {
        let mut row_heights = vec![DEFAULT_ROW_HEIGHT; self.total_rows];
        let mut col_widths = vec![DEFAULT_COLUMN_WIDTH; self.total_cols];
        row_heights.iter_mut().take(self.nchl()).for_each(|h| *h = 1.5);
        col_widths.iter_mut().take(self.nrhl()).for_each(|w| *w = 3.0);
        (row_heights, col_widths)
    }

    fn cell_get_bounding_box(&self, row: usize, col: usize) -> ((usize, usize), (usize, usize)) {
        let (nrhl, nchl) = (self.nrhl(), self.nchl());
        if row < nchl && col < nrhl {
            // Corner cell
            if nrhl > 1 { ((row, 0), (row, nrhl - 1)) } else { ((row, col), (row, col)) }
        } else if col < nrhl && row >= nchl {
            // Row header
            let span = header_span(self.row_hdr, col);
            let start_row = nchl + ((row - nchl) / span) * span;
            if span > 1 { ((start_row, col), (start_row + span - 1, col)) } else { ((row, col), (row, col)) }
        } else if row < nchl && col >= nrhl {
            // Col header
            let span = header_span(self.col_hdr, row);
            let start_col = nrhl + ((col - nrhl) / span) * span;
            if span > 1 { ((row, start_col), (row, start_col + span - 1)) } else { ((row, col), (row, col)) }
        } else {
            ((row, col), (row, col))
        }
    }
}

fn index_to_letters(i: usize) -> String {
    let mut result = "a".to_string();
    for _ in 0..i {
        result = succ(&result);
    }
    result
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

// Header span at level l: branching^(num_levels-1-l) * leaf_span
fn header_span(hdr: (usize, usize, usize), level: usize) -> usize {
    let (levels, branching, leaf) = hdr;
    branching.pow((levels - 1 - level) as u32) * leaf
}
