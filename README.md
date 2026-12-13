# crymbleui-rs

[![Release build](https://github.com/wolfgang371/crymbleui-rs/actions/workflows/release.yml/badge.svg)](https://github.com/wolfgang371/crymbleui-rs/actions/workflows/release.yml)
[![Latest tag](https://img.shields.io/github/v/tag/wolfgang371/crymbleui-rs?label=release&sort=semver)](https://github.com/wolfgang371/crymbleui-rs/releases/latest)
[![Rust](https://img.shields.io/badge/made%20with-Rust-b7410e?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Engine: crymbleui](https://img.shields.io/badge/engine-crymbleui-black?logo=crystal&logoColor=white)](https://github.com/wolfgang371/crymbleui)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[crymbleui](https://github.com/wolfgang371/crymbleui) for Rust: desktop GUIs in plain Rust, on a retained,
reactive widget engine with a virtual grid for very large tables.

You write the UI against a typed builder; your state is an ordinary struct; actions are closures that get the
state. There is no markup language and no macro DSL: the UI is Rust, checked by the Rust compiler.

- Linux; Windows is built and tested, not yet supported ([Limits](#limits)). Not on crates.io yet: see
  [Installation](#installation).
- The engine is [crymbleui](https://github.com/wolfgang371/crymbleui) 1.13.1, linked in as a static
  library. [Try its showcase in a browser](https://wolfgang371.github.io/crymbleui/) to see the widgets.
- **Try it:** each release attaches the showcase, written in Rust, as a Linux AppImage:
  [crymbleui-rs-showcase-linux-x86_64.AppImage](https://github.com/wolfgang371/crymbleui-rs/releases/latest/download/crymbleui-rs-showcase-linux-x86_64.AppImage)
  (`chmod +x`, then run it; it needs libfuse2, or `--appimage-extract-and-run`). The release also builds it for
  Windows, as one self-contained executable that starts without a console window:
  [crymbleui-rs-showcase-windows-x86_64.exe](https://github.com/wolfgang371/crymbleui-rs/releases/latest/download/crymbleui-rs-showcase-windows-x86_64.exe)
  (built by the release and tried on Windows, not yet supported - see [Limits](#limits)). From a checkout:
  `cargo run -p ports --bin showcase` (see [Building the engine](#building-the-engine)).

## Installation

```bash
cargo add crymbleui
cargo run
```

That is all, once crymbleui is on crates.io - it is not there yet. Every release after 0.2.1 packages the crate
together with its prebuilt engine, builds a fresh program from exactly those packages on a machine without Crystal
(below), and attaches them to the release; a release becomes public only once its packages passed and are attached.
Publishing them on crates.io comes next. Until then, use it from a checkout
([Building the engine](#building-the-engine)).

Nothing else is installed: no Crystal, no environment variable, no setup step, and crymbleui's build script uses no
network (cargo downloads the crates, as for any dependency). The engine comes prebuilt in a second crate,
`crymbleui-engine-<target>`, which cargo takes for your platform at exactly crymbleui's version; it is linked into your
program, which then runs wherever you copy it on that machine.

- **Linux** x86_64, glibc 2.35 or newer (Ubuntu 22.04 and newer, Debian 12, a current Fedora): it needs the system
  libraries every desktop has (X11, Xrandr, Xcursor, Xi, udev, freetype, the C++ runtime), no development package.
- **Windows** x86_64 (MSVC): the engine is built for the static C runtime, so a project sets that once, with two
  lines in its `.cargo/config.toml` (and, for doctests that use crymbleui, `rustdocflags` with the same value under
  `[build]`); without them the build stops and names them:

  ```toml
  [target.x86_64-pc-windows-msvc]
  rustflags = ["-C", "target-feature=+crt-static"]
  ```

- Any other target has no prebuilt engine: build it from a checkout ([Building the engine](#building-the-engine)) and
  name its directory in `CRYMBLEUI_LIB_DIR`.

What each release checks before it attaches the packages: a fresh `cargo new` program adds crymbleui from them alone,
in plain Ubuntu 22.04 and 24.04 containers that hold only rustup, gcc and those runtime libraries, and on a clean
Windows machine with the two lines; it builds, runs its tests headless, and runs again as a copy in another directory.

## What it looks like

The showcase, ported like every other app: a menu bar, six panels (controls, a scroll view, drag and drop, a
recursive grid, a matrix, images and custom widgets), a popup and a status bar. The picture is the Rust
program's own window (`cargo run -p ports --bin showcase`); [crymbleui's showcase](https://wolfgang371.github.io/crymbleui/)
is the same app in the browser.

![The showcase, built from Rust](docs/showcase.png)

For the rest, see [crymbleui's README](https://github.com/wolfgang371/crymbleui#readme): each of its 30 tutorials is
shown there with a screenshot beside its Crystal code, and each has its Rust port in `rust/ports/src/`
(`cargo run -p ports --bin port -- tutorial_05`).

## What the code looks like

A todo list with a counter, a checkbox, a text input, a scrolled list and a custom-drawn gauge: the whole program,
`main` included.

```rust,no_run
use crymbleui::{App, BoxConstraints, Color, CustomWidget, Painter, Rect, Size, Ui, Vec2};

#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub key: String, pub title: String, pub done: bool }

#[derive(Default)]
pub struct Todo { pub count: i32, pub show_done: bool, pub name: String,
                  pub level: f64, pub items: Vec<Item>, pub clicks: Vec<f64> }

impl App for Todo {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Todo", 420, 400).children(|ui| {
            ui.vstack().id("main").spacing(6).children(|ui| {
                ui.text(format!("Count: {}", self.count)).id("count");
                ui.hstack().children(|ui| {
                    ui.button("Inc").id("inc").action(|s| s.count += 1);
                    ui.checkbox("Show done", self.show_done).id("show_done")
                        .action(|s| s.show_done = !s.show_done);
                });
                ui.text_input().value(&self.name).id("name").placeholder("Name").action(|s, v| s.name = v);
                let hello = if self.name.is_empty() { "Hello, nobody".into() } else { format!("Hello, {}", self.name) };
                ui.text(hello).id("hello");
                ui.scroll_view().id("list").max_height(90).children(|ui| {
                    ui.vstack().spacing(2).children(|ui| {
                        for item in self.items.iter().filter(|i| self.show_done || !i.done) {
                            let key = item.key.clone();
                            ui.hstack().id(format!("row_{}", item.key)).children(|ui| {
                                ui.text(&item.title);
                                ui.button("x").id(format!("del_{}", item.key))
                                    .action(move |s| s.items.retain(|i| i.key != key));
                            });
                        }
                    });
                });
                let level = self.level;
                ui.custom(Gauge { value: self.level, ..Gauge::default() })
                    .id("gauge").action(move |s| s.clicks.push(level));
            });
        });
    }
}

crymbleui::data! {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Gauge { pub value: f64 = 0.0, pub color: Color = Color::new(0x30, 0x80, 0xff) }
}

impl CustomWidget for Gauge {
    fn measure(&self, c: BoxConstraints) -> Size { c.constrain(Size::new(100.0, 16.0)) }
    fn paint(&self, b: Rect, p: &mut Painter) {
        let (w, h) = (b.width, b.height);
        p.fill_rect(Rect::new(0, 0, w, h), Color::new(0x20, 0x20, 0x20));
        p.fill_rect(Rect::new(2, 2, (w - 4.0) * self.value, h - 4.0), self.color);
        p.draw_text(format!("{}%", (self.value * 100.0).round() as i32), Vec2::new(4, 2), Color::WHITE).font_scale(-1);
    }
}

fn main() -> Result<(), crymbleui::Error> { crymbleui::run(Todo::default) }
```

This block is compiled by the crate's doctests, as every Rust block of this file is.

## What you get

- **The whole widget set of crymbleui**: stacks, flows, tabs, panels, menus, scroll views, text inputs, checkboxes,
  single- and multi-select combo boxes, trees, images, drag and drop, themes (light and dark).
- **A virtual matrix of any size**, e.g. 10,000 x 10,000 arbitrary cells (tutorial 22 switches to that size at a
  click): it pulls a cell only when it comes into view, so rows and columns are not a cost. Every cell is a widget
  of your choice; sticky headers, merged cells, in-cell editing; your Rust type answers through one trait, `Grid`.
- **Rebuilds only when you write the state.** An action that only reads it costs no rebuild; a rebuild is
  reconciled against the live widgets, so focus, carets and scroll positions stay.
- **Two-way binding**: `let name = ui.bind(|s| &mut s.name); ui.text_input().bind(name);` - an edit writes the
  field at once, with no action and no rebuild.
- **Handles** to live widgets (`s.find::<Button>("id")`, `b.set_enabled(false)`): a write shows in the next frame
  without a rebuild.
- **Custom widgets and containers in Rust**: a type that measures and paints itself (`CustomWidget`), or a
  container of your own with its children (`Composite`).
- **Timers, a clock, worker threads**: `s.after(..)`, `s.every(..)`, and `s.spawn(..)` with a `Mailbox` that posts
  closures back to the GUI thread.
- **Tests without a window**: `crymbleui::testing` drives an app under `cargo test` - click, type, drag, hover,
  advance the clock - and reads the widget tree, the pixels and the text drawn.

Each of these, with its rules, limits and measured cost, is in [docs/REFERENCE.md](docs/REFERENCE.md).

## How it works

The builder is not written by hand. crymbleui's vocabulary - its builders, their parameters and the value types
they take - is derived from crymbleui's own builder signatures and written out as a text dump; the `crymbleui`
crate generates its Rust API from that dump when it is built. crymbleui itself (Crystal) is linked into the Rust
program as a static library, and Rust owns `main`. On every rebuild the Rust side produces one encoded tree, which
the Crystal host replays into crymbleui's real builders, and crymbleui reconciles it as it does for a Crystal
application. When crymbleui gains a widget or an option, the dump is regenerated and the Rust API follows.

The one macro, `crymbleui::data!`, is optional: it writes a custom widget's `Wire` and `Default` from one field
list; a hand-written `impl Wire` and `Default` is the macro-free path.

## How it is checked

All 30 tutorials and 17 examples of crymbleui are ported to Rust (`rust/ports/src/`, each file mirroring its
Crystal original). Every port is played by scripted steps and compared, at every snapshot, with what its original
shows: the same widget tree, 0 differing pixels, the same text and the same images drawn, and what it prints
(`cargo test -p ports --test sweep`). The library's pure parts run under Miri.

## Limits

- Supported on Linux only so far. Windows is built by the release (the showcase above, and the prebuilt engine, which
  a fresh program on a clean Windows machine builds and runs headless), and the showcase has been started on a Windows
  machine and works; it is not yet supported: building the engine on Windows from a checkout is not described here,
  and the port comparison above runs on Linux only.
- Building the engine yourself (from a checkout, or for another target) needs a Crystal compiler besides Rust.
- A custom widget written in Rust answers a click only: no focus, keys or hover yet, and it paints with plain
  colours, so it does not follow a theme change.
- In a matrix: no copy and paste yet, and no handle to a widget inside a cell.
- A theme of the app's own (crymbleui's `Theme.register`) is not offered yet.

The full list is at the end of [docs/REFERENCE.md](docs/REFERENCE.md#not-yet).

## Building the engine

For contributors, and for a target without a prebuilt engine. In its own repository the crate does not use the
engine crates: it links crymbleui as a static library built from this repository's `host/`, so that library is built
first. What it takes: Rust 1.88 or later (edition 2024), Crystal 1.20 or later with `shards`, and a checkout of
crymbleui 1.13.1, the version `host/shard.yml` names. A crymbleui checkout carries its SFML libraries
(`locallib/`); nothing else is installed.

```bash
git clone https://github.com/wolfgang371/crymbleui.git
git clone https://github.com/wolfgang371/crymbleui-rs.git && cd crymbleui-rs
printf 'dependencies:\n  crymble-ui:\n    path: %s\n' "$PWD/../crymbleui" > host/shard.override.yml
make -C host lib       # shards install, then two Crystal compiles: libcrymbleui.a, .link and .vocab in host/bin/debug/
```

Then a program of your own, beside the checkout, with the example above as its `src/main.rs`:

```bash
cd .. && cargo new todo && cd todo
cargo add crymbleui --path ../crymbleui-rs/rust/crymbleui
cargo run                # the example's window
```

The crate (as a path or git dependency too) finds the library in its own repository, `host/bin/debug/` (`host/bin/release/` for `cargo ... --release`,
built by `make -C host lib PROFILE=release`). `CRYMBLEUI_LIB_DIR` names another directory holding the three files
(`libcrymbleui.a`, `libcrymbleui.link`, `libcrymbleui.vocab`), a library built elsewhere: `CRYMBLEUI_LIB_DIR=/path/to/lib
cargo build`. No environment step otherwise: the SFML libraries are linked into the target directory, which cargo puts
on the loader path of `cargo run` and `cargo test`; a program run outside cargo needs crymbleui's `setup.sh` for them
(`source ../crymbleui/setup.sh`).

This repository's own tests and ports, from the checkout:

```bash
make -C host golden                    # the port sweep's goldens into host/bin/debug/
cd rust && cargo test --workspace
cargo run -p ports --bin todo          # the todo app in a window
cargo run -p ports --bin showcase      # crymbleui's showcase, ported, in a window
cargo run -p ports --bin port -- tutorial_05   # a ported tutorial in a window
cd .. && tools/crosscheck.sh
```

After a change in `host/src/`, run `make -C host lib` again: cargo refuses a library older than those sources, naming
that step.

When crymbleui changes, the dump is regenerated (`cd host && crystal run tools/dump.cr > ../rust/crymbleui/vocab.txt`)
and the builder follows; nothing else is kept by hand.

## Made by AI

crymbleui-rs is fully AI generated, as crymbleui is. Its first commit is of 20.11.2026, 21:50. At version 0.1.0 it
has, in lines of source:

- the Rust library: ~6,600, and the generator of its builder: ~3,100
- the Crystal host: ~5,600
- the 47 ported apps and their twins: ~6,400
- tests: ~19,600 of Rust, ~10,000 of Crystal specs

## Documentation

- [docs/REFERENCE.md](docs/REFERENCE.md) - every part of the crate in detail
- [host/docs/dump_format.md](host/docs/dump_format.md) - the vocabulary dump, the wire and the boundary between
  the two languages
- [host/docs/link_description.md](host/docs/link_description.md) - how a packaged crate links its prebuilt engine
- [crymbleui](https://github.com/wolfgang371/crymbleui) - the engine: its tutorials, its widgets and its docs apply
  here too, since each Rust builder carries the Crystal builder's name and arguments

## Licence

MIT, see [LICENSE](LICENSE).
