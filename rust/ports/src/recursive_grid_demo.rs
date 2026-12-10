// RecursiveGridDemo
// Ported from crymbleui's `examples/recursive_grid_demo.cr`.
//
// Demonstrates:
// - Panel 1: Small static example showing spanning
// - Panel 2: Interactive grid with T/B/L/R/Sub buttons for on-the-fly editing
//
// Run with: cargo run -p ports --bin port -- recursive_grid_demo

use crymbleui::{App, Color, Rows, State, Ui};

// Cell data structure for the interactive grid
pub struct Cell {
    pub text: String,
    pub is_subgrid: bool,
    pub children: Option<Vec<Vec<Cell>>>,
}

impl Cell {
    fn new(text: &str) -> Cell {
        Cell { text: text.to_string(), is_subgrid: false, children: None }
    }

    // Create a new cell with incremented counter
    // (the original's class variable `@@counter` is the app's field `counter`)
    fn new_numbered(counter: &mut i32) -> Cell {
        *counter += 1;
        Cell::new(&counter.to_string())
    }
}

// Red border color for edit mode
const EDIT_BORDER_COLOR: Color = Color { r: 200, g: 50, b: 50, a: 255 };
// Light blue background for edit-mode cells (makes spanning visible)
const EDIT_CELL_BACKGROUND: Color = Color { r: 200, g: 220, b: 240, a: 255 };

// RecursiveGrid Demo Application
pub struct RecursiveGridDemo {
    // State for interactive grid
    pub grid_data: Vec<Vec<Cell>>,
    pub edit_mode: bool,
    // The numbered cells' last number (`Cell`'s `@@counter` in the original): written only next to a `grid_data` write
    pub counter: i32,
}

impl Default for RecursiveGridDemo {
    fn default() -> Self {
        RecursiveGridDemo { grid_data: vec![vec![Cell::new("Hello")]], edit_mode: true, counter: 0 }
    }
}

impl App for RecursiveGridDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("RecursiveGrid Demo", 900, 600).children(|ui| {
            ui.hstack().id("panels").spacing(30.0).children(|ui| {
                // Panel 1: Static example
                ui.vstack().id("static_panel").spacing(10.0).children(|ui| {
                    ui.text("Static Example").font_scale(2).color(Color { r: 0, g: 100, b: 180, a: 255 });
                    ui.text("A spans 2 rows:").font_scale(-1);

                    ui.recursive_grid().spacing(3.0).rows(|g| {
                        g.row(|ui| {
                            ui.button("A").padding(15.0).action(|_| {});
                            ui.recursive_grid().rows(|g| {
                                g.row(|ui| {
                                    ui.button("B1").padding(8.0).action(|_| {});
                                });
                                g.row(|ui| {
                                    ui.button("B2").padding(8.0).action(|_| {});
                                });
                            });
                        });
                    });
                });

                // Panel 2: Interactive grid
                ui.vstack().id("interactive_panel").spacing(10.0).children(|ui| {
                    ui.text("Interactive Grid").font_scale(2).color(Color { r: 0, g: 100, b: 180, a: 255 });

                    ui.checkbox("Edit mode", self.edit_mode).action(|s| {
                        s.edit_mode = !s.edit_mode;
                    });

                    if self.edit_mode {
                        ui.text("T=Top B=Bottom L=Left R=Right Sub=Nest").font_scale(-3);
                    }

                    // Build the interactive grid from state
                    self.build_interactive_grid(ui);
                });
            });
        });
    }
}

// The original's private defs: the interactive grid's rows and cells from the state, and its edits. A cell's edit
// button reaches its grid (the original's `grid`, the array of the level it is in) again from the state, by the
// path of (row, column) of the subgrids above it: an action outlives the build that made it
impl RecursiveGridDemo {
    // Build the interactive grid using recursive_grid DSL
    fn build_interactive_grid(&self, ui: &mut Ui<Self>) {
        let border = if self.edit_mode { Some(EDIT_BORDER_COLOR) } else { None };
        // cell_background_color auto-wraps cells in VStack with background for proper spanning
        let mut grid = ui
            .recursive_grid()
            .spacing(if self.edit_mode { 6.0 } else { 4.0 })
            .cell_background_color(EDIT_CELL_BACKGROUND);
        if let Some(border) = border {
            grid = grid.border_color(border);
        }
        grid.rows(|g| self.build_grid_content(g, &self.grid_data, &[]));
    }

