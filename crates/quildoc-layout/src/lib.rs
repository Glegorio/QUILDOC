//! Format-independent typography, block layout, and pagination engine for `quildoc`.
//!
//! `quildoc-layout` consumes an [`quildoc_ir::Document`] and a [`FontRegistry`]
//! and produces a [`LayoutTree`] containing paginated, positioned visual
//! primitives completely independent of PDF or any other output backend.

pub mod engine;
pub mod error;
pub mod font;
pub mod tree;

pub use engine::LayoutEngine;
pub use error::LayoutError;
pub use font::{FontId, FontMetrics, FontRegistry, LoadedFont, ShapedGlyph, StandardFont};
pub use quildoc_ir;
pub use tree::{
    LayoutItem, LayoutPage, LayoutTree, PositionedImage, PositionedLine, PositionedLink,
    PositionedRect, PositionedText, PositionedWatermark,
};
