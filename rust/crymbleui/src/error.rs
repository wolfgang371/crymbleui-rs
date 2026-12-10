//! What can go wrong between Rust and crymbleui's library, as the caller of `run` and the tests see it
#![forbid(unsafe_code)]

use std::fmt;

/// An error of starting or running crymbleui; `Debug` prints the message (so `fn main() -> Result<(), Error>` names
/// the fix)
#[non_exhaustive]
pub enum Error {
    /// The library was derived from another vocabulary than this crate was generated from (the vocabulary handshake)
    Mismatch {
        /// `VOCABULARY_HASH` of this crate
        crate_vocabulary: u64,
        /// The library's, from its table header
        library_vocabulary: u64,
        /// The wire revision of the dump this crate was generated from
        crate_wire: u32,
        /// The library's, from its table header (0: a library older than the header's field)
        library_wire: u32,
    },
    /// Called on a thread that is not crymbleui's GUI thread
    NotGuiThread,
    /// crymbleui refused or failed (its message)
    Runtime(String),
    /// No window could be opened (its message)
    Window(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Mismatch {
                crate_vocabulary,
                library_vocabulary,
                crate_wire,
                library_wire,
            } => {
                // the revisions in words when they differ (0: a library from before its header carried one)
                let wire = match *library_wire {
                    w if w == *crate_wire => String::new(),
                    0 => format!(
                        "the library's wire revision is unknown (a library from before its header named it), this crate's {crate_wire}; "
                    ),
                    w => format!("the library's wire revision is {w}, this crate's {crate_wire}; "),
                };
                write!(
                    f,
                    "crymbleui: the crymbleui library was derived from another vocabulary or wire revision ({wire}library \
                     {library_vocabulary:#018x}, this crate {crate_vocabulary:#018x}): copy the library's libcrymbleui.vocab \
                     to rust/crymbleui/vocab.txt, review the diff and rebuild"
                )
            }
            Error::NotGuiThread => write!(f, "crymbleui: called off crymbleui's GUI thread"),
            Error::Runtime(m) => write!(f, "crymbleui: {m}"),
            Error::Window(m) => write!(f, "crymbleui: no window: {m}"),
        }
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Error {}
