//! The wire (host/docs/dump_format.md, "The wire"): a value is written and read by its declared type alone,
//! little-endian, no schema and no tags; both sides read the same dump.
#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::time::Duration;

/// Reads values off a byte string the boundary handed over (a payload, a call's result, a widget's data)
pub struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
    // the custom widget or drag type whose data this is (its refusals name it)
    of: Option<&'static str>,
}

impl<'a> Reader<'a> {
    /// A reader at the start of `b`
    pub fn new(b: &'a [u8]) -> Self {
        Reader { b, pos: 0, of: None }
    }

    /// A reader of the data of the custom widget or drag type `of`: every refusal names the type
    pub(crate) fn of(b: &'a [u8], of: &'static str) -> Self {
        Reader {
            b,
            pos: 0,
            of: Some(of),
        }
    }

    /// Bytes that do not read as their type: a panic saying what (and whose data, for a custom widget's or a drag's)
    pub(crate) fn refuse(&self, what: std::fmt::Arguments<'_>) -> ! {
        match self.of {
            None => panic!("crymbleui: {what}"),
            Some(t) => {
                panic!("crymbleui: the data of a `{t}`: {what} (its `Wire::get` reads other than its `put` wrote)")
            }
        }
    }

    /// The next `n` bytes; past the end is a panic naming the position (a payload that does not match its type)
    pub(crate) fn take(&mut self, n: usize) -> &'a [u8] {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.b.len());
        let Some(end) = end else {
            self.refuse(format_args!(
                "read {n} bytes at {} of {}: the bytes do not match their type",
                self.pos,
                self.b.len()
            ))
        };
        let s = &self.b[self.pos..end];
        self.pos = end;
        s
    }

    /// The bytes not read yet
    pub(crate) fn rest(&self) -> usize {
        self.b.len() - self.pos
    }
}

/// A value crossing the boundary by its type: crymbleui's wire kinds (host/docs/dump_format.md, "The wire").
/// Implemented for every field type that can cross: `String`, `i32`, `u8`, `bool`, `f64`, `Duration` (crymbleui's
/// `Time::Span`), `Cow<'static, [u8]>` (`Bytes`), `Option<T>`, `Vec<T>` (`Array(T)`), `BTreeSet<T>` (`Set(T)`), `DragData`, and every generated enum, flags type and value struct. A custom
/// widget's data is a struct of such fields: `crymbleui::data!` writes its `Wire`, or a hand `impl` reads and writes
/// the fields in order. A field type with an inherent `get` of its own (`DragData`'s typed read, std's `BTreeSet::get`)
/// reads as `<DragData as Wire>::get(r)`: `DragData::get(r)` does not compile.
pub trait Wire: Sized {
    /// The type's name where crymbleui names a widget by its class: a custom widget's default
    /// [`label`](crate::CustomWidget::label), a composite's segment of the path id. [`data!`](crate::data) writes the
    /// struct's name; a hand `impl` writes its own (default None: crymbleui's class name, `ForeignWidget`)
    const NAME: Option<&'static str> = None;
    /// Append the value's bytes
    fn put(&self, o: &mut Vec<u8>);
    /// Read a value written by `put` (or by crymbleui's `Wire.write` for the same type)
    fn get(r: &mut Reader<'_>) -> Self;
}

macro_rules! wire_num {
    ($($t:ty),*) => {$(
        impl Wire for $t {
            fn put(&self, o: &mut Vec<u8>) {
                o.extend_from_slice(&self.to_le_bytes())
            }
            fn get(r: &mut Reader<'_>) -> Self {
                let mut b = [0; size_of::<$t>()];
                b.copy_from_slice(r.take(size_of::<$t>()));
                <$t>::from_le_bytes(b)
            }
        }
    )*};
}
wire_num!(u8, i32, f64);

impl Wire for bool {
    fn put(&self, o: &mut Vec<u8>) {
        o.push(u8::from(*self))
    }
    fn get(r: &mut Reader<'_>) -> Self {
        match r.take(1)[0] {
            0 => false,
            1 => true,
            b => r.refuse(format_args!("a bool is 0 or 1, not {b}")),
        }
    }
}

/// `u32` length, then the UTF-8 bytes
pub(crate) fn put_str(o: &mut Vec<u8>, s: &str) {
    put_len(o, s.len());
    o.extend_from_slice(s.as_bytes());
}

/// A length or a count: `u32`
pub(crate) fn put_len(o: &mut Vec<u8>, n: usize) {
    let n = u32::try_from(n).unwrap_or_else(|_| panic!("crymbleui: {n} does not fit the wire's u32 length"));
    o.extend_from_slice(&n.to_le_bytes());
}

/// `u32` length, then the bytes (crymbleui's `Bytes`)
pub(crate) fn put_bytes(o: &mut Vec<u8>, b: &[u8]) {
    put_len(o, b.len());
    o.extend_from_slice(b);
}

pub(crate) fn get_len(r: &mut Reader<'_>) -> usize {
    get_u32(r) as usize
}

/// A `u32` (a length, a slot, a cell's id)
pub(crate) fn get_u32(r: &mut Reader<'_>) -> u32 {
    let mut b = [0; 4];
    b.copy_from_slice(r.take(4));
    u32::from_le_bytes(b)
}

/// A count, then `item` read that many times. The vector grows with the items read, never by the count alone: a
/// count that lies (data a hand `Wire` misreads) runs out of bytes, a panic, never an allocation that aborts
pub(crate) fn get_items<T>(r: &mut Reader<'_>, mut item: impl FnMut(&mut Reader<'_>) -> T) -> Vec<T> {
    let n = get_len(r);
    let mut v = Vec::with_capacity(n.min(r.rest()));
    for _ in 0..n {
        v.push(item(r));
    }
    v
}