    // Recursively build grid content from cell data
    fn build_grid_content(&self, g: &mut Rows<'_, Self>, data: &[Vec<Cell>], path: &[(usize, usize)]) {
        let border = if self.edit_mode { Some(EDIT_BORDER_COLOR) } else { None };
        for (ri, row) in data.iter().enumerate() {
            g.row(|ui| {
                for (ci, cell) in row.iter().enumerate() {
                    if let (true, Some(children)) = (cell.is_subgrid, &cell.children) {
                        // Nested subgrid - also uses cell_background_color for consistent spanning
                        let mut grid = ui
                            .recursive_grid()
                            .spacing(if self.edit_mode { 6.0 } else { 4.0 })
                            .cell_background_color(EDIT_CELL_BACKGROUND);
                        if let Some(border) = border {
                            grid = grid.border_color(border);
                        }
                        let inner = [path, &[(ri, ci)]].concat();
                        grid.rows(|g| self.build_grid_content(g, children, &inner));
                    } else {
                        // Regular cell - RecursiveGrid auto-wraps in VStack with background
                        self.build_cell_widget(ui, cell, path, ri, ci);
                    }
                }
            });
        }
    }

    // Build a single cell widget (RecursiveGrid wraps this in VStack with background)
    fn build_cell_widget(&self, ui: &mut Ui<Self>, cell: &Cell, grid: &[(usize, usize)], row: usize, col: usize) {
        if self.edit_mode {
            // Edit mode: VStack with edit buttons row + content
            ui.vstack().spacing(2.0).children(|ui| {
                // Edit buttons row
                ui.hstack().spacing(1.0).children(|ui| {
                    let path = grid.to_vec();
                    make_edit_btn(ui, "T", move |s| Self::insert_row_above(s, &path, row));
                    let path = grid.to_vec();
                    make_edit_btn(ui, "B", move |s| Self::insert_row_below(s, &path, row));
                    let path = grid.to_vec();
                    make_edit_btn(ui, "L", move |s| Self::insert_col_left(s, &path, col));
                    let path = grid.to_vec();
                    make_edit_btn(ui, "R", move |s| Self::insert_col_right(s, &path, col));
                    let path = grid.to_vec();
                    make_edit_btn(ui, "Sub", move |s| Self::make_subgrid(s, &path, row, col));
                });

                // Content button
                ui.button(if cell.text.is_empty() { " " } else { &cell.text })
                    .padding(6.0)
                    .action(|_| {});
            });
        } else {
            // Non-edit mode: simple button (RecursiveGrid wraps in VStack with background)
            ui.button(if cell.text.is_empty() { " " } else { &cell.text })
                .padding(10.0)
                .action(|_| {});
        }
    }

    // Grid modification methods
    fn insert_row_above(s: &mut State<'_, Self>, path: &[(usize, usize)], row: usize) {
        let app = &mut **s;
        let grid = cells_at(&mut app.grid_data, path);
        let new_row = (0..grid[0].len()).map(|_| Cell::new_numbered(&mut app.counter)).collect();
        grid.insert(row, new_row);
        // Trigger rebuild (the writes through `s` above: the original's `self.grid_data = grid_data`)
    }

    fn insert_row_below(s: &mut State<'_, Self>, path: &[(usize, usize)], row: usize) {
        let app = &mut **s;
        let grid = cells_at(&mut app.grid_data, path);
        let new_row = (0..grid[0].len()).map(|_| Cell::new_numbered(&mut app.counter)).collect();
        grid.insert(row + 1, new_row);
        // Trigger rebuild (the writes through `s` above)
    }

    fn insert_col_left(s: &mut State<'_, Self>, path: &[(usize, usize)], col: usize) {
        let app = &mut **s;
        for row in cells_at(&mut app.grid_data, path) {
            row.insert(col, Cell::new_numbered(&mut app.counter));
        }
        // Trigger rebuild (the writes through `s` above)
    }

    fn insert_col_right(s: &mut State<'_, Self>, path: &[(usize, usize)], col: usize) {
        let app = &mut **s;
        for row in cells_at(&mut app.grid_data, path) {
            row.insert(col + 1, Cell::new_numbered(&mut app.counter));
        }
        // Trigger rebuild (the writes through `s` above)
    }

    fn make_subgrid(s: &mut State<'_, Self>, path: &[(usize, usize)], row: usize, col: usize) {
        let cell = &mut cells_at(&mut s.grid_data, path)[row][col];
        cell.is_subgrid = true;
        cell.children = Some(vec![vec![Cell::new(&cell.text)]]);
        cell.text = String::new();
        // Trigger rebuild (the writes through `s` above)
    }
}

// Helper to create small edit buttons
fn make_edit_btn(
    ui: &mut Ui<RecursiveGridDemo>,
    label: &str,
    block: impl FnMut(&mut State<'_, RecursiveGridDemo>) + 'static,
) {
    ui.button(label).padding(1.0).font_scale(-3).action(block);
}

// The grid an edit button's action edits: the cells of the subgrid at `path` (row, column of each level), found
// again in the state (the original's block holds the array itself)
fn cells_at<'a>(data: &'a mut Vec<Vec<Cell>>, path: &[(usize, usize)]) -> &'a mut Vec<Vec<Cell>> {
    path.iter().fold(data, |grid, &(r, c)| grid[r][c].children.as_mut().expect("a subgrid's cells"))
}
