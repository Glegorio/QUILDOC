//! Styles, color definitions, and deterministic style inheritance resolution.
//!
//! Style resolution follows a deterministic 4-level precedence order:
//! 1. Library defaults.
//! 2. Named style inheritance chain (`based_on`).
//! 3. Block-level direct formatting.
//! 4. Inline-level direct formatting.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::error::CoreError;
use crate::units::Pt;

/// Stable identifier for a named style stored in a [`Stylesheet`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StyleId(pub String);

impl StyleId {
    /// Creates a new [`StyleId`].
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Returns the underlying string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for StyleId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for StyleId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl AsRef<str> for StyleId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StyleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// RGBA color value (`0..=255` per channel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Color {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
    /// Alpha channel (`255` = fully opaque).
    pub a: u8,
}

impl Color {
    /// Solid black (`#000000`).
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Solid white (`#FFFFFF`).
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    /// Creates an opaque RGB color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Creates an RGBA color.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Parses a 6-digit (`RRGGBB`) or 8-digit (`RRGGBBAA`) hexadecimal color string,
    /// with or without a leading `#`.
    pub fn from_hex(hex: &str) -> Option<Self> {
        let stripped = hex.strip_prefix('#').unwrap_or(hex);
        match stripped.len() {
            6 => {
                let r = u8::from_str_radix(&stripped[0..2], 16).ok()?;
                let g = u8::from_str_radix(&stripped[2..4], 16).ok()?;
                let b = u8::from_str_radix(&stripped[4..6], 16).ok()?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&stripped[0..2], 16).ok()?;
                let g = u8::from_str_radix(&stripped[2..4], 16).ok()?;
                let b = u8::from_str_radix(&stripped[4..6], 16).ok()?;
                let a = u8::from_str_radix(&stripped[6..8], 16).ok()?;
                Some(Self::rgba(r, g, b, a))
            }
            _ => None,
        }
    }
}

/// Horizontal text or block alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Alignment {
    /// Left-aligned (default).
    #[default]
    Left,
    /// Centered.
    Center,
    /// Right-aligned.
    Right,
    /// Justified across the available line width.
    Justify,
}

/// Vertical content alignment inside a table cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum VerticalAlignment {
    /// Aligned to the top of the cell (default).
    #[default]
    Top,
    /// Vertically centered inside the cell.
    Middle,
    /// Aligned to the bottom of the cell.
    Bottom,
}

/// Text underline style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum UnderlineStyle {
    /// No underline.
    #[default]
    None,
    /// Single underline.
    Single,
    /// Double underline.
    Double,
}

/// A single border edge specification.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Border {
    /// Stroke width in points.
    pub width: Pt,
    /// Stroke color.
    pub color: Color,
}

impl Border {
    /// Creates a new border with the given width and color.
    pub const fn new(width: Pt, color: Color) -> Self {
        Self { width, color }
    }
}

/// Four-sided border specification for tables or cells.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Borders {
    /// Top border.
    pub top: Option<Border>,
    /// Right border.
    pub right: Option<Border>,
    /// Bottom border.
    pub bottom: Option<Border>,
    /// Left border.
    pub left: Option<Border>,
}

impl Borders {
    /// Creates an empty border specification with no visible sides.
    pub const fn none() -> Self {
        Self {
            top: None,
            right: None,
            bottom: None,
            left: None,
        }
    }

    /// Creates uniform borders on all four sides.
    pub const fn all(border: Border) -> Self {
        Self {
            top: Some(border),
            right: Some(border),
            bottom: Some(border),
            left: Some(border),
        }
    }

    /// Sets the top border edge.
    pub const fn with_top(mut self, border: Border) -> Self {
        self.top = Some(border);
        self
    }

    /// Sets the right border edge.
    pub const fn with_right(mut self, border: Border) -> Self {
        self.right = Some(border);
        self
    }

    /// Sets the bottom border edge.
    pub const fn with_bottom(mut self, border: Border) -> Self {
        self.bottom = Some(border);
        self
    }

    /// Sets the left border edge.
    pub const fn with_left(mut self, border: Border) -> Self {
        self.left = Some(border);
        self
    }

    /// Returns `true` if no border side is configured.
    pub const fn is_empty(&self) -> bool {
        self.top.is_none() && self.right.is_none() && self.bottom.is_none() && self.left.is_none()
    }
}