impl Wire for String {
    fn put(&self, o: &mut Vec<u8>) {
        put_str(o, self)
    }
    fn get(r: &mut Reader<'_>) -> Self {
        let n = get_len(r);
        match std::str::from_utf8(r.take(n)) {
            Ok(s) => s.to_string(),
            Err(e) => r.refuse(format_args!("a string that is not UTF-8: {e}")),
        }
    }
}

/// `u32` length, then the bytes (crymbleui's `Bytes`): borrowed bytes cross without a copy of their own, and bytes
/// read are owned. A length the rest cannot hold is refused before anything is copied
impl Wire for Cow<'static, [u8]> {
    fn put(&self, o: &mut Vec<u8>) {
        put_bytes(o, self)
    }
    fn get(r: &mut Reader<'_>) -> Self {
        let n = get_len(r);
        Cow::Owned(r.take(n).to_vec())
    }
}

/// `u8` 0, or `u8` 1 and the value
impl<T: Wire> Wire for Option<T> {
    fn put(&self, o: &mut Vec<u8>) {
        match self {
            None => o.push(0),
            Some(v) => {
                o.push(1);
                v.put(o)
            }
        }
    }
    fn get(r: &mut Reader<'_>) -> Self {
        match u8::get(r) {
            0 => None,
            1 => Some(T::get(r)),
            t => r.refuse(format_args!("a nilable's tag is 0 or 1, not {t}")),
        }
    }
}

/// `u32` count, then each item (crymbleui's `Array(T)`)
impl<T: Wire> Wire for Vec<T> {
    fn put(&self, o: &mut Vec<u8>) {
        put_len(o, self.len());
        for v in self {
            v.put(o)
        }
    }
    fn get(r: &mut Reader<'_>) -> Self {
        get_items(r, T::get)
    }
}

/// `u32` count, then each member once (crymbleui's `Set(T)`), written in the set's order (ascending); a member read
/// twice is refused: the bytes are not a set
impl<T: Wire + Ord> Wire for BTreeSet<T> {
    fn put(&self, o: &mut Vec<u8>) {
        put_len(o, self.len());
        for v in self {
            v.put(o)
        }
    }
    fn get(r: &mut Reader<'_>) -> Self {
        let n = get_len(r);
        let mut s = BTreeSet::new();
        for i in 0..n {
            if !s.insert(T::get(r)) {
                r.refuse(format_args!(
                    "a set's member at position {i} (from 0) is one it holds already: the bytes are not a set"
                ))
            }
        }
        s
    }
}

/// `i64` nanoseconds (crymbleui's `Time::Span`); a longer duration than 292 years is refused, as is a negative span
impl Wire for Duration {
    fn put(&self, o: &mut Vec<u8>) {
        let ns = i64::try_from(self.as_nanos())
            .unwrap_or_else(|_| panic!("crymbleui: {self:?} is longer than a Time::Span"));
        o.extend_from_slice(&ns.to_le_bytes())
    }
    fn get(r: &mut Reader<'_>) -> Self {
        let mut b = [0; 8];
        b.copy_from_slice(r.take(8));
        let ns = i64::from_le_bytes(b);
        match u64::try_from(ns) {
            Ok(ns) => Duration::from_nanos(ns),
            Err(_) => r.refuse(format_args!("a negative Time::Span ({ns} ns) is no Duration")),
        }
    }
}

/// A struct whose fields cross the boundary (a custom widget's data): defines the struct and its `Wire` (the fields in
/// order, its [`NAME`](crate::Wire::NAME) the struct's name) and, when every field has a `= default`, its `Default`.
/// Optional sugar: a hand `impl Wire` plus `Default` is the same.
///
/// ```
/// crymbleui::data! {
///     #[derive(Clone, Debug, PartialEq)]
///     pub struct Gauge { pub value: f64 = 0.0, pub color: crymbleui::Color = crymbleui::Color::new(0x30, 0x80, 0xff) }
/// }
/// assert_eq!(Gauge::default().value, 0.0);
/// ```
#[macro_export]
macro_rules! data {
    (@struct $(#[$m:meta])* $v:vis struct $name:ident { $($(#[$fm:meta])* $fv:vis $f:ident : $t:ty),* }) => {
        $(#[$m])* $v struct $name { $($(#[$fm])* $fv $f: $t),* }
        impl $crate::Wire for $name {
            const NAME: ::core::option::Option<&'static str> = ::core::option::Option::Some(::core::stringify!($name));
            fn put(&self, o: &mut ::std::vec::Vec<u8>) { $($crate::Wire::put(&self.$f, o);)* }
            fn get(r: &mut $crate::Reader<'_>) -> Self { $name { $($f: $crate::Wire::get(r)),* } }
        }
    };
    ($(#[$m:meta])* $v:vis struct $name:ident { $($(#[$fm:meta])* $fv:vis $f:ident : $t:ty = $d:expr),* $(,)? }) => {
        $crate::data! { @struct $(#[$m])* $v struct $name { $($(#[$fm])* $fv $f : $t),* } }
        impl ::core::default::Default for $name {
            fn default() -> Self { $name { $($f: $d),* } }
        }
    };
    ($(#[$m:meta])* $v:vis struct $name:ident { $($(#[$fm:meta])* $fv:vis $f:ident : $t:ty),* $(,)? }) => {
        $crate::data! { @struct $(#[$m])* $v struct $name { $($(#[$fm])* $fv $f : $t),* } }
    };
}
