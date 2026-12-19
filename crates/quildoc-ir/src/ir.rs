//! Document Intermediate Representation (Document IR).
//!
//! All types in this module use direct value ownership (`Vec`, structs, enums)
//! without interior mutability (`Rc<RefCell<_>>` / `Arc<Mutex<_>>`).

use crate::resource::{ResourceId, Resources};
use crate::style::{
    Alignment, Borders, Color, IntoColor, ParagraphStyle, StyleId, Stylesheet, TableStyle,
    TextStyle, VerticalAlignment,
};
use crate::units::Pt;

/// Top-level semantic document representation.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Document {
    /// Document metadata (title, author, language, etc.).
    pub metadata: Metadata,
    /// Named styles and inheritance hierarchy.
    pub stylesheet: Stylesheet,
    /// Document-owned binary resources (images).
    pub resources: Resources,
    /// Optional translucent diagonal watermark rendered on every page.
    #[cfg_attr(feature = "serde", serde(default))]
    pub watermark: Option<Watermark>,
    /// Ordered sections comprising the document body.
    pub sections: Vec<Section>,
}

impl Document {
    /// Creates an empty document with no sections.
    pub const fn new() -> Self {
        Self {
            metadata: Metadata::new(),
            stylesheet: Stylesheet::new(),
            resources: Resources::new(),
            watermark: None,
            sections: Vec::new(),
        }
    }

    /// Appends a [`Section`] to the document.
    pub fn push_section(&mut self, section: Section) {
        self.sections.push(section);
    }
}

/// Translucent diagonal watermark rendered behind page content.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Watermark {
    /// Watermark text (e.g. `"DRAFT"`, `"CONFIDENTIAL"`).
    pub text: String,
    /// Font size in typographic points (default `64pt`).
    pub font_size: Pt,
    /// Watermark text color (default light gray `rgb(150, 150, 150)`).
    pub color: Color,
    /// Opacity in `0.0..=1.0` (default `0.22`).
    pub opacity: f32,
    /// Counter-clockwise rotation angle in degrees (default `45.0`).
    pub angle_deg: f32,
}

impl Watermark {
    /// Creates a diagonal translucent watermark with sensible defaults.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: Pt::new(64.0),
            color: Color::rgb(150, 150, 150),
            opacity: 0.22,
            angle_deg: 45.0,
        }
    }

    /// Sets the watermark font size in points.
    pub fn with_font_size(mut self, font_size: impl Into<Pt>) -> Self {
        self.font_size = font_size.into();
        self
    }

    /// Short alias for [`Watermark::with_font_size`].
    pub fn size(self, font_size: impl Into<Pt>) -> Self {
        self.with_font_size(font_size)
    }

    /// Sets the watermark foreground color (accepts [`Color`], hex `"#94A3B8"`, or RGB tuple).
    pub fn with_color(mut self, color: impl IntoColor) -> Self {
        self.color = color.into_color();
        self
    }

    /// Short alias for [`Watermark::with_color`].
    pub fn color(self, color: impl IntoColor) -> Self {
        self.with_color(color)
    }

    /// Sets the watermark opacity (`0.0..=1.0`).
    pub const fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Short alias for [`Watermark::with_opacity`].
    pub const fn opacity(self, opacity: f32) -> Self {
        self.with_opacity(opacity)
    }

    /// Sets the counter-clockwise rotation angle in degrees.
    pub const fn with_angle(mut self, angle_deg: f32) -> Self {
        self.angle_deg = angle_deg;
        self
    }

    /// Short alias for [`Watermark::with_angle`].
    pub const fn angle(self, angle_deg: f32) -> Self {
        self.with_angle(angle_deg)
    }
}

/// Automatic Table of Contents block populated with real page numbers during layout.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TableOfContents {
    /// Heading title displayed above the generated entries.
    pub title: String,
    /// Maximum heading depth included (`1..=4`, default `3`).
    pub max_level: u8,
}

impl TableOfContents {
    /// Creates a new Table of Contents with the given title and default `max_level = 3`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            max_level: 3,
        }
    }

    /// Sets the maximum heading level included (`1..=4`).
    pub const fn with_max_level(mut self, max_level: u8) -> Self {
        self.max_level = max_level;
        self
    }
}

