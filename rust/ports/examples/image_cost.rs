// What an image costs per rebuild, in instructions the GUI thread retires and in bytes the GC is asked for (crymbleui's
// counters, perf events on the pinned GUI thread): a column of `n` images of tutorial-24's logo (7,471 bytes the
// program carries; or `<size>` bytes, a larger image), with their bytes and by a path (no bytes), against the same
// column without images. An image's
// bytes cross with every build that places it, and the host keeps a copy of them (the build's stream is borrowed).
// Run under `setarch -R` (one address layout).
//
//   cargo run -p ports --example image_cost [--release] [-- <samples> [<size>]]
use crymbleui::testing::{self, Counters, Headless};
use crymbleui::{App, ImageSource, Ui, Wire};

const LOGO_PNG: &[u8] = include_bytes!("../src/assets/tutorials/crystal_logo.png");
const IMAGES: usize = 8;

// `n` images (with their bytes, or by a path) beside one text, rebuilt as after an action
struct Column {
    n: usize,
    bytes: Option<&'static [u8]>,
}

impl App for Column {
    fn build(&self, ui: &mut Ui<Self>) {
        ui.window("Images", 600, 400).children(|ui| {
            ui.vstack().children(|ui| {
                ui.text("images");
                for _ in 0..self.n {
                    let src = ImageSource::new("tutorials/crystal_logo.png", self.bytes);
                    ui.image(src).width(16.0).height(16.0);
                }
            });
        });
    }
}

fn stats(mut xs: Vec<u64>) -> (u64, String) {
    xs.sort_unstable();
    let m = xs[xs.len() / 2];
    (m, format!("min {}  median {m}  max {}", xs[0], xs[xs.len() - 1]))
}

// The median instructions per build, per rebuild+frame, and GC bytes per rebuild+frame of `app`
fn arm(app: Column, n: usize) -> (u64, u64, u64) {
    let mut ui = Headless::new(app).expect("the column starts");
    let all = |c: Counters| c.instructions.expect("no perf counters here");
    let in_builds = |c: Counters| c.build_instructions.expect("no perf counters here");
    let (mut builds, mut frames, mut gc) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n + 2 {
        let a = ui.counters();
        drop(ui.state_mut());
        let b = ui.counters();
        assert_eq!(b.builds - a.builds, 1);
        if i >= 2 {
            builds.push(in_builds(b) - in_builds(a));
            frames.push(all(b) - all(a));
            gc.push(b.gc_bytes - a.gc_bytes);
        }
    }
    let (b, bs) = stats(builds);
    let (f, fs) = stats(frames);
    let (g, gs) = stats(gc);
    println!("    build {bs}\n    rebuild+frame {fs}\n    GC bytes {gs}");
    (b, f, g)
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(15);
    let size: Option<usize> = std::env::args().nth(2).and_then(|a| a.parse().ok());
    // bytes the program carries: the logo, or `size` bytes made once and kept for the program's life
    let image: &'static [u8] = match size {
        Some(size) => (0..size).map(|i| (i % 251) as u8).collect::<Vec<u8>>().leak(),
        None => LOGO_PNG,
    };
    testing::run(move || {
        let mut one = Vec::new();
        ImageSource::new("tutorials/crystal_logo.png", Some(image)).put(&mut one);
        println!(
            "an ImageSource with its bytes on the wire: {} bytes (by a path: {})",
            one.len(),
            {
                let mut p = Vec::new();
                ImageSource::new("tutorials/crystal_logo.png", None::<&[u8]>).put(&mut p);
                p.len()
            }
        );
        println!("{n} samples; {IMAGES} images a build");
        println!("  no image:");
        let none = arm(Column { n: 0, bytes: None }, n);
        println!("  {IMAGES} images by a path:");
        let path = arm(Column { n: IMAGES, bytes: None }, n);
        println!("  {IMAGES} images with their bytes:");
        let bytes = arm(
            Column {
                n: IMAGES,
                bytes: Some(image),
            },
            n,
        );
        let per = |a: u64, b: u64| (a as i64 - b as i64) / IMAGES as i64;
        println!(
            "per image (medians): by a path build {} rebuild+frame {} GC bytes {}; its bytes add build {} \
             rebuild+frame {} GC bytes {}",
            per(path.0, none.0),
            per(path.1, none.1),
            per(path.2, none.2),
            per(bytes.0, path.0),
            per(bytes.1, path.1),
            per(bytes.2, path.2)
        );
    });
}
