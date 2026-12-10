// CrymbleUI Showcase Demo
// =======================
// A comprehensive demonstration of all CrymbleUI features in one app.
// Ported from crymbleui's `examples/showcase_demo.cr`.
// The original keeps one matrix adapter for the app's lifetime (`@matrix_adapter`); here it is a field of the app
// (`matrix`), as a matrix's grid is: an action reaches it through the state.
//
// Features demonstrated:
// - Layouts: VStack, HStack, Expanded, ScrollView, RecursiveGrid
// - Widgets: Button, Checkbox, TextInput, ComboBox, Text
// - Panels: WindowPanel (drag, resize, close, maximize)
// - Chrome: MenuBar, StatusBar
// - Interactions: State, focus, shortcuts, drag & drop
// - Custom widgets: DSL-based and primitive-based
//
// Run with: cargo run -p ports --bin port -- showcase_demo

use crymbleui::{
    App, BoxConstraints, CheckState, Color, Commands, Composite, CustomWidget, DragData, Grid, ImageSource, Painter,
    Placed, Rect, ScrollDirection, Size, Slot, TextInputMode, Theme, ThemeName, Ui, Vec2,
};
use std::cell::RefCell;
use std::collections::HashMap;

// =============================================================================
// Custom Widgets
// =============================================================================

// DSL-based custom widget: A labeled value display
crymbleui::data! {
    pub struct LabeledValue { pub label: String = String::new(), pub value: String = String::new() }
}

impl Composite for LabeledValue {
    fn build<S: 'static>(self, at: Slot<S>) -> Placed {
        at.hstack().spacing(10.0).children(|ui| {
            ui.text(&self.label).font_scale(-1).color(Color { r: 150, g: 150, b: 150, a: 255 });
            ui.text(&self.value).font_scale(0);
        })
    }
}

// Primitive-based custom widget: Status indicator circle
crymbleui::data! {
    pub struct StatusIndicator { pub active: bool = false, pub size: f64 = 12.0 }
}

impl CustomWidget for StatusIndicator {
    fn measure(&self, _constraints: BoxConstraints) -> Size {
        Size::new(self.size, self.size)
    }

    fn paint(&self, bounds: Rect, p: &mut Painter) {
        let color = if self.active {
            Color { r: 100, g: 255, b: 100, a: 255 }
        } else {
            Color { r: 255, g: 100, b: 100, a: 255 }
        };
        p.draw_circle(Vec2::new(bounds.width / 2.0, bounds.height / 2.0), self.size / 2.0, color).fill(true);
    }
}

// =============================================================================
// VirtualMatrix Adapter
// =============================================================================

const PARAMS: [&str; 20] = [
    "Temperature",
    "Pressure",
    "Flow Rate",
    "Voltage",
    "Current",
    "Resistance",
    "Humidity",
    "Speed",
    "Torque",
    "Power",
    "Frequency",
    "Amplitude",
    "Phase",
    "Gain",
    "Offset",
    "Threshold",
    "Delay",
    "Duration",
    "Interval",
    "Capacity",
];
// the original's `COLS` (the five column names) is read nowhere: left out
const UNITS: [&str; 20] = [
    "°C", "bar", "L/min", "V", "A", "Ω", "%", "rpm", "Nm", "W", "Hz", "dB", "°", "dB", "mV", "mV", "ms", "s", "ms", "Ah",
];

/// The cells' edits, written back without a state write (as the original's adapter keeps them in its own hash)
#[derive(Default)]
pub struct ShowcaseMatrixAdapter {
    data: RefCell<HashMap<(usize, usize), String>>,
}

impl ShowcaseMatrixAdapter {
    // the original's hash with its default block: an edit, else the cell's initial text
    fn data(&self, row: usize, col: usize) -> String {
        if let Some(v) = self.data.borrow().get(&(row, col)) {
            return v.clone();
        }
        match col {
            0 => PARAMS[row].to_string(),
            1 => format!("{:?}", (row + 1) as f64 * 10.5),
            2 => UNITS[row].to_string(),
            3 => "0.0".to_string(),
            4 => format!("{}", (row + 1) * 100),
            _ => String::new(),
        }
    }
}

impl Grid<ShowcaseDemo> for ShowcaseMatrixAdapter {
    fn row_count(&self) -> usize {
        20
    }

    fn col_count(&self) -> usize {
        5
    }