impl Default for TableOfContents {
    fn default() -> Self {
        Self::new("Table of Contents")
    }
}

/// Descriptive document metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Metadata {
    /// Document title.
    pub title: Option<String>,
    /// Document author or creator.
    pub author: Option<String>,
    /// Subject or short description.
    pub subject: Option<String>,
    /// BCP-47 language tag (e.g. `"pt-BR"`, `"en-US"`).
    pub language: Option<String>,
    /// Keywords associated with the document.
    pub keywords: Vec<String>,
}

impl Metadata {
    /// Creates empty document metadata.
    pub const fn new() -> Self {
        Self {
            title: None,
            author: None,
            subject: None,
            language: None,
            keywords: Vec::new(),
        }
    }
}

/// Page orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Orientation {
    /// Vertical orientation (height >= width).
    #[default]
    Portrait,
    /// Horizontal orientation (width >= height).
    Landscape,
}

/// Page margins in typographic points.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Margins {
    /// Top margin.
    pub top: Pt,
    /// Right margin.
    pub right: Pt,
    /// Bottom margin.
    pub bottom: Pt,
    /// Left margin.
    pub left: Pt,
}

impl Margins {
    /// Creates uniform margins on all four sides.
    pub const fn uniform(margin: Pt) -> Self {
        Self {
            top: margin,
            right: margin,
            bottom: margin,
            left: margin,
        }
    }

    /// Standard 1-inch (`72 pt`) margins on all sides.
    pub const fn standard() -> Self {
        Self::uniform(Pt::new(72.0))
    }
}

impl Default for Margins {
    fn default() -> Self {
        Self::standard()
    }
}

/// Page geometry and margin configuration for a [`Section`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PageSetup {
    /// Page width in typographic points.
    pub width: Pt,
    /// Page height in typographic points.
    pub height: Pt,
    /// Page orientation.
    pub orientation: Orientation,
    /// Page margins.
    pub margins: Margins,
}

impl PageSetup {
    /// Standard ISO A4 portrait page (`210 mm × 297 mm` ≈ `595.28 pt × 841.89 pt`).
    pub fn a4() -> Self {
        Self {
            width: Pt::from_mm(210.0),
            height: Pt::from_mm(297.0),
            orientation: Orientation::Portrait,
            margins: Margins::standard(),
        }
    }

    /// Standard US Letter portrait page (`8.5 in × 11 in` = `612 pt × 792 pt`).
    pub fn letter() -> Self {
        Self {
            width: Pt::from_inches(8.5),
            height: Pt::from_inches(11.0),
            orientation: Orientation::Portrait,
            margins: Margins::standard(),
        }
    }

    /// Converts this page setup to landscape orientation by swapping width and height
    /// if currently portrait.
    pub fn landscape(mut self) -> Self {
        if self.height.0 > self.width.0 {
            std::mem::swap(&mut self.width, &mut self.height);
        }
        self.orientation = Orientation::Landscape;
        self
    }

    /// Replaces the page margins.
    pub const fn with_margins(mut self, margins: Margins) -> Self {
        self.margins = margins;
        self
    }

    /// Returns the printable content width (`width - left - right`).
    pub fn content_width(&self) -> Pt {
        self.width - self.margins.left - self.margins.right
    }

    /// Returns the printable content height (`height - top - bottom`).
    pub fn content_height(&self) -> Pt {
        self.height - self.margins.top - self.margins.bottom
    }
}

impl Default for PageSetup {
    fn default() -> Self {
        Self::a4()
    }
}

/// Content container for a section header or footer.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HeaderFooter {
    /// Blocks rendered inside the header or footer area.
    pub blocks: Vec<Block>,
}

impl HeaderFooter {
    /// Creates an empty header or footer.
    pub const fn new() -> Self {
        Self { blocks: Vec::new() }
    }

    /// Appends a block to this header or footer.
    pub fn push_block(&mut self, block: Block) {
        self.blocks.push(block);
    }
}

