// ports/src/badges.rs: an app of badges (badge.rs), for the badge's comparison with its Crystal twin
// (host/spec/twins/badges.cr): "More" multiplies the unread count, so the second badge's label grows and it lays out
// again; a click on that badge counts. The badges have no ids: each is named by its label, as its twin's are.
use crate::badge::Badge;
use crymbleui::{App, Color, Ui};

pub struct Badges {
    pub unread: i32,
    pub opened: i32,
}

pub mod ids {
    pub const MAIN: &str = "main";
    pub const MORE: &str = "more";
    pub const OPENED: &str = "opened";
}

impl App for Badges {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Badges", 320, 160).children(|ui| {
            ui.vstack().id(ids::MAIN).spacing(6).children(|ui| {
                ui.hstack().spacing(4).children(|ui| {
                    ui.custom(Badge {
                        label: "New".into(),
                        ..Badge::default()
                    });
                    ui.custom(Badge {
                        label: format!("{} unread", self.unread),
                        color: Color::new(0xc0, 0x30, 0x30),
                        ..Badge::default()
                    })
                    .action(|s| s.opened += 1);
                });
                ui.custom(Badge {
                    label: "A longer label, larger".into(),
                    font_scale: 1,
                    color: Color::new(0x60, 0x30, 0x90),
                    ..Badge::default()
                });
                ui.button("More").id(ids::MORE).action(|s| s.unread *= 10);
                ui.text(format!("Opened: {}", self.opened)).id(ids::OPENED);
            });
        });
    }
}

impl Default for Badges {
    fn default() -> Self {
        Badges { unread: 3, opened: 0 }
    }
}
