//! Drag and drop: the data a drag carries, as crymbleui's `DragData` has it (host/docs/dump_format.md, the `drag`
//! kind). `ui.draggable(Some(data))` makes its children draggable, a drop zone's `on_drop` gets the data dropped.
#![forbid(unsafe_code)]

use crate::handle::{Handle, WidgetClass};
use crate::wire::{Reader, Wire, get_len, get_u32, put_len};
use std::any::TypeId;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The data a drag carries, as crymbleui's `DragData`: its type (`data_type`: what a drop zone's accept types name),
/// the text its ghost shows (`display_text`) and, for a drag type of the app's own ([`Drag`]), its value, or for a
/// drag of a widget instance ([`DragData::widget`]) that widget. Given to `ui.draggable(..)`; a drop zone's `on_drop`
/// gets it back.
///
/// ```
/// use crymbleui::{Drag, DragData};
/// crymbleui::data! {
///     // drag_drop_demo's `FileDragData`
///     pub struct FileDragData { pub path: String }
/// }
/// impl Drag for FileDragData {
///     const DATA_TYPE: &'static str = "file";
///     fn display_text(&self) -> Option<&str> {
///         Some(&self.path)
///     }
/// }
/// let d = DragData::new(FileDragData { path: "doc.txt".into() });
/// assert_eq!((d.data_type(), d.display_text()), ("file", Some("doc.txt")));
/// assert_eq!(d.get::<FileDragData>().map(|f| f.path), Some("doc.txt".into()));
/// assert!(DragData::text("Note A").get::<FileDragData>().is_none());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragData(Of);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Of {
    // crymbleui's `TextDragData`, its text
    Text(String),
    // any other: its type, its text and the bytes of a type of the app's own (none for crymbleui's other drags)
    Other {
        data_type: String,
        display_text: Option<String>,
        data: Vec<u8>,
    },
    // crymbleui's `WidgetDragData`: its widget by handle (app, generation, index), its type and text as crymbleui
    // answered them (made in Rust: "widget" and none, until it crossed)
    Widget {
        data_type: String,
        display_text: Option<String>,
        app: u32,
        generation: u32,
        index: u32,
    },
}

impl DragData {
    /// crymbleui's `TextDragData`: of type "text", its ghost showing `text`; it crosses as one (an ordinary crymbleui
    /// widget that asks `is_a?(TextDragData)` takes it), and crymbleui's reaches an `on_drop` as this
    pub fn text(text: impl Into<String>) -> Self {
        DragData(Of::Text(text.into()))
    }

    /// A drag of the app's own type (crymbleui: a `DragData` subclass): `value`'s type, its text and its fields
    pub fn new<T: Drag>(value: T) -> Self {
        let mut data = identity::<T>().to_vec();
        value.put(&mut data);
        DragData(Of::Other {
            data_type: T::DATA_TYPE.into(),
            display_text: value.display_text().map(str::to_string),
            data,
        })
    }

    /// crymbleui's `WidgetDragData` (Crystal's `WidgetDragData.new(Button.new("Item"))`): a drag of the widget instance
    /// `widget` names, made by the build being written - an unplaced element's (`ui.unplaced(|ui| ..)`: placed nowhere, as
    /// Crystal's `Button.new`), whose handle its block answers. Of type "widget"; its ghost shows the widget's
    /// `label` (a button's text), which crymbleui reads when it is dragged: `display_text()` answers it once the drag
    /// crossed back (in an `on_drop`), none before. A handle of another build (one found, one of an earlier build, a
    /// drop's) panics when the build writes the drag: crymbleui's drag holds the instance its build made.
    ///
    /// ```
    /// use crymbleui::widget::Button;
    /// use crymbleui::{App, DragData, Ui};
    /// #[derive(Default)]
    /// struct Demo {
    ///     last_drop: String,
    /// }
    /// impl App for Demo {
    ///     fn build(&self, ui: &mut Ui<Self>) {
    ///         ui.window("Drag", 300, 200).children(|ui| {
    ///             // `WidgetDragData.new(Button.new("Item"))`
    ///             let item = ui.unplaced(|ui| ui.button("Item").action(|_| {}).handle());
    ///             ui.draggable(Some(DragData::widget(item))).children(|ui| {
    ///                 ui.text("Widget");
    ///             });
    ///             ui.drop_zone(&["widget"])
    ///                 .on_drop(move |s, data, _pos| {
    ///                     // which widget: this build's item, a Button
    ///                     let mine = data.widget_as::<Button>() == Some(item);
    ///                     s.last_drop = format!("{} {mine}", data.display_text().unwrap_or_default());
    ///                 })
    ///                 .children(|ui| {
    ///                     ui.text("Widget Zone");
    ///                 });
    ///         });
    ///     }
    /// }
    /// ```
    pub fn widget<C>(widget: Handle<C>) -> Self {
        DragData(Of::Widget {
            data_type: "widget".into(),
            display_text: None,
            app: widget.app,
            generation: widget.generation,
            index: widget.index,
        })
    }

