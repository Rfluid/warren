//! GPUI-free selection logic: boundary math, granularity, the anchor/head model.
//!
//! Nothing in here knows about windows, elements or pixels — it is `&str` in,
//! byte offsets out. That keeps it unit-testable without a display, and lets an
//! editable text field in the host app share one implementation of word motion
//! with the read-only element.

pub mod boundary;
pub mod char_kind;
pub mod granularity;
pub mod selection;

pub use char_kind::{char_kind, CharClassifier, CharKind};
pub use granularity::Granularity;
pub use selection::Selection;

#[cfg(test)]
mod tests;
