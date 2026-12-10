//! Composites: a container of the app's own, as crymbleui's `class InfoCard < VStack` with its `def build`. Its one
//! element is a container builder whose body crymbleui writes `x = X.new(..); attach(x); with_container(x, &block)`
//! (`vstack`, `hstack`, `flow`, `tabs`; read from crymbleui's code, nothing listed) or `decorated`; its children are
//! that element's. In crymbleui's tree it is a widget of that builder's class named by the composite (its `label`: the
//! segment of its path id), as a Crystal subclass is named by its class.
#![forbid(unsafe_code)]

use crate::{Ui, Wire};
use std::marker::PhantomData;

/// A container of the app's own: crymbleui's subclass of a container with a `build` (`class InfoCard < VStack`).
/// Its fields are its arguments ([`data!`](crate::data) writes the struct and its [`Wire::NAME`], the name it has in
/// the tree); `build` writes its ONE element into the slot: the container (`super(..)`'s arguments as setters) and,
/// as its children, what Crystal's `def build` writes. Placed with `ui.compose(..)` (Crystal's `widget InfoCard.new(..)`).
/// A statement (`on_closed`) inside it panics, naming it: a crymbleui container class has no `on_closed` (it is the
/// App's), so a composite's own build cannot write one; the app writes it in its own build. A stated limit: a composite
/// places widgets and cannot set the app's hooks - Crystal's `@app.on_closed {..}` in a `def build` has no Rust form,
/// and an app's closure that the composite runs in its build panics as any statement there: `on_closed` belongs in
/// the app's build.
///
/// ```
/// use crymbleui::{App, Color, Composite, Placed, Slot, Ui};
/// crymbleui::data! {
///     pub struct InfoCard { pub title: String = String::new(), pub description: String = String::new() }
/// }
/// impl Composite for InfoCard {
///     // `super(spacing: 5.0, padding: 10.0, background_color: ..)` is the element, `def build` its children
///     fn build<S: 'static>(self, at: Slot<S>) -> Placed {
///         at.vstack().spacing(5.0).padding(10.0).background_color(Color::new(60, 60, 80)).children(|ui| {
///             ui.text(&self.title).font_scale(1);
///             ui.text(&self.description).font_scale(-1);
///         })
///     }
/// }
/// struct Demo;
/// impl App for Demo {
///     fn build(&self, ui: &mut Ui<Self>) {
///         ui.window("Cards", 300, 200).children(|ui| {
///             ui.compose(InfoCard { title: "Feature A".into(), description: "Uses DSL internally".into() });
///         });
///     }
/// }
/// ```
///
/// What differs from a Crystal subclass: an argument the composite does not write takes the BUILDER's default
/// (`vstack`'s `spacing` is 10.0), where `super(..)` takes the constructor's (`VStack.new`'s is 0.0): write it. And
/// every composite of one builder is ONE crymbleui class (`ComposedVStack`, named by each): two composite types of one
/// builder at one place without an id, one replacing the other in a rebuild, are paired by crymbleui as one widget (the
/// state crymbleui carries in a rebuild - a focus inside it, a tab's `active` - stays), where two Crystal classes start
/// fresh. Give them ids where that matters.
pub trait Composite: Wire {
    /// Write the composite's one element into `at` and answer it: the [`Placed`] its `children(..)` make (a container
    /// without children writes `.children(|_| {})`), which lives as long as the slot. Exactly one: no element, a second
    /// one, an element that is no container builder of the composable set, or a `Placed` kept from another build does
    /// not compile
    fn build<S: 'static>(self, at: Slot<'_, S>) -> Placed<'_>;
}

/// The place of a composite's one element: its methods are the composable builders (`at.vstack()`, `at.hstack()`,
/// `at.flow()`, `at.tabs()`, `at.decorated(d)`) and nothing else, each taking the slot, so it holds one element. The
/// element is named in the tree by the composite.
pub struct Slot<'u, S> {
    pub(crate) ui: &'u mut Ui<S>,
    pub(crate) name: Option<&'static str>,
}

/// A composite's one element, placed: what [`Composite::build`] answers, made only by that element's `children(..)`,
/// so a `build` that writes no element does not compile (Crystal's composite IS its container, always placed). It lives
/// as long as its [`Slot`] (invariant in `'u`): one kept from another build does not compile
pub struct Placed<'u>(pub(crate) PhantomData<fn(&'u ()) -> &'u ()>);

impl<S: 'static> Ui<S> {
    /// A composite of the app's own (crymbleui's `widget InfoCard.new(..)`): its one element, built by its
    /// [`Composite::build`], named in the tree by its [`Wire::NAME`]. A `build` that panics fails the build, also when
    /// the app catches the panic around `ui.compose(..)`, naming the innermost element the panic left open (or the
    /// composite). Crystal keeps such a composite: crymbleui attaches a composite before it calls its `def build`, so a
    /// `rescue` around `widget InfoCard.new(..)` leaves it in the tree with what its build wrote before the raise. A
    /// Rust build is sent whole or not at all, and carrying a half-built element is not worth its code for what no app
    /// relies on: such a build fails as one whose panic was not caught does
    pub fn compose<C: Composite>(&mut self, composite: C) {
        let name = C::NAME.unwrap_or_else(std::any::type_name::<C>);
        let outer = self.composing.replace(name);
        let inside = Composing {
            open: crate::rt::Open { ui: self, name },
            outer,
        };
        let Placed(_) = composite.build(Slot {
            ui: &mut *inside.open.ui,
            name: C::NAME,
        });
    }
}

// The extent of a composite's build: the composite the app's build is in back when it ends, a panic the app catches
// included - then (`Open`, dropped after) the composite is noted as left open, unless an element inside it was
struct Composing<'u, S> {
    open: crate::rt::Open<'u, S>,
    outer: Option<&'static str>,
}

impl<S> Drop for Composing<'_, S> {
    fn drop(&mut self) {
        self.open.ui.composing = self.outer;
    }
}