/// Optional inline text formatting properties.
///
/// `None` means "inherit from parent style or library default", while `Some(v)`
/// explicitly sets the property.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextStyle {
    /// Font family name (e.g. `"Inter"`, `"Liberation Sans"`).
    pub font_family: Option<String>,
    /// Font size in typographic points.
    pub font_size: Option<Pt>,
    /// Bold weight flag.
    pub bold: Option<bool>,
    /// Italic slant flag.
    pub italic: Option<bool>,
    /// Underline style.
    pub underline: Option<UnderlineStyle>,
    /// Text foreground color.
    pub color: Option<Color>,
    /// Optional letter spacing adjustment in points.
    pub letter_spacing: Option<Pt>,
}

impl TextStyle {
    /// Creates an empty [`TextStyle`] that inherits all properties.
    pub const fn new() -> Self {
        Self {
            font_family: None,
            font_size: None,
            bold: None,
            italic: None,
            underline: None,
            color: None,
            letter_spacing: None,
        }
    }

    /// Convenience constructor for a bold text style.
    pub const fn bold() -> Self {
        Self {
            font_family: None,
            font_size: None,
            bold: Some(true),
            italic: None,
            underline: None,
            color: None,
            letter_spacing: None,
        }
    }

    /// Convenience constructor for an italic text style.
    pub const fn italic() -> Self {
        Self {
            font_family: None,
            font_size: None,
            bold: None,
            italic: Some(true),
            underline: None,
            color: None,
            letter_spacing: None,
        }
    }

    /// Sets the font family.
    pub fn with_font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Sets the font size in points.
    pub const fn with_font_size(mut self, size: Pt) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Sets the bold flag.
    pub const fn with_bold(mut self, bold: bool) -> Self {
        self.bold = Some(bold);
        self
    }

    /// Sets the italic flag.
    pub const fn with_italic(mut self, italic: bool) -> Self {
        self.italic = Some(italic);
        self
    }

    /// Sets the underline style.
    pub const fn with_underline(mut self, underline: UnderlineStyle) -> Self {
        self.underline = Some(underline);
        self
    }

    /// Sets the foreground text color.
    pub const fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Optional paragraph-level formatting properties.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ParagraphStyle {
    /// Horizontal alignment.
    pub alignment: Option<Alignment>,
    /// Space before the paragraph in points.
    pub space_before: Option<Pt>,
    /// Space after the paragraph in points.
    pub space_after: Option<Pt>,
    /// Line height multiplier (e.g. `1.15`).
    pub line_height: Option<f32>,
    /// Left indentation in points.
    pub indent_left: Option<Pt>,
    /// Right indentation in points.
    pub indent_right: Option<Pt>,
    /// First-line indentation in points (may be negative for hanging indents).
    pub indent_first_line: Option<Pt>,
    /// Keep paragraph lines together on the same page when possible.
    pub keep_together: Option<bool>,
    /// Keep this paragraph with the next block when possible.
    pub keep_with_next: Option<bool>,
    /// Optional default text formatting applied to runs in this paragraph.
    pub text: TextStyle,
}

impl ParagraphStyle {
    /// Creates an empty [`ParagraphStyle`] that inherits all properties.
    pub const fn new() -> Self {
        Self {
            alignment: None,
            space_before: None,
            space_after: None,
            line_height: None,
            indent_left: None,
            indent_right: None,
            indent_first_line: None,
            keep_together: None,
            keep_with_next: None,
            text: TextStyle::new(),
        }
    }

    /// Sets the horizontal alignment.
    pub const fn with_alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Sets the space before the paragraph.
    pub const fn with_space_before(mut self, space: Pt) -> Self {
        self.space_before = Some(space);
        self
    }

    /// Sets the space after the paragraph.
    pub const fn with_space_after(mut self, space: Pt) -> Self {
        self.space_after = Some(space);
        self
    }
}

/// Table-level formatting properties.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TableStyle {
    /// Default borders for the table.
    pub borders: Borders,
    /// Horizontal alignment of the table on the page.
    pub alignment: Option<Alignment>,
    /// Default cell padding in points.
    pub cell_padding: Option<Pt>,
    /// Optional default background fill color for header rows.
    pub header_background: Option<Color>,
    /// Optional alternating (zebra-stripe) background fill color for odd body rows.
    pub stripe_color: Option<Color>,
}

/// A named style definition stored in a [`Stylesheet`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Style {
    /// Unique identifier of this style.
    pub id: StyleId,
    /// Human-readable display name.
    pub name: String,
    /// Optional parent style from which unset properties are inherited.
    pub based_on: Option<StyleId>,
    /// Paragraph-level properties defined by this style.
    pub paragraph: ParagraphStyle,
    /// Text-level properties defined by this style.
    pub text: TextStyle,
}

