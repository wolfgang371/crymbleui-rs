// ExpandedDemo
// Ported from crymbleui's `examples/expanded_demo.cr`.
//
// The original prints five lines at the top level before it starts ("Expanded Widget Demo", ...): they belong to its
// `main`, and a port has none of its own (`--bin port` is its main), so they are not here.
//
// Run with: cargo run -p ports --bin port -- expanded_demo

use crymbleui::{App, Color, Ui};

const DEMO_NAMES: [&str; 9] = [
    "1. HStack: Single Expanded",
    "2. HStack: Multiple Expanded",
    "3. VStack: Single Expanded",
    "4. VStack: Header/Content/Footer",
    "5. Nested: Sidebar + Content",
    "6. Equal Columns",
    "7. Flex Factors (1:2:1)",
    "8. Spacer Widget",
    "9. Flexible vs Expanded",
];

// Demo application showcasing the Expanded widget for flexible layouts
#[derive(Default)]
pub struct ExpandedDemo {
    // Current demo mode
    pub demo_mode: i32,
}

impl App for ExpandedDemo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Expanded Widget Demo", 800, 600).children(|ui| {
            ui.vstack().spacing(0.0).padding(0.0).children(|ui| {
                // Header with demo selector
                ui.hstack().spacing(10.0).padding(10.0).background_color(color(50, 50, 60)).children(|ui| {
                    ui.text("Expanded Demo").font_scale(3).color(color(255, 255, 255));

                    // Spacer pushes navigation to the right
                    ui.spacer();

                    // (Crystal's `%` rounds towards minus infinity: `rem_euclid`, so "< Prev" from the first demo
                    // goes to the last)
                    ui.button("< Prev").padding(8.0).action(|s| {
                        s.demo_mode = (s.demo_mode - 1).rem_euclid(DEMO_NAMES.len() as i32);
                    });

                    ui.text(DEMO_NAMES[self.demo_mode as usize]).font_scale(1).color(color(200, 200, 200));

                    ui.button("Next >").padding(8.0).action(|s| {
                        s.demo_mode = (s.demo_mode + 1).rem_euclid(DEMO_NAMES.len() as i32);
                    });
                });

                // Main content area - expands to fill remaining space (both axes)
                ui.expanded().fill_area(true).children(|ui| match self.demo_mode {
                    0 => self.demo_hstack_single_expanded(ui),
                    1 => self.demo_hstack_multiple_expanded(ui),
                    2 => self.demo_vstack_single_expanded(ui),
                    3 => self.demo_vstack_header_content_footer(ui),
                    4 => self.demo_nested_sidebar_content(ui),
                    5 => self.demo_equal_columns(ui),
                    6 => self.demo_flex_factors(ui),
                    7 => self.demo_spacer(ui),
                    8 => self.demo_flexible_vs_expanded(ui),
                    _ => self.demo_hstack_single_expanded(ui),
                });

                // Footer
                ui.hstack().spacing(0.0).padding(5.0).background_color(color(40, 40, 50)).children(|ui| {
                    ui.text("Use Prev/Next to switch demos. Expanded children fill remaining space.")
                        .font_scale(-1)
                        .color(color(150, 150, 150));
                });
            });
        });
    }
}

