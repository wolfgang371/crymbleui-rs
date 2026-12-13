//! crymbleui from Rust. The UI is written in Rust with a builder GENERATED from crymbleui's own vocabulary (the dump
//! of its builder signatures): one method per element, its required arguments in the call, its optional ones as
//! setters, its block as `.action(..)`, `.children(..)` or `.rows(..)` - or, for a block with no empty value (one that
//! makes the one widget the element is: `ui.unplaced(|ui| ..)`), as the method's last argument. `build` runs on every
//! rebuild, as crymbleui's `App#build` does; its tree crosses to crymbleui as one byte string, replayed into the real
//! builders.
//!
//! ```
//! use crymbleui::{App, Ui};
//! struct Todo { count: i32, name: String }
//! impl App for Todo {
//!     fn build(&self, ui: &mut Ui<Self>) {
//!         ui.window("Todo", 420, 400).children(|ui| {
//!             ui.text(format!("Count: {}", self.count)).id("count");
//!             ui.button("Inc").id("inc").action(|s| s.count += 1);
//!             ui.text_input().value(&self.name).action(|s, v| s.name = v);
//!         });
//!     }
//! }
//! ```
//!
//! An action is a closure over the state when it runs (`s`, a [`State`]), never the state of the build that made it
//! (`self`); after it changed the state, crymbleui rebuilds. Ids are plain strings the app names. Everything runs on crymbleui's GUI thread:
//! [`run`] opens the app's window and returns when it closes; [`testing`] runs it without one, under `cargo test`.
//!
//! An image is crymbleui's [`ImageSource`]: a key and the image's bytes, or no bytes and the key is a path read when
//! the image is first drawn - an image by key or path alone is written `ui.image("photos/cat.png")`, no
//! `ImageSource` needed (one without bytes spells its `None` with a type: `None::<&[u8]>`). Bytes the program carries
//! (`include_bytes!`, the form of crymbleui's `embed_image`) are borrowed and bytes read at run time (a `Vec<u8>`) moved
//! in: Rust copies neither. Name a source once and show it by reference, `ui.image(&logo)`, as often as it appears.
//!
//! The key must identify the bytes: crymbleui keeps each image's texture under its key for the life of the process, so
//! other bytes under a key already drawn show the first image, and the same bytes under two keys are loaded twice.
//!
//! What an image costs: its bytes cross with every build that places it, as every argument does - written into the
//! build's stream, and copied once more by crymbleui's side into the `Image` it makes (a fresh allocation per image
//! per build; the texture is read from them only when it is first drawn). An app that rebuilds often with large
//! images pays that copy each time; an app without images pays nothing.
//!
//! What a test sees of an image: [`testing::Headless`] lays an image out but draws none of its pixels, so a headless
//! test (and the port sweep) proves an image's place and size only; a wrong key, wrong bytes or a wrong tint is not
//! seen there. Read them back through a handle, or look in a real window.
//!
//! ```
//! use crymbleui::{App, ImageSource, Ui};
//! const LOGO_PNG: &[u8] = &[0x89, b'P', b'N', b'G']; // in an app: include_bytes!("logo.png")
//! struct Gallery;
//! impl App for Gallery {
//!     fn build(&self, ui: &mut Ui<Self>) {
//!         let logo = ImageSource::new("logo.png", Some(LOGO_PNG));
//!         ui.window("Gallery", 300, 200).children(|ui| {
//!             ui.image(&logo).width(64.0).height(64.0);
//!             ui.image(&logo).width(16.0).height(16.0);
//!             ui.image("photos/cat.png"); // a path
//!         });
//!     }
//! }
//! ```
//!
//! A STATEMENT places no widget: `ui.on_closed(|s| ..)` (crymbleui's `on_closed`) runs its closure when the window's
//! close is asked, instead of quitting - or, written directly in a `window_panel`'s block, instead of closing that panel.
//! crymbleui keeps it, not the build: the window's until a build sets it again (one set by an earlier build still runs),
//! a panel's until its build is replaced; the closure is dropped then, never while it runs. A FUNCTION argument is a
//! closure crymbleui calls for a value while it lays out (`.summary(..)`, the closed multi-select box's text): it gets
//! its arguments alone, borrowed, and answers at once; the live build's is the one asked. It gets no state; a call that
//! reaches crymbleui from inside it (`find`, a handle's setter) lands as it would from a Crystal proc during layout,
//! and `after` or `every` inside it panics, naming why (a function keeps nothing).
//!
//! ```
//! use crymbleui::{App, Ui};
//! use std::collections::BTreeSet;
//! const VEGGIES: [&str; 3] = ["Pea", "Bean", "Kale"];
//! #[derive(Default)]
//! struct Garden { picked: BTreeSet<i32>, closes: i32 }
//! impl App for Garden {
//!     fn build(&self, ui: &mut Ui<Self>) {
//!         ui.window("Garden", 300, 200).children(|ui| {
//!             ui.on_closed(|s| s.closes += 1); // the window stays open: count the asks instead
//!             ui.combo_box_items(&VEGGIES, &self.picked)
//!                 .summary(|set| format!("{} of {}", set.len(), VEGGIES.len()))
//!                 .action(|s, set| s.picked = set);
//!             ui.window_panel("Tools", 10.0, 60.0, 160.0, 100.0).id("tools").children(|ui| {
//!                 ui.on_closed(|_| println!("the panel stays")); // its close asked: it stays open
//!                 ui.text("t");
//!             });
//!         });
//!     }
//! }
//! ```
//!
//! THE THEME is crymbleui's, one for the process: [`Theme::set`] switches it at once, from [`App::start`], an action or
//! a timer, as Crystal's `Theme.set(:dark)`, and [`Theme::current`] answers its colours and constants. A widget whose
//! colour follows the theme repaints at the next frame; a colour a build read keeps its value until the next rebuild
//! reads it again. Inside `build` the switch panics, naming why: crymbleui replays a build after it returns, so the
//! switch would reach the elements written before it. The window's background is the app's
//! [`App::app_background_color`], read every frame. A headless app ([`testing`]) starts in the light theme, whatever
//! the app before it left; [`run`]'s app starts in it too, and sets another in [`App::start`].
//!
//! ```
//! use crymbleui::{App, Theme, ThemeName, Ui};
//! #[derive(Default)]
//! struct Night { dark: bool }
//! impl App for Night {
//!     fn build(&self, ui: &mut Ui<Self>) {
//!         ui.window("Night", 300, 120).children(|ui| {
//!             // read in the build: the colour of the theme now, kept until the next rebuild
//!             ui.vstack().background_color(Theme::current().panel_background).children(|ui| {
//!                 ui.text(format!("Theme: {}", if self.dark { ThemeName::Dark } else { ThemeName::Light }));
//!                 ui.button("Switch").action(|s| {
//!                     s.dark = !s.dark; // a write: the app rebuilds, and reads the new theme
//!                     Theme::set(if s.dark { ThemeName::Dark } else { ThemeName::Light });
//!                 });
//!             });
//!         });
//!     }
//! }
//! ```
#![deny(unsafe_code)]
#![deny(missing_docs)]