impl Style {
    /// Creates a new named style with no explicit overrides.
    pub fn new(id: impl Into<StyleId>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            based_on: None,
            paragraph: ParagraphStyle::new(),
            text: TextStyle::new(),
        }
    }

    /// Sets the parent style identifier (`based_on`).
    pub fn based_on(mut self, parent: impl Into<StyleId>) -> Self {
        self.based_on = Some(parent.into());
        self
    }

    /// Sets paragraph properties on this named style.
    pub fn with_paragraph(mut self, paragraph: ParagraphStyle) -> Self {
        self.paragraph = paragraph;
        self
    }

    /// Sets text properties on this named style.
    pub fn with_text(mut self, text: TextStyle) -> Self {
        self.text = text;
        self
    }
}

/// Effective, fully resolved text style produced by [`Stylesheet::resolve_text_style`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ResolvedTextStyle {
    /// Resolved font family name.
    pub font_family: String,
    /// Resolved font size in points.
    pub font_size: Pt,
    /// Whether bold weight is active.
    pub bold: bool,
    /// Whether italic slant is active.
    pub italic: bool,
    /// Resolved underline style.
    pub underline: UnderlineStyle,
    /// Resolved text color.
    pub color: Color,
    /// Resolved letter spacing in points.
    pub letter_spacing: Pt,
}

impl Default for ResolvedTextStyle {
    fn default() -> Self {
        Self {
            font_family: "sans-serif".to_owned(),
            font_size: Pt::new(11.0),
            bold: false,
            italic: false,
            underline: UnderlineStyle::None,
            color: Color::BLACK,
            letter_spacing: Pt::ZERO,
        }
    }
}

impl ResolvedTextStyle {
    /// Applies non-`None` overrides from a [`TextStyle`].
    pub fn apply(&mut self, overrides: &TextStyle) {
        if let Some(family) = &overrides.font_family {
            self.font_family.clone_from(family);
        }
        if let Some(size) = overrides.font_size {
            self.font_size = size;
        }
        if let Some(bold) = overrides.bold {
            self.bold = bold;
        }
        if let Some(italic) = overrides.italic {
            self.italic = italic;
        }
        if let Some(underline) = overrides.underline {
            self.underline = underline;
        }
        if let Some(color) = overrides.color {
            self.color = color;
        }
        if let Some(spacing) = overrides.letter_spacing {
            self.letter_spacing = spacing;
        }
    }
}

/// Effective, fully resolved paragraph style produced by [`Stylesheet::resolve_paragraph_style`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ResolvedParagraphStyle {
    /// Resolved horizontal alignment.
    pub alignment: Alignment,
    /// Resolved space before the paragraph.
    pub space_before: Pt,
    /// Resolved space after the paragraph.
    pub space_after: Pt,
    /// Resolved line height multiplier.
    pub line_height: f32,
    /// Resolved left indentation.
    pub indent_left: Pt,
    /// Resolved right indentation.
    pub indent_right: Pt,
    /// Resolved first-line indentation.
    pub indent_first_line: Pt,
    /// Whether lines should be kept together when possible.
    pub keep_together: bool,
    /// Whether paragraph should stay with the following block when possible.
    pub keep_with_next: bool,
    /// Resolved default text style for the paragraph.
    pub text: ResolvedTextStyle,
}

impl Default for ResolvedParagraphStyle {
    fn default() -> Self {
        Self {
            alignment: Alignment::Left,
            space_before: Pt::ZERO,
            space_after: Pt::new(6.0),
            line_height: 1.15,
            indent_left: Pt::ZERO,
            indent_right: Pt::ZERO,
            indent_first_line: Pt::ZERO,
            keep_together: false,
            keep_with_next: false,
            text: ResolvedTextStyle::default(),
        }
    }
}

impl ResolvedParagraphStyle {
    /// Applies non-`None` overrides from a [`ParagraphStyle`].
    pub fn apply(&mut self, overrides: &ParagraphStyle) {
        if let Some(alignment) = overrides.alignment {
            self.alignment = alignment;
        }
        if let Some(space_before) = overrides.space_before {
            self.space_before = space_before;
        }
        if let Some(space_after) = overrides.space_after {
            self.space_after = space_after;
        }
        if let Some(line_height) = overrides.line_height {
            self.line_height = line_height;
        }
        if let Some(indent_left) = overrides.indent_left {
            self.indent_left = indent_left;
        }
        if let Some(indent_right) = overrides.indent_right {
            self.indent_right = indent_right;
        }
        if let Some(indent_first_line) = overrides.indent_first_line {
            self.indent_first_line = indent_first_line;
        }
        if let Some(keep_together) = overrides.keep_together {
            self.keep_together = keep_together;
        }
        if let Some(keep_with_next) = overrides.keep_with_next {
            self.keep_with_next = keep_with_next;
        }
        self.text.apply(&overrides.text);
    }
}

