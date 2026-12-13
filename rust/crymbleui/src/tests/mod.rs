// The crate's tests: those that need no library (the generator, the wire, the encoder, the runtime core) run under
// Miri (`custom`: custom widgets through the measure and paint trampolines); `headless` calls the library.
// `crosscheck` writes the builds tools/crosscheck.sh replays in the host (ignored by a plain `cargo test`).
mod crosscheck;
mod custom;
mod decode;
mod drag;
mod encode;
mod generator;
mod grid;
mod handles;
mod headless;
mod hooks;
mod hover;
mod library_source;
mod mailbox;
mod msvc_link;
mod runtime;
mod timers;
mod wire;

pub(crate) use decode::panic_text;