    fn cell_paint(&self, row: usize, col: usize, ui: &mut Ui<ShowcaseDemo>) {
        ui.text_input().value(self.data(row, col)).mode(TextInputMode::QuickEntry).action(move |s, v| {
            s.matrix.data.borrow_mut().insert((row, col), v);
        });
    }
}

// =============================================================================
// Main Showcase App
// =============================================================================

pub struct ShowcaseDemo {
    // State for various widgets
    pub status_text: String,
    pub counter: i32,
    pub check_enabled: bool,
    pub check_tristate: CheckState,
    pub input_value: String,
    pub combo_index: i32,
    pub show_popup: bool,
    pub last_drop: String,
    pub items_count: i32,
    pub matrix: ShowcaseMatrixAdapter,
}

impl Default for ShowcaseDemo {
    fn default() -> Self {
        ShowcaseDemo {
            status_text: "Ready".to_string(),
            counter: 0,
            check_enabled: true,
            check_tristate: CheckState::Indeterminate,
            input_value: String::new(),
            combo_index: 0,
            show_popup: false,
            last_drop: "(none)".to_string(),
            items_count: 10,
            matrix: ShowcaseMatrixAdapter::default(),
        }
    }
}

const THEMES: [&str; 2] = ["Light", "Dark"];

// Embed the logo at compile time → the standalone binary needs no external files.
const LOGO_PNG: &[u8] = include_bytes!("assets/tutorials/crystal_logo.png");