/// A document section with its own page setup, optional header/footer, and block flow.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Section {
    /// Page dimensions and margins.
    pub page_setup: PageSetup,
    /// Optional running header (applied to normal pages, and to the first page unless
    /// `different_first_page` is enabled).
    pub header: Option<HeaderFooter>,
    /// Optional running footer (applied to normal pages, and to the first page unless
    /// `different_first_page` is enabled).
    pub footer: Option<HeaderFooter>,
    /// When `true`, the first page of this section uses `first_page_header` /
    /// `first_page_footer` instead of `header` / `footer` (useful for cover pages).
    #[cfg_attr(feature = "serde", serde(default))]
    pub different_first_page: bool,
    /// Optional header used exclusively on the first page when `different_first_page` is `true`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub first_page_header: Option<HeaderFooter>,
    /// Optional footer used exclusively on the first page when `different_first_page` is `true`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub first_page_footer: Option<HeaderFooter>,
    /// Ordered flow of blocks in this section.
    pub blocks: Vec<Block>,
}

impl Section {
    /// Creates an empty section with the given [`PageSetup`].
    pub const fn new(page_setup: PageSetup) -> Self {
        Self {
            page_setup,
            header: None,
            footer: None,
            different_first_page: false,
            first_page_header: None,
            first_page_footer: None,
            blocks: Vec::new(),
        }
    }

    /// Appends a [`Block`] to this section.
    pub fn push_block(&mut self, block: Block) {
        self.blocks.push(block);
    }

    /// Appends a [`Paragraph`] as a block to this section.
    pub fn push_paragraph(&mut self, paragraph: Paragraph) {
        self.blocks.push(Block::Paragraph(paragraph));
    }

    /// Appends a [`Table`] as a block to this section.
    pub fn push_table(&mut self, table: Table) {
        self.blocks.push(Block::Table(table));
    }

    /// Appends a [`List`] as a block to this section.
    pub fn push_list(&mut self, list: List) {
        self.blocks.push(Block::List(list));
    }

    /// Removes and returns the block at `index`, if in bounds.
    pub fn remove_block(&mut self, index: usize) -> Option<Block> {
        if index < self.blocks.len() {
            Some(self.blocks.remove(index))
        } else {
            None
        }
    }
}

/// Block-level content element.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Block {
    /// A text paragraph containing inline elements.
    Paragraph(Paragraph),
    /// A structured table of rows and cells.
    Table(Table),
    /// An ordered or unordered list.
    List(List),
    /// A standalone block-level image.
    Image(ImageBlock),
    /// An automatic Table of Contents populated during layout.
    TableOfContents(TableOfContents),
    /// An explicit page break.
    PageBreak,
}

/// A paragraph block composed of [`Inline`] elements.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Paragraph {
    /// Optional reference to a named style in [`Stylesheet`].
    pub style_id: Option<StyleId>,
    /// Direct paragraph-level formatting overrides.
    pub style: ParagraphStyle,
    /// Ordered inline elements.
    pub inlines: Vec<Inline>,
}

impl Paragraph {
    /// Creates an empty paragraph.
    pub const fn new() -> Self {
        Self {
            style_id: None,
            style: ParagraphStyle::new(),
            inlines: Vec::new(),
        }
    }

    /// Creates a paragraph containing a single plain [`TextRun`].
    pub fn from_text(text: impl Into<String>) -> Self {
        Self::new().with_run(TextRun::new(text))
    }

    /// Assigns a named style to this paragraph.
    pub fn with_style_id(mut self, style_id: impl Into<StyleId>) -> Self {
        self.style_id = Some(style_id.into());
        self
    }

    /// Assigns direct paragraph formatting overrides.
    pub fn with_style(mut self, style: ParagraphStyle) -> Self {
        self.style = style;
        self
    }

    /// Appends an [`Inline`] element and returns `self`.
    pub fn with_inline(mut self, inline: Inline) -> Self {
        self.inlines.push(inline);
        self
    }

    /// Appends a [`TextRun`] and returns `self`.
    pub fn with_run(mut self, run: TextRun) -> Self {
        self.inlines.push(Inline::TextRun(run));
        self
    }

    /// Appends a [`TextRun`] in place.
    pub fn push_run(&mut self, run: TextRun) {
        self.inlines.push(Inline::TextRun(run));
    }
}