/// Collection of named styles with deterministic inheritance resolution.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Stylesheet {
    styles: BTreeMap<StyleId, Style>,
}

impl Stylesheet {
    /// Creates an empty stylesheet.
    pub const fn new() -> Self {
        Self {
            styles: BTreeMap::new(),
        }
    }

    /// Inserts or replaces a named style.
    pub fn insert(&mut self, style: Style) -> Option<Style> {
        self.styles.insert(style.id.clone(), style)
    }

    /// Looks up a named style by [`StyleId`].
    pub fn get(&self, id: &StyleId) -> Option<&Style> {
        self.styles.get(id)
    }

    /// Returns `true` if a style with the given [`StyleId`] exists.
    pub fn contains(&self, id: &StyleId) -> bool {
        self.styles.contains_key(id)
    }

    /// Returns an iterator over all styles in deterministic ID order.
    pub fn iter(&self) -> impl Iterator<Item = (&StyleId, &Style)> {
        self.styles.iter()
    }

    /// Returns the number of named styles.
    pub fn len(&self) -> usize {
        self.styles.len()
    }

    /// Returns `true` if the stylesheet contains no styles.
    pub fn is_empty(&self) -> bool {
        self.styles.is_empty()
    }

    /// Collects the inheritance chain from root ancestor to `style_id`.
    fn inheritance_chain<'a>(&'a self, style_id: &StyleId) -> Result<Vec<&'a Style>, CoreError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current_id = Some(style_id);

        while let Some(id) = current_id {
            if !visited.insert(id.clone()) {
                return Err(CoreError::StyleInheritanceCycle {
                    style_id: id.clone(),
                });
            }
            let style = self.styles.get(id).ok_or_else(|| CoreError::MissingStyle {
                style_id: id.clone(),
                location: "stylesheet".to_owned(),
            })?;
            chain.push(style);
            current_id = style.based_on.as_ref();
        }

        chain.reverse();
        Ok(chain)
    }

    /// Resolves the effective [`ResolvedParagraphStyle`] using the 4-level precedence order:
    /// defaults -> named style inheritance chain -> block direct formatting.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::MissingStyle`] if `style_id` or any `based_on`
    /// ancestor does not exist in this stylesheet, or
    /// [`CoreError::StyleInheritanceCycle`] if `based_on` forms a cycle.
    pub fn resolve_paragraph_style(
        &self,
        style_id: Option<&StyleId>,
        block_direct: &ParagraphStyle,
    ) -> Result<ResolvedParagraphStyle, CoreError> {
        let mut resolved = ResolvedParagraphStyle::default();
        if let Some(id) = style_id {
            for ancestor in self.inheritance_chain(id)? {
                resolved.apply(&ancestor.paragraph);
                resolved.text.apply(&ancestor.text);
            }
        }
        resolved.apply(block_direct);
        Ok(resolved)
    }

    /// Resolves the effective [`ResolvedTextStyle`] using the 4-level precedence order:
    /// defaults -> paragraph named style -> block direct formatting -> inline named style ->
    /// inline direct formatting.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::MissingStyle`] if any referenced style or ancestor
    /// does not exist, or [`CoreError::StyleInheritanceCycle`] if style
    /// inheritance forms a cycle.
    pub fn resolve_text_style(
        &self,
        paragraph_style_id: Option<&StyleId>,
        paragraph_direct: &ParagraphStyle,
        inline_style_id: Option<&StyleId>,
        inline_direct: &TextStyle,
    ) -> Result<ResolvedTextStyle, CoreError> {
        let paragraph_resolved =
            self.resolve_paragraph_style(paragraph_style_id, paragraph_direct)?;
        let mut resolved = paragraph_resolved.text;
        if let Some(id) = inline_style_id {
            for ancestor in self.inheritance_chain(id)? {
                resolved.apply(&ancestor.text);
            }
        }
        resolved.apply(inline_direct);
        Ok(resolved)
    }
}
