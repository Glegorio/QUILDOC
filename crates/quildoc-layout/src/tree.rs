//! Format-independent positioned layout tree produced by [`crate::LayoutEngine`].
//!
//! Coordinates are expressed in typographic points (`Pt`) with origin `(0, 0)`
//! at the **top-left** of each page (`x` increases right, `y` increases down).

use std::fmt::Write as _;

use quildoc_ir::{Border, Color, Diagnostics, Pt, ResourceId, UnderlineStyle};

use crate::font::{FontId, ShapedGlyph};

/// Complete paginated layout result produced from an `quildoc_ir::Document`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutTree {
    /// Ordered laid-out pages.
    pub pages: Vec<LayoutPage>,
    /// Non-fatal diagnostics recorded during layout (e.g. font fallbacks).
    pub diagnostics: Diagnostics,
}

impl LayoutTree {
    /// Returns a human-readable structural summary of all laid-out pages for debugging.
    pub fn summary(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "LayoutTree (pages={}, warnings={})",
            self.pages.len(),
            self.diagnostics.len()
        );
        for page in &self.pages {
            let _ = writeln!(
                out,
                "  Page {}/{} ({:.1}×{:.1}pt, items={})",
                page.number,
                page.total_pages,
                page.width.get(),
                page.height.get(),
                page.items.len()
            );
        }
        out
    }
}

/// A single laid-out page containing positioned drawing primitives.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutPage {
    /// 1-based page number.
    pub number: u32,
    /// Total number of pages in the document.
    pub total_pages: u32,
    /// Page width in points.
    pub width: Pt,
    /// Page height in points.
    pub height: Pt,
    /// Ordered visual primitives on this page.
    pub items: Vec<LayoutItem>,
}

/// A positioned drawing primitive independent of any output backend.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutItem {
    /// A positioned run of text on a single line.
    Text(PositionedText),
    /// A positioned rectangle (background fill and/or border stroke).
    Rect(PositionedRect),
    /// A straight line segment (borders, underlines, rules).
    Line(PositionedLine),
    /// A positioned raster image referencing `Document::resources`.
    Image(PositionedImage),
    /// An interactive hyperlink bounding box.
    Link(PositionedLink),
    /// A rotated translucent watermark rendered behind page content.
    Watermark(PositionedWatermark),
}

/// A single positioned text run.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionedText {
    /// Left X coordinate in points.
    pub x: Pt,
    /// Top Y coordinate of the line box in points.
    pub y: Pt,
    /// Baseline offset from `y` in points.
    pub baseline_offset: Pt,
    /// Measured advance width in points.
    pub width: Pt,
    /// Line box height in points.
    pub height: Pt,
    /// UTF-8 text content.
    pub text: String,
    /// Resolved font identifier.
    pub font_id: FontId,
    /// Font size in points.
    pub font_size: Pt,
    /// Foreground text color.
    pub color: Color,
    /// Underline style.
    pub underline: UnderlineStyle,
    /// Optional shaped glyph sequence produced by `rustybuzz` for loaded TrueType fonts.
    pub shaped_glyphs: Vec<ShapedGlyph>,
}

/// A positioned diagonal translucent watermark.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionedWatermark {
    /// Watermark text.
    pub text: String,
    /// Center X coordinate on the page in points.
    pub x: Pt,
    /// Center Y coordinate on the page in points.
    pub y: Pt,
    /// Measured text advance width in points.
    pub width: Pt,
    /// Resolved font identifier.
    pub font_id: FontId,
    /// Font size in points.
    pub font_size: Pt,
    /// Foreground color.
    pub color: Color,
    /// Opacity (`0.0..=1.0`).
    pub opacity: f32,
    /// Counter-clockwise rotation angle in degrees.
    pub angle_deg: f32,
}

/// A positioned rectangle primitive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedRect {
    /// Left X coordinate in points.
    pub x: Pt,
    /// Top Y coordinate in points.
    pub y: Pt,
    /// Rectangle width in points.
    pub width: Pt,
    /// Rectangle height in points.
    pub height: Pt,
    /// Optional fill color.
    pub fill: Option<Color>,
    /// Optional stroke border.
    pub stroke: Option<Border>,
}

/// A positioned line segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedLine {
    /// Start X coordinate in points.
    pub x1: Pt,
    /// Start Y coordinate in points.
    pub y1: Pt,
    /// End X coordinate in points.
    pub x2: Pt,
    /// End Y coordinate in points.
    pub y2: Pt,
    /// Stroke width in points.
    pub width: Pt,
    /// Stroke color.
    pub color: Color,
}

/// A positioned image referencing a [`ResourceId`] in `Document::resources`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedImage {
    /// Left X coordinate in points.
    pub x: Pt,
    /// Top Y coordinate in points.
    pub y: Pt,
    /// Rendered width in points.
    pub width: Pt,
    /// Rendered height in points.
    pub height: Pt,
    /// Resource identifier.
    pub resource_id: ResourceId,
}

/// A positioned clickable hyperlink area.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionedLink {
    /// Left X coordinate in points.
    pub x: Pt,
    /// Top Y coordinate in points.
    pub y: Pt,
    /// Bounding box width in points.
    pub width: Pt,
    /// Bounding box height in points.
    pub height: Pt,
    /// Destination external URI.
    pub target: String,
}