/// Inline element inside a [`Paragraph`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Inline {
    /// A styled run of text.
    TextRun(TextRun),
    /// An external hyperlink containing styled text runs.
    Link(Link),
    /// An inline image referencing a [`ResourceId`].
    Image(InlineImage),
    /// An explicit soft line break.
    LineBreak(LineBreak),
}

/// A contiguous run of text with optional styling.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextRun {
    /// Text content of this run.
    pub text: String,
    /// Optional reference to a named character style in [`Stylesheet`].
    pub style_id: Option<StyleId>,
    /// Direct inline formatting overrides.
    pub style: TextStyle,
}

impl TextRun {
    /// Creates a new unstyled text run.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style_id: None,
            style: TextStyle::new(),
        }
    }

    /// Assigns a named character style.
    pub fn with_style_id(mut self, style_id: impl Into<StyleId>) -> Self {
        self.style_id = Some(style_id.into());
        self
    }

    /// Assigns direct inline text formatting.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }
}

/// An external hyperlink inline element.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Link {
    /// Destination URL.
    pub target: String,
    /// Optional tooltip or title.
    pub tooltip: Option<String>,
    /// Display runs inside the hyperlink.
    pub runs: Vec<TextRun>,
}

impl Link {
    /// Creates a hyperlink with a single display text run.
    pub fn new(target: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            tooltip: None,
            runs: vec![TextRun::new(label)],
        }
    }
}

/// An inline image referencing a resource in [`Resources`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct InlineImage {
    /// Identifier of the image in [`Document::resources`].
    pub resource_id: ResourceId,
    /// Optional display width in points.
    pub width: Option<Pt>,
    /// Optional display height in points.
    pub height: Option<Pt>,
    /// Optional alternative text.
    pub alt_text: Option<String>,
}

/// A standalone block-level image referencing a resource in [`Resources`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ImageBlock {
    /// Identifier of the image in [`Document::resources`].
    pub resource_id: ResourceId,
    /// Optional display width in points.
    pub width: Option<Pt>,
    /// Optional display height in points.
    pub height: Option<Pt>,
    /// Optional alternative text.
    pub alt_text: Option<String>,
    /// Optional horizontal alignment.
    pub alignment: Option<Alignment>,
}

/// An explicit line break within a paragraph.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LineBreak;

/// A table block with rows and cells.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Table {
    /// Optional named style identifier.
    pub style_id: Option<StyleId>,
    /// Direct table styling.
    pub style: TableStyle,
    /// Optional explicit column widths in points.
    pub column_widths: Vec<Pt>,
    /// Ordered table rows.
    pub rows: Vec<TableRow>,
}

impl Table {
    /// Creates an empty table.
    pub const fn new() -> Self {
        Self {
            style_id: None,
            style: TableStyle {
                borders: Borders {
                    top: None,
                    right: None,
                    bottom: None,
                    left: None,
                },
                alignment: None,
                cell_padding: None,
                header_background: None,
                stripe_color: None,
            },
            column_widths: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// Appends a row to the table.
    pub fn push_row(&mut self, row: TableRow) {
        self.rows.push(row);
    }
}

/// A single row within a [`Table`].
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TableRow {
    /// Whether this row is a repeatable header row.
    pub is_header: bool,
    /// Cells belonging to this row.
    pub cells: Vec<TableCell>,
}

impl TableRow {
    /// Creates an empty non-header table row.
    pub const fn new() -> Self {
        Self {
            is_header: false,
            cells: Vec::new(),
        }
    }

    /// Creates a header row from the given cells.
    pub const fn header(cells: Vec<TableCell>) -> Self {
        Self {
            is_header: true,
            cells,
        }
    }

    /// Appends a cell to this row.
    pub fn push_cell(&mut self, cell: TableCell) {
        self.cells.push(cell);
    }
}

/// A single cell within a [`TableRow`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TableCell {
    /// Number of columns spanned by this cell (must be `>= 1`).
    pub col_span: u32,
    /// Number of rows spanned by this cell (must be `>= 1`).
    pub row_span: u32,
    /// Optional explicit cell width in points.
    pub width: Option<Pt>,
    /// Optional cell-level borders (overrides table default borders).
    pub borders: Option<Borders>,
    /// Optional cell background fill color (shading).
    pub background: Option<Color>,
    /// Optional vertical alignment of blocks inside this cell.
    pub vertical_alignment: Option<VerticalAlignment>,
    /// Blocks contained inside this cell.
    pub blocks: Vec<Block>,
}

impl Default for TableCell {
    fn default() -> Self {
        Self::new()
    }
}

impl TableCell {
    /// Creates an empty cell with `col_span = 1` and `row_span = 1`.
    pub const fn new() -> Self {
        Self {
            col_span: 1,
            row_span: 1,
            width: None,
            borders: None,
            background: None,
            vertical_alignment: None,
            blocks: Vec::new(),
        }
    }