impl App for ShowcaseDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        let logo = ImageSource::new("tutorials/crystal_logo.png", Some(LOGO_PNG));
        ui.window("CrymbleUI Showcase", 950, 780).children(|ui| {
            // MenuBar
            ui.menubar().children(|ui| {
                ui.menu("File").children(|ui| {
                    ui.menu_item("New").shortcut("^N").action(|s| s.status_text = "New file created".to_string());
                    ui.menu_item("Open").shortcut("^O").action(|s| s.status_text = "Open dialog".to_string());
                    ui.menu_item("Save").shortcut("^S").action(|s| s.status_text = "File saved".to_string());
                    ui.separator();
                    ui.menu_item("Quit").shortcut("^Q").action(|s| s.quit());
                });

                ui.menu("Edit").children(|ui| {
                    ui.menu_item("Undo").shortcut("^Z").action(|s| s.status_text = "Undo".to_string());
                    ui.menu_item("Redo").shortcut("^Y").action(|s| s.status_text = "Redo".to_string());
                    ui.separator();
                    ui.menu_item("Cut").shortcut("^X").action(|s| s.status_text = "Cut".to_string());
                    ui.menu_item("Copy").shortcut("^C").action(|s| s.status_text = "Copy".to_string());
                    ui.menu_item("Paste").shortcut("^V").action(|s| s.status_text = "Paste".to_string());
                });

                ui.menu("View").children(|ui| {
                    ui.menu_item("Zoom In").action(|s| s.status_text = "Use Ctrl++ to zoom".to_string());
                    ui.menu_item("Zoom Out").action(|s| s.status_text = "Use Ctrl+- to zoom".to_string());
                    ui.menu_item("Reset Zoom").action(|s| s.status_text = "Use Ctrl+0 to reset".to_string());
                });

                ui.menu("Help").children(|ui| {
                    ui.menu_item("About").action(|s| s.status_text = "CrymbleUI Showcase Demo".to_string());
                    ui.menu_item("Shortcuts").action(|s| s.status_text = "Ctrl+M maximizes panel".to_string());
                });
            });

            // === Panel: Controls ===
            ui.window_panel("Controls", 10.0, 10.0, 290.0, 280.0).resizable(true).closeable(true).children(|ui| {
                ui.vstack().spacing(12.0).padding(10.0).children(|ui| {
                    ui.text("Input Widgets").font_scale(1).color(Color { r: 100, g: 180, b: 255, a: 255 });

                    // TextInput
                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.text("Name:").font_scale(-1);
                        ui.expanded().children(|ui| {
                            ui.text_input().value(&self.input_value).placeholder("Enter text...").action(|s, val| {
                                s.input_value = val;
                            });
                        });
                    });

                    // ComboBox
                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.text("Theme:").font_scale(-1);
                        ui.combo_box().items(&THEMES).selected(self.combo_index).action(|s, idx, val| {
                            Theme::set(if idx == 0 { ThemeName::Light } else { ThemeName::Dark });
                            s.combo_index = idx;
                            s.status_text = format!("Theme: {}", val);
                        });
                    });

                    // Checkboxes
                    ui.checkbox("Enable feature", self.check_enabled).action(|s| {
                        s.check_enabled = !s.check_enabled;
                        s.status_text = format!("Feature: {}", if !s.check_enabled { "ON" } else { "OFF" });
                    });

                    ui.checkbox("Tristate option", self.check_tristate).action(|s| {
                        s.check_tristate = match s.check_tristate {
                            CheckState::Unchecked => CheckState::Checked,
                            CheckState::Checked => CheckState::Indeterminate,
                            CheckState::Indeterminate => CheckState::Unchecked,
                            _ => CheckState::Unchecked,
                        };
                        s.status_text = format!("Tristate: {:?}", s.check_tristate);
                    });

                    // Counter with buttons
                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.button("-").action(|s| {
                            s.counter -= 1;
                            s.status_text = format!("Counter: {}", s.counter);
                        });
                        ui.text(format!("{}", self.counter)).font_scale(1);
                        ui.button("+").action(|s| {
                            s.counter += 1;
                            s.status_text = format!("Counter: {}", s.counter);
                        });
                        ui.spacer();
                        ui.button("Reset").shortcut("^R").action(|s| {
                            s.counter = 0;
                            s.status_text = "Counter reset".to_string();
                        });
                    });
                });
            });

            // === Panel: Preview (ScrollView) ===
            ui.window_panel("Preview (ScrollView)", 310.0, 10.0, 290.0, 280.0).resizable(true).children(|ui| {
                ui.vstack().spacing(10.0).padding(10.0).children(|ui| {
                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.text("Items:").font_scale(-1);
                        ui.button("Add 5").action(|s| s.items_count += 5);
                        ui.button("Remove 5").action(|s| s.items_count = (s.items_count - 5).max(0));
                    });

                    ui.expanded().children(|ui| {
                        ui.scroll_view().direction(ScrollDirection::Vertical).children(|ui| {
                            ui.vstack().spacing(5.0).children(|ui| {
                                for i in 0..self.items_count {
                                    ui.hstack().spacing(8.0).children(|ui| {
                                        ui.custom(StatusIndicator { active: i % 2 == 0, size: 10.0 });
                                        ui.text(format!("Item {}", i + 1)).font_scale(-1);
                                    });
                                }
                            });
                        });
                    });
                });
            });

            // === Panel: Drag & Drop ===
            ui.window_panel("Drag & Drop", 10.0, 310.0, 290.0, 220.0).resizable(true).children(|ui| {
                ui.vstack().spacing(10.0).padding(10.0).children(|ui| {
                    ui.text("Drag items to zones:").font_scale(-1);

                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.draggable(Some(DragData::text("Text A"))).children(|ui| {
                            ui.hstack()
                                .padding(6.0)
                                .background_color(Color { r: 100, g: 150, b: 200, a: 255 })
                                .children(|ui| {
                                    ui.text("Text A").color(Color { r: 255, g: 255, b: 255, a: 255 }).font_scale(-1);
                                });
                        });

                        let item = ui.unplaced(|ui| ui.button("Widget").action(|_| {}).handle());
                        ui.draggable(Some(DragData::widget(item))).children(|ui| {
                            ui.hstack()
                                .padding(6.0)
                                .background_color(Color { r: 200, g: 150, b: 100, a: 255 })
                                .children(|ui| {
                                    ui.text("Widget").color(Color { r: 50, g: 50, b: 50, a: 255 }).font_scale(-1);
                                });
                        });
                    });

                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.drop_zone(&["text"])
                            .on_drop(|s, data, _pos| {
                                s.last_drop = format!("Text: {}", data.display_text().unwrap_or_default());
                                s.status_text = s.last_drop.clone();
                            })
                            .children(|ui| {
                                ui.vstack().padding(8.0).children(|ui| {
                                    ui.text("Text Zone").font_scale(-1);
                                });
                            });

                        ui.drop_zone(&["widget"])
                            .on_drop(|s, _data, _pos| {
                                s.last_drop = "Widget dropped".to_string();
                                s.status_text = s.last_drop.clone();
                            })
                            .children(|ui| {
                                ui.vstack().padding(8.0).children(|ui| {
                                    ui.text("Widget Zone").font_scale(-1);
                                });
                            });
                    });

                    ui.text(format!("Last: {}", self.last_drop)).font_scale(-2);
                });
            });

            // === Panel: Grid ===
            ui.window_panel("RecursiveGrid", 310.0, 310.0, 290.0, 220.0).resizable(true).children(|ui| {
                ui.vstack().spacing(10.0).padding(10.0).children(|ui| {
                    ui.text("Auto-spanning grid:").font_scale(-1);

                    ui.recursive_grid().spacing(4.0).rows(|g| {
                        g.row(|ui| {
                            ui.button("A").action(|s| s.status_text = "A".to_string());
                            ui.recursive_grid().spacing(2.0).rows(|g| {
                                g.row(|ui| {
                                    ui.button("B1").font_scale(-1).action(|s| s.status_text = "B1".to_string());
                                });
                                g.row(|ui| {
                                    ui.button("B2").font_scale(-1).action(|s| s.status_text = "B2".to_string());
                                });
                            });
                        });
                        g.row(|ui| {
                            ui.button("C").action(|s| s.status_text = "C".to_string());
                            ui.button("D").action(|s| s.status_text = "D".to_string());
                        });
                    });
                });
            });

            // === Panel: VirtualMatrix ===
            ui.window_panel("VirtualMatrix", 610.0, 310.0, 330.0, 220.0).resizable(true).children(|ui| {
                ui.expanded().children(|ui| {
                    ui.virtual_matrix(|s| &s.matrix).id("showcase_matrix");
                });
            });

            // === Panel: Extras ===
            ui.window_panel("Extras", 610.0, 10.0, 330.0, 280.0).children(|ui| {
                ui.vstack().spacing(12.0).padding(10.0).children(|ui| {
                    ui.text("Popup & Custom Widgets").font_scale(1).color(Color { r: 100, g: 180, b: 255, a: 255 });

                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.button(if self.show_popup { "Hide Popup" } else { "Show Popup" }).action(|s| {
                            s.show_popup = !s.show_popup;
                        });
                        let b = ui.button("Disabled").action(|_| {}).handle();
                        b.set_enabled(false);
                    });

                    ui.text("Image widget:").font_scale(-1);
                    ui.hstack().spacing(10.0).children(|ui| {
                        ui.image(&logo).width(40.0).height(40.0);
                        ui.image(&logo).width(40.0).height(40.0).tint(Color { r: 255, g: 100, b: 100, a: 255 });
                        ui.image(&logo).width(40.0).height(40.0).tint(Color { r: 100, g: 100, b: 255, a: 255 });
                    });

                    ui.tree_node("Custom Widgets").expanded(true).children(|ui| {
                        ui.vstack().spacing(5.0).padding(5.0).children(|ui| {
                            ui.compose(LabeledValue {
                                label: "Status:".into(),
                                value: (if self.check_enabled { "Active" } else { "Inactive" }).into(),
                            });
                            ui.hstack().spacing(8.0).children(|ui| {
                                ui.custom(StatusIndicator { active: true, size: 16.0 });
                                ui.text("Online").font_scale(-1);
                                ui.spacer();
                                ui.custom(StatusIndicator { active: false, size: 16.0 });
                                ui.text("Offline").font_scale(-1);
                            });
                        });
                    });
                });
            });

            // Modal dialog popup
            if self.show_popup {
                ui.popup(350.0, 280.0)
                    .padding(20.0)
                    .background_color(Color { r: 50, g: 50, b: 70, a: 250 })
                    .border_color(Color { r: 100, g: 100, b: 120, a: 255 })
                    .children(|ui| {
                        ui.vstack().spacing(10.0).children(|ui| {
                            ui.text("Modal Dialog").font_scale(1).color(Color { r: 255, g: 255, b: 255, a: 255 });
                            ui.text("This is a popup overlay.")
                                .font_scale(-1)
                                .color(Color { r: 180, g: 180, b: 180, a: 255 });
                            ui.button("Close").action(|s| s.show_popup = false);
                        });
                    });
            }

            // StatusBar
            ui.statusbar().text(format!(
                "{} | Theme: {} | Counter: {}",
                self.status_text, THEMES[self.combo_index as usize], self.counter
            ));
        });
    }
}