    /// The widget a drag of a widget instance carries, as a `C` (crymbleui's `data.as?(WidgetDragData).widget.as?(C)`):
    /// its handle, which follows the handles' rule - valid while the widget lives (its build is the live one), so a
    /// drop's widget is the handle its build's `.handle()` answered, equal to it. None when the drag carries no widget,
    /// when the widget is not a `C`, and when the handle is not valid: the build that made the widget was replaced
    /// during the drag (crymbleui's drag keeps the instance it took, which no handle of the new build names), or
    /// outside a callback of the app.
    ///
    /// A limit, accepted: after a rebuild during the drag this answers `None`, though the drop is crymbleui's - a
    /// Crystal app still holds the instance and can compare it by identity; here a handle ends with its build. What
    /// is dropped and shown is the same (`display_text()` still answers the taken widget's label)
    pub fn widget_as<C: WidgetClass>(&self) -> Option<Handle<C>> {
        match &self.0 {
            Of::Widget {
                app, generation, index, ..
            } => crate::handle::is::<C>(*app, *generation, *index),
            _ => None,
        }
    }

    /// A drag of these parts as the wire carries them (the samples of the wire's bytes: an app's drag carries the
    /// identity of its type, which differs between builds)
    #[cfg(test)]
    pub(crate) fn of_parts(data_type: &str, display_text: Option<&str>, data: &[u8]) -> Self {
        DragData(Of::Other {
            data_type: data_type.into(),
            display_text: display_text.map(str::to_string),
            data: data.to_vec(),
        })
    }

    /// crymbleui's `data_type`: what a drop zone's accept types name ("text" for [`DragData::text`])
    pub fn data_type(&self) -> &str {
        match &self.0 {
            Of::Text(_) => "text",
            Of::Other { data_type, .. } | Of::Widget { data_type, .. } => data_type,
        }
    }

    /// crymbleui's `display_text`: what the drag's ghost shows, if anything
    pub fn display_text(&self) -> Option<&str> {
        match &self.0 {
            Of::Text(t) => Some(t),
            Of::Other { display_text, .. } | Of::Widget { display_text, .. } => display_text.as_deref(),
        }
    }

    /// The drag's value as the app's own type `T` (crymbleui's `data.as?(T)`): None for a drag made from another
    /// type - another of the app's, whatever its `DATA_TYPE`, or crymbleui's own. Told by the Rust type itself, as
    /// `as?` tells classes apart: [`DragData::new`] writes the type's identity in front of its fields (the bytes never
    /// leave the process). A `T` whose `Wire::get` reads other than its `put` wrote panics naming `T`
    pub fn get<T: Drag>(&self) -> Option<T> {
        let Of::Other { data, .. } = &self.0 else {
            return None;
        };
        let fields = data.strip_prefix(&identity::<T>()[..])?;
        let mut r = Reader::of(fields, std::any::type_name::<T>());
        let v = T::get(&mut r);
        if r.rest() != 0 {
            r.refuse(format_args!("{} bytes left after its fields", r.rest()))
        }
        Some(v)
    }
}

/// A drag type of the app's own: crymbleui's `DragData` subclass. Its fields cross by [`Wire`] (`crymbleui::data!`
/// writes it), its type and text as crymbleui asks a `DragData` for them; [`DragData::new`] makes the drag,
/// [`DragData::get`] reads it back in an `on_drop`.
pub trait Drag: Wire + 'static {
    /// crymbleui's `data_type`: the type a drop zone's accept types name
    const DATA_TYPE: &'static str;

    /// crymbleui's `display_text`: what the drag's ghost shows (default: nothing)
    fn display_text(&self) -> Option<&str> {
        None
    }
}

// The identity of the Rust type `T` in this process: 8 bytes of its `TypeId` (std's hash of it; `type_name` is no
// identity by its own documentation, and a table of the types seen would be state). The host never reads it
fn identity<T: 'static>() -> [u8; 8] {
    let mut h = DefaultHasher::new();
    TypeId::of::<T>().hash(&mut h);
    h.finish().to_le_bytes()
}

/// crymbleui's `TextDragData`: `u8` 0 and its text (`str`); a `WidgetDragData`: `u8` 2, its handle's generation and
/// index (`u32` each), and from the host its type (`str`) and text (`opt:str`) after them; any other: `u8` 1, its type
/// (`str`), its text (`opt:str`), then a `u32` length and the app's bytes (none for crymbleui's other drags)
impl Wire for DragData {
    fn put(&self, o: &mut Vec<u8>) {
        match &self.0 {
            Of::Text(t) => {
                o.push(0);
                t.put(o);
            }
            Of::Other {
                data_type,
                display_text,
                data,
            } => {
                o.push(1);
                data_type.put(o);
                display_text.put(o);
                put_len(o, data.len());
                o.extend_from_slice(data);
            }
            Of::Widget {
                app, generation, index, ..
            } => {
                let index = crate::handle::of_this_build(*app, *generation, *index);
                o.push(2);
                o.extend_from_slice(&generation.to_le_bytes());
                o.extend_from_slice(&index.to_le_bytes());
            }
        }
    }
    fn get(r: &mut Reader<'_>) -> Self {
        DragData(match u8::get(r) {
            0 => Of::Text(String::get(r)),
            1 => {
                let data_type = String::get(r);
                let display_text = Option::get(r);
                let n = get_len(r);
                Of::Other {
                    data_type,
                    display_text,
                    data: r.take(n).to_vec(),
                }
            }
            2 => {
                let (generation, index) = (get_u32(r), get_u32(r));
                Of::Widget {
                    data_type: String::get(r),
                    display_text: Option::get(r),
                    app: crate::handle::running(),
                    generation,
                    index,
                }
            }
            b => r.refuse(format_args!("a drag's tag is 0 (a text), 1 or 2 (a widget), not {b}")),
        })
    }
}