    /// Creates a cell containing a single plain-text paragraph.
    pub fn from_text(text: impl Into<String>) -> Self {
        Self {
            blocks: vec![Block::Paragraph(Paragraph::from_text(text))],
            ..Self::new()
        }
    }

    /// Sets the horizontal column span (`>= 1`).
    pub const fn with_col_span(mut self, col_span: u32) -> Self {
        self.col_span = col_span;
        self
    }

    /// Sets the vertical row span (`>= 1`).
    pub const fn with_row_span(mut self, row_span: u32) -> Self {
        self.row_span = row_span;
        self
    }

    /// Sets an explicit cell width in points.
    pub fn with_width(mut self, width: impl Into<Pt>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Short alias for [`TableCell::with_width`].
    pub fn width(self, width: impl Into<Pt>) -> Self {
        self.with_width(width)
    }

    /// Sets cell-level borders.
    pub const fn with_borders(mut self, borders: Borders) -> Self {
        self.borders = Some(borders);
        self
    }

    /// Short alias for [`TableCell::with_borders`].
    pub const fn borders(self, borders: Borders) -> Self {
        self.with_borders(borders)
    }

    /// Sets the cell background fill color (accepts [`Color`], hex `"#FEF3C7"`, or RGB tuple).
    pub fn with_background(mut self, color: impl IntoColor) -> Self {
        self.background = Some(color.into_color());
        self
    }

    /// Short alias for [`TableCell::with_background`].
    pub fn bg(self, color: impl IntoColor) -> Self {
        self.with_background(color)
    }

    /// Sets the vertical alignment of content inside this cell.
    pub const fn with_vertical_alignment(mut self, alignment: VerticalAlignment) -> Self {
        self.vertical_alignment = Some(alignment);
        self
    }

    /// Short alias for [`TableCell::with_vertical_alignment`].
    pub const fn valign(self, alignment: VerticalAlignment) -> Self {
        self.with_vertical_alignment(alignment)
    }
}

/// Ordering kind of a [`List`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ListKind {
    /// Numbered list (`1.`, `2.`, ...).
    Ordered,
    /// Bulleted list (`•`, ...).
    Unordered,
}

/// A list block containing ordered or unordered items.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct List {
    /// Ordered or unordered list kind.
    pub kind: ListKind,
    /// Optional named style identifier.
    pub style_id: Option<StyleId>,
    /// Items belonging to this list.
    pub items: Vec<ListItem>,
}

impl List {
    /// Creates an empty list of the given [`ListKind`].
    pub const fn new(kind: ListKind) -> Self {
        Self {
            kind,
            style_id: None,
            items: Vec::new(),
        }
    }

    /// Appends a [`ListItem`] to the list.
    pub fn push_item(&mut self, item: ListItem) {
        self.items.push(item);
    }
}

/// A single item within a [`List`].
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ListItem {
    /// Zero-based nesting level.
    pub level: u8,
    /// Blocks contained inside this list item.
    pub blocks: Vec<Block>,
}

impl ListItem {
    /// Creates a top-level list item containing a single plain-text paragraph.
    pub fn from_text(text: impl Into<String>) -> Self {
        Self {
            level: 0,
            blocks: vec![Block::Paragraph(Paragraph::from_text(text))],
        }
    }

    /// Sets the zero-based nesting level.
    pub const fn with_level(mut self, level: u8) -> Self {
        self.level = level;
        self
    }
}