mod app;
mod binding;
mod boundary;
#[doc(hidden)]
pub mod compile_errors;
mod composite;
mod custom;
mod drag;
mod error;
mod grid;
mod handle;
mod mailbox;
#[doc(hidden)]
pub mod rt;
pub mod testing;
mod wire;

pub use app::{App, Rows, State, Timer, Ui, run};
pub use binding::Binding;
pub use composite::{Composite, Placed, Slot};
pub use custom::{CustomWidget, Decoration, Painter};
pub use drag::{Drag, DragData};
pub use error::Error;
pub use grid::Grid;
pub use handle::{Handle, WidgetClass};
pub use mailbox::Mailbox;
pub use wire::{Reader, Wire};

include!(concat!(env!("OUT_DIR"), "/crymbleui.rs"));

// The prebuilt engine of this target: its archives are linked by the build script (library_source.rs), nothing of it
// is named in Rust - named here, so that cargo does not call the dependency unused. Cargo.toml's target tables own
// the list of targets: the build script sets `crymbleui_engine = "<x>"` exactly for the engine crate cargo gave this
// build (library_source::engine_cfgs), so on any other target nothing is named
#[cfg(crymbleui_engine = "x86_64_pc_windows_msvc")]
use crymbleui_engine_x86_64_pc_windows_msvc as _;
#[cfg(crymbleui_engine = "x86_64_unknown_linux_gnu")]
use crymbleui_engine_x86_64_unknown_linux_gnu as _;

/// The repository's README, so that `cargo test --doc` compiles every Rust block of it (and runs those that need no
/// window): its example is the first code a new user copies.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
pub struct ReadmeDoctests;

#[cfg(test)]
extern crate self as crymbleui;
#[cfg(test)]
#[path = "../generator.rs"]
mod generator;
#[cfg(test)]
#[path = "../library_source.rs"]
mod library_source;
#[cfg(test)]
#[path = "../msvc_link.rs"]
mod msvc_link;
#[cfg(test)]
mod tests;
// The todo app and its gauge, the very files of `ports`, for the golden test of its tree and the cross-check
#[cfg(test)]
#[path = "../../ports/src/gauge.rs"]
mod gauge;
#[cfg(test)]
#[path = "../../ports/src/todo.rs"]
mod todo;