// The original's private defs: each writes its part of the build into `ui`
impl ExpandedDemo {
    // Demo 1: HStack with single expanded child
    fn demo_hstack_single_expanded(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
            ui.text("HStack with Single Expanded").font_scale(2);
            ui.text("The text input fills all remaining horizontal space").font_scale(0);

            ui.hstack().spacing(10.0).padding(10.0).background_color(color(60, 60, 70)).children(|ui| {
                ui.text("Label:").font_scale(1);

                ui.expanded().children(|ui| {
                    // This fills the remaining width
                    ui.hstack().background_color(color(80, 120, 80)).padding(5.0).children(|ui| {
                        ui.text("[ Expanded Area ]").font_scale(1).color(color(200, 255, 200));
                    });
                });

                ui.button("Submit").padding(10.0).action(|_| {});
            });

            ui.text("Fixed | <---- Expanded ----> | Fixed").font_scale(0).color(color(150, 150, 150));
        });
    }

    // Demo 2: HStack with multiple expanded children
    fn demo_hstack_multiple_expanded(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
            ui.text("HStack with Multiple Expanded").font_scale(2);
            ui.text("Two expanded children share the remaining space equally").font_scale(0);

            ui.hstack().spacing(10.0).padding(10.0).background_color(color(60, 60, 70)).children(|ui| {
                ui.text("Start").font_scale(1);

                ui.expanded().children(|ui| {
                    ui.hstack().background_color(color(120, 80, 80)).padding(10.0).children(|ui| {
                        ui.text("Expanded 1 (50%)").font_scale(1).color(color(255, 200, 200));
                    });
                });

                ui.expanded().children(|ui| {
                    ui.hstack().background_color(color(80, 80, 120)).padding(10.0).children(|ui| {
                        ui.text("Expanded 2 (50%)").font_scale(1).color(color(200, 200, 255));
                    });
                });

                ui.text("End").font_scale(1);
            });

            ui.text("Fixed | <-- Exp 1 --> | <-- Exp 2 --> | Fixed").font_scale(0).color(color(150, 150, 150));
        });
    }

    // Demo 3: VStack with single expanded child
    fn demo_vstack_single_expanded(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
            ui.text("VStack with Single Expanded").font_scale(2);
            ui.text("The content area fills all remaining vertical space").font_scale(0);

            // This inner vstack needs to be expanded to fill the outer vstack
            ui.expanded().children(|ui| {
                ui.vstack().spacing(0.0).padding(0.0).background_color(color(60, 60, 70)).children(|ui| {
                    ui.hstack().padding(10.0).background_color(color(70, 70, 80)).children(|ui| {
                        ui.text("Header (fixed height)").font_scale(1);
                    });

                    ui.expanded().children(|ui| {
                        ui.vstack().background_color(color(50, 80, 50)).padding(20.0).children(|ui| {
                            ui.text("Content Area").font_scale(2).color(color(200, 255, 200));
                            ui.text("This area expands to fill").font_scale(1).color(color(180, 220, 180));
                            ui.text("all remaining vertical space").font_scale(1).color(color(180, 220, 180));
                        });
                    });

                    ui.hstack().padding(10.0).background_color(color(70, 70, 80)).children(|ui| {
                        ui.text("Footer (fixed height)").font_scale(1);
                    });
                });
            });
        });
    }

    // Demo 4: Classic header/content/footer layout
    fn demo_vstack_header_content_footer(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(0.0).padding(10.0).children(|ui| {
            // App header
            ui.hstack().padding(15.0).background_color(color(70, 100, 140)).children(|ui| {
                ui.text("My Application").font_scale(3).color(color(255, 255, 255));
                // Spacer
                ui.expanded().children(|ui| {
                    ui.text("");
                });
                ui.button("Settings").padding(8.0).action(|_| {});
                ui.button("Help").padding(8.0).action(|_| {});
            });

            // Main content - expands (`.fill_area(..)` to fill both axes)
            ui.expanded().fill_area(true).children(|ui| {
                ui.vstack().padding(20.0).background_color(color(45, 45, 55)).children(|ui| {
                    ui.text("Welcome!").font_scale(4);
                    ui.text("This is the main content area.").font_scale(1);
                    ui.text("It automatically fills all available vertical space.").font_scale(1);
                    ui.text("The header and footer remain fixed size.").font_scale(1);

                    ui.vstack().spacing(5.0).padding(15.0).background_color(color(55, 55, 65)).children(|ui| {
                        ui.text("Features:").font_scale(2);
                        ui.text("- Header stays at top").font_scale(0);
                        ui.text("- Footer stays at bottom").font_scale(0);
                        ui.text("- Content fills the middle").font_scale(0);
                        ui.text("- Resize window to see it adapt!").font_scale(0);
                    });
                });
            });

            // Footer
            ui.hstack().padding(10.0).background_color(color(50, 50, 60)).children(|ui| {
                ui.text("Status: Ready").font_scale(0).color(color(150, 200, 150));
                ui.expanded().children(|ui| {
                    ui.text("");
                });
                ui.text("v1.0.0").font_scale(0).color(color(120, 120, 120));
            });
        });
    }

    // Demo 5: Sidebar + content layout
    fn demo_nested_sidebar_content(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(0.0).padding(10.0).children(|ui| {
            ui.text("Nested Layout: Sidebar + Content").font_scale(2);

            ui.expanded().fill_area(true).children(|ui| {
                ui.hstack().spacing(0.0).padding(0.0).children(|ui| {
                    // Fixed-width sidebar
                    ui.vstack().spacing(5.0).padding(10.0).background_color(color(55, 55, 70)).children(|ui| {
                        ui.text("Sidebar").font_scale(2);
                        ui.button("Dashboard").padding(8.0).action(|_| {});
                        ui.button("Projects").padding(8.0).action(|_| {});
                        ui.button("Settings").padding(8.0).action(|_| {});
                        ui.button("Profile").padding(8.0).action(|_| {});
                    });

                    // Expanded content area
                    ui.expanded().children(|ui| {
                        ui.vstack().padding(20.0).background_color(color(45, 50, 55)).children(|ui| {
                            ui.text("Main Content").font_scale(3);
                            ui.text("The sidebar has a fixed width.").font_scale(1);
                            ui.text("This content area expands horizontally.").font_scale(1);

                            ui.expanded().children(|ui| {
                                ui.vstack().padding(15.0).background_color(color(50, 60, 65)).children(|ui| {
                                    ui.text("Nested expanded!").font_scale(2);
                                    ui.text("This box also expands vertically").font_scale(0);
                                    ui.text("to fill remaining space.").font_scale(0);
                                });
                            });
                        });
                    });
                });
            });
        });
    }

    // Demo 6: Equal columns
    fn demo_equal_columns(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
            ui.text("Equal Width Columns").font_scale(2);
            ui.text("Three expanded children = three equal columns").font_scale(0);

            ui.expanded().fill_area(true).children(|ui| {
                ui.hstack().spacing(10.0).padding(0.0).children(|ui| {
                    ui.expanded().children(|ui| {
                        ui.vstack().padding(15.0).background_color(color(100, 60, 60)).children(|ui| {
                            ui.text("Column 1").font_scale(2).color(color(255, 200, 200));
                            ui.text("33% width").font_scale(1);
                            ui.text("Lorem ipsum").font_scale(0);
                            ui.text("dolor sit amet").font_scale(0);
                        });
                    });

                    ui.expanded().children(|ui| {
                        ui.vstack().padding(15.0).background_color(color(60, 100, 60)).children(|ui| {
                            ui.text("Column 2").font_scale(2).color(color(200, 255, 200));
                            ui.text("33% width").font_scale(1);
                            ui.text("consectetur").font_scale(0);
                            ui.text("adipiscing elit").font_scale(0);
                        });
                    });

                    ui.expanded().children(|ui| {
                        ui.vstack().padding(15.0).background_color(color(60, 60, 100)).children(|ui| {
                            ui.text("Column 3").font_scale(2).color(color(200, 200, 255));
                            ui.text("33% width").font_scale(1);
                            ui.text("sed do eiusmod").font_scale(0);
                            ui.text("tempor").font_scale(0);
                        });
                    });
                });
            });
        });
    }

    // Demo 7: Flex factors for proportional distribution
    fn demo_flex_factors(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
            ui.text("Flex Factors (1:2:1 Ratio)").font_scale(2);
            ui.text("expanded(flex: N) controls proportional space distribution").font_scale(0);

            ui.expanded().fill_area(true).children(|ui| {
                ui.hstack().spacing(10.0).padding(0.0).children(|ui| {
                    // flex:1 = 25% of space
                    ui.expanded().flex(1).children(|ui| {
                        ui.vstack().padding(15.0).background_color(color(100, 60, 60)).children(|ui| {
                            ui.text("flex: 1").font_scale(2).color(color(255, 200, 200));
                            ui.text("25%").font_scale(1);
                            ui.text("1/(1+2+1)").font_scale(0);
                        });
                    });

                    // flex:2 = 50% of space
                    ui.expanded().flex(2).children(|ui| {
                        ui.vstack().padding(15.0).background_color(color(60, 100, 60)).children(|ui| {
                            ui.text("flex: 2").font_scale(2).color(color(200, 255, 200));
                            ui.text("50%").font_scale(1);
                            ui.text("2/(1+2+1)").font_scale(0);
                        });
                    });

                    // flex:1 = 25% of space
                    ui.expanded().flex(1).children(|ui| {
                        ui.vstack().padding(15.0).background_color(color(60, 60, 100)).children(|ui| {
                            ui.text("flex: 1").font_scale(2).color(color(200, 200, 255));
                            ui.text("25%").font_scale(1);
                            ui.text("1/(1+2+1)").font_scale(0);
                        });
                    });
                });
            });

            ui.text("Total flex = 4. Each gets (flex/4) of remaining space.").font_scale(0).color(color(150, 150, 150));
        });
    }

    // Demo 8: Spacer widget
    fn demo_spacer(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
            ui.text("Spacer Widget").font_scale(2);
            ui.text("spacer is an empty expanded that takes up remaining space").font_scale(0);

            // Example 1: Push content to edges
            ui.hstack().spacing(0.0).padding(10.0).background_color(color(60, 60, 70)).children(|ui| {
                ui.text("Left").font_scale(1).color(color(255, 200, 200));
                // Takes all remaining space
                ui.spacer();
                ui.text("Right").font_scale(1).color(color(200, 200, 255));
            });

            ui.text("spacer pushes content to edges").font_scale(0).color(color(150, 150, 150));

            // Example 2: Center content
            ui.hstack().spacing(0.0).padding(10.0).background_color(color(60, 60, 70)).children(|ui| {
                ui.spacer();
                ui.text("Centered").font_scale(1).color(color(200, 255, 200));
                ui.spacer();
            });

            ui.text("Two spacers = centered content").font_scale(0).color(color(150, 150, 150));

            // Example 3: Spacer with flex
            ui.hstack().spacing(0.0).padding(10.0).background_color(color(60, 60, 70)).children(|ui| {
                ui.text("A").font_scale(1);
                // 1/3 of space
                ui.spacer().flex(1);
                ui.text("B").font_scale(1);
                // 2/3 of space
                ui.spacer().flex(2);
                ui.text("C").font_scale(1);
            });

            ui.text("spacer(flex: N) for proportional spacing").font_scale(0).color(color(150, 150, 150));
        });
    }

    // Demo 9: Flexible vs Expanded
    fn demo_flexible_vs_expanded(&self, ui: &mut Ui<Self>) {
        ui.vstack().spacing(10.0).padding(20.0).children(|ui| {
            ui.text("Flexible vs Expanded").font_scale(2);
            ui.text("flexible allocates space but child uses natural size").font_scale(0);

            // Expanded: child fills allocated space
            ui.hstack().spacing(0.0).padding(10.0).background_color(color(60, 60, 70)).children(|ui| {
                ui.text("Fixed").font_scale(1);
                ui.expanded().children(|ui| {
                    ui.hstack().background_color(color(100, 60, 60)).padding(10.0).children(|ui| {
                        ui.text("expanded: fills space").font_scale(1).color(color(255, 200, 200));
                    });
                });
            });

            ui.text("expanded { child } - child is FORCED to fill").font_scale(0).color(color(150, 150, 150));

            // Flexible: child stays natural size
            ui.hstack().spacing(0.0).padding(10.0).background_color(color(60, 60, 70)).children(|ui| {
                ui.text("Fixed").font_scale(1);
                ui.flexible().children(|ui| {
                    ui.hstack().background_color(color(60, 100, 60)).padding(10.0).children(|ui| {
                        ui.text("flexible: natural").font_scale(1).color(color(200, 255, 200));
                    });
                });
            });

            ui.text("flexible { child } - child uses NATURAL size").font_scale(0).color(color(150, 150, 150));

            // Side by side comparison
            ui.hstack().spacing(10.0).padding(10.0).background_color(color(50, 50, 60)).children(|ui| {
                ui.expanded().children(|ui| {
                    ui.vstack().padding(10.0).background_color(color(70, 50, 50)).children(|ui| {
                        ui.text("Expanded").font_scale(1).color(color(255, 200, 200));
                        ui.text("Child fills").font_scale(0);
                    });
                });

                ui.flexible().children(|ui| {
                    ui.vstack().padding(10.0).background_color(color(50, 70, 50)).children(|ui| {
                        ui.text("Flexible").font_scale(1).color(color(200, 255, 200));
                        ui.text("Natural size").font_scale(0);
                    });
                });
            });

            ui.text("Same flex factor, different fit behavior").font_scale(0).color(color(150, 150, 150));
        });
    }
}

// Helper to create colors (the original's `a = 255` parameter, which no call passes, is the opaque `Color::new`)
fn color(r: u8, g: u8, b: u8) -> Color {
    Color::new(r, g, b)
}
