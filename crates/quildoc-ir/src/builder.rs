//! Ergonomic fluent builders and human-readable debugging helpers for the Document IR.
//!
//! Designed around the `quildoc` DX principle:
//! **Easy to understand, easy to write, easy to debug.**

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use crate::error::CoreError;
use crate::ir::{
    Block, Document, HeaderFooter, ImageBlock, Inline, InlineImage, LineBreak, Link, List,
    ListItem, ListKind, PageSetup, Paragraph, Section, Table, TableCell, TableOfContents, TableRow,
    TextRun, Watermark,
};
use crate::resource::{ImageFormat, ResourceId};
use crate::style::{
    Alignment, Border, Borders, IntoColor, ParagraphStyle, Style, TextStyle, VerticalAlignment,
};
use crate::units::Pt;

impl Document {
    /// Creates a new document pre-configured with one ISO A4 portrait section.
    pub fn a4() -> Self {
        let mut doc = Self::new();
        doc.push_section(Section::new(PageSetup::a4()));
        doc
    }

    /// Creates a new document pre-configured with one US Letter portrait section.
    pub fn letter() -> Self {
        let mut doc = Self::new();
        doc.push_section(Section::new(PageSetup::letter()));
        doc
    }

    /// Creates a new document with one section using a custom [`PageSetup`].
    pub fn with_page_setup(page_setup: PageSetup) -> Self {
        let mut doc = Self::new();
        doc.push_section(Section::new(page_setup));
        doc
    }

    /// Sets the document title metadata.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.metadata.title = Some(title.into());
        self
    }

    /// Sets the document author metadata.
    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.metadata.author = Some(author.into());
        self
    }

    /// Sets the document subject metadata.
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.metadata.subject = Some(subject.into());
        self
    }

    /// Sets the BCP-47 language tag (e.g. `"pt-BR"`, `"en-US"`).
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.metadata.language = Some(language.into());
        self
    }

    /// Registers a named [`Style`] in the document's stylesheet.
    pub fn style(mut self, style: Style) -> Self {
        self.stylesheet.insert(style);
        self
    }

    /// Appends a new section with the given [`PageSetup`]; subsequent builder
    /// calls append blocks to this new section.
    pub fn new_section(mut self, page_setup: PageSetup) -> Self {
        self.sections.push(Section::new(page_setup));
        self
    }

    /// Returns a mutable reference to the active (last) section, creating a
    /// default A4 section if the document currently has none.
    pub fn active_section_mut(&mut self) -> &mut Section {
        if self.sections.is_empty() {
            self.sections.push(Section::new(PageSetup::a4()));
        }
        let last = self.sections.len() - 1;
        &mut self.sections[last]
    }

    /// Sets a plain-text running header on the active section.
    pub fn header_text(mut self, text: impl Into<String>) -> Self {
        let mut hf = HeaderFooter::new();
        hf.push_block(Block::Paragraph(Paragraph::from_text(text)));
        self.active_section_mut().header = Some(hf);
        self
    }

    /// Short alias for [`Document::header_text`].
    pub fn header(self, text: impl Into<String>) -> Self {
        self.header_text(text)
    }

    /// Sets a plain-text running footer on the active section.
    pub fn footer_text(mut self, text: impl Into<String>) -> Self {
        let mut hf = HeaderFooter::new();
        hf.push_block(Block::Paragraph(Paragraph::from_text(text)));
        self.active_section_mut().footer = Some(hf);
        self
    }

    /// Short alias for [`Document::footer_text`].
    pub fn footer(self, text: impl Into<String>) -> Self {
        self.footer_text(text)
    }

    /// Configures whether the first page of the active section uses its own header/footer.
    pub fn different_first_page(mut self, enabled: bool) -> Self {
        self.active_section_mut().different_first_page = enabled;
        self
    }

    /// Sets a plain-text header exclusively for the first page of the active section
    /// (automatically enables `different_first_page`).
    pub fn first_page_header_text(mut self, text: impl Into<String>) -> Self {
        let mut hf = HeaderFooter::new();
        hf.push_block(Block::Paragraph(Paragraph::from_text(text)));
        let sec = self.active_section_mut();
        sec.different_first_page = true;
        sec.first_page_header = Some(hf);
        self
    }

    /// Short alias for [`Document::first_page_header_text`].
    pub fn first_header(self, text: impl Into<String>) -> Self {
        self.first_page_header_text(text)
    }

    /// Sets a plain-text footer exclusively for the first page of the active section
    /// (automatically enables `different_first_page`).
    pub fn first_page_footer_text(mut self, text: impl Into<String>) -> Self {
        let mut hf = HeaderFooter::new();
        hf.push_block(Block::Paragraph(Paragraph::from_text(text)));
        let sec = self.active_section_mut();
        sec.different_first_page = true;
        sec.first_page_footer = Some(hf);
        self
    }

    /// Short alias for [`Document::first_page_footer_text`].
    pub fn first_footer(self, text: impl Into<String>) -> Self {
        self.first_page_footer_text(text)
    }

    /// Adds a translucent diagonal watermark rendered on every page.
    pub fn watermark(mut self, text: impl Into<String>) -> Self {
        self.watermark = Some(Watermark::new(text));
        self
    }

    /// Sets a custom [`Watermark`] configuration on this document.
    pub fn with_watermark(mut self, watermark: Watermark) -> Self {
        self.watermark = Some(watermark);
        self
    }

    /// Appends an automatic [`TableOfContents`] block to the active section.
    pub fn table_of_contents(mut self, title: impl Into<String>) -> Self {
        self.active_section_mut()
            .push_block(Block::TableOfContents(TableOfContents::new(title)));
        self
    }

    /// Short alias for [`Document::table_of_contents`].
    pub fn toc(self, title: impl Into<String>) -> Self {
        self.table_of_contents(title)
    }

    /// Appends a bold heading paragraph (16pt) to the active section.
    pub fn heading(mut self, text: impl Into<String>) -> Self {
        let heading = Paragraph::new()
            .with_style(
                ParagraphStyle::new()
                    .with_space_before(Pt::new(12.0))
                    .with_space_after(Pt::new(6.0)),
            )
            .with_run(
                TextRun::new(text).with_style(TextStyle::bold().with_font_size(Pt::new(16.0))),
            );
        self.active_section_mut().push_paragraph(heading);
        self
    }

    /// Appends a plain-text paragraph to the active section.
    pub fn paragraph(mut self, text: impl Into<String>) -> Self {
        self.active_section_mut()
            .push_paragraph(Paragraph::from_text(text));
        self
    }

    /// Appends a justified plain-text paragraph (`Alignment::Justify`) to the active section.
    pub fn justified(mut self, text: impl Into<String>) -> Self {
        self.active_section_mut()
            .push_paragraph(Paragraph::from_text(text).align(Alignment::Justify));
        self
    }

    /// Appends a centered plain-text paragraph (`Alignment::Center`) to the active section.
    pub fn centered(mut self, text: impl Into<String>) -> Self {
        self.active_section_mut()
            .push_paragraph(Paragraph::from_text(text).align(Alignment::Center));
        self
    }

    /// Builds and appends a richly formatted [`Paragraph`] via a closure.
    ///
    /// # Example
    /// ```rust
    /// use quildoc_ir::Document;
    ///
    /// let doc = Document::a4().rich_paragraph(|p| {
    ///     p.text("Olá, ").bold("mundo").text("!")
    /// });
    /// assert_eq!(doc.plain_text(), "Olá, mundo!");
    /// ```
    pub fn rich_paragraph<F>(mut self, build: F) -> Self
    where
        F: FnOnce(Paragraph) -> Paragraph,
    {
        let para = build(Paragraph::new());
        self.active_section_mut().push_paragraph(para);
        self
    }

    /// Appends a pre-built [`Paragraph`] to the active section.
    pub fn add_paragraph(mut self, paragraph: Paragraph) -> Self {
        self.active_section_mut().push_paragraph(paragraph);
        self
    }

    /// Appends an unordered (bulleted) list from text items.
    pub fn bullet_list<I, S>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.active_section_mut().push_list(List::unordered(items));
        self
    }

    /// Appends an ordered (numbered) list from text items.
    pub fn numbered_list<I, S>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.active_section_mut().push_list(List::ordered(items));
        self
    }

    /// Appends a pre-built [`List`] to the active section.
    pub fn add_list(mut self, list: List) -> Self {
        self.active_section_mut().push_list(list);
        self
    }

    /// Appends a [`Table`] built from plain-text rows.
    pub fn table_from_rows<R, C, S>(mut self, rows: R) -> Self
    where
        R: IntoIterator<Item = C>,
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.active_section_mut().push_table(Table::from_rows(rows));
        self
    }

    /// Appends a [`Table`] with a header row and body rows.
    pub fn table_with_header<H, HS, R, C, S>(mut self, headers: H, rows: R) -> Self
    where
        H: IntoIterator<Item = HS>,
        HS: Into<String>,
        R: IntoIterator<Item = C>,
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.active_section_mut()
            .push_table(Table::with_header(headers, rows));
        self
    }

    /// Builds and appends a richly styled [`Table`] via a closure (`TableBuilder`).
    ///
    /// # Example
    /// ```rust
    /// use quildoc_ir::Document;
    ///
    /// let doc = Document::a4().table(|t| {
    ///     t.header(["Produto", "Qtd", "Total"])
    ///      .row(["Licença", "2", "R$ 2.400"])
    ///      .header_bg("#1E293B")
    ///      .striped("#F1F5F9")
    /// });
    /// assert_eq!(doc.tables().count(), 1);
    /// ```
    pub fn table<F>(mut self, build: F) -> Self
    where
        F: FnOnce(TableBuilder) -> TableBuilder,
    {
        let table = build(TableBuilder::new()).build();
        self.active_section_mut().push_table(table);
        self
    }

    /// Appends a pre-built [`Table`] to the active section.
    pub fn add_table(mut self, table: Table) -> Self {
        self.active_section_mut().push_table(table);
        self
    }

    /// Registers an image from raw bytes, automatically detecting PNG, JPEG, WebP, or SVG
    /// format and preserving its intrinsic aspect ratio at the requested `width`.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::UnsupportedImageFormat`] if `bytes` cannot be identified as
    /// PNG, JPEG, WebP, or SVG.
    pub fn image_bytes(
        mut self,
        bytes: impl Into<Arc<[u8]>>,
        width: impl Into<Pt>,
    ) -> Result<Self, CoreError> {
        let data: Arc<[u8]> = bytes.into();
        let format = ImageFormat::detect(&data, None).ok_or_else(|| {
            CoreError::UnsupportedImageFormat("could not detect image format from bytes".to_owned())
        })?;
        let id = self.resources.insert_image(format, data);
        self.active_section_mut()
            .push_block(Block::Image(ImageBlock {
                resource_id: id,
                width: Some(width.into()),
                height: None,
                alt_text: None,
                alignment: Some(Alignment::Center),
            }));
        Ok(self)
    }

    /// Reads an image file from disk (`PNG`, `JPEG`, `WebP`, or `SVG`), auto-detects its
    /// format, and appends it as a centered block image preserving its aspect ratio at `width`.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Io`] if the file cannot be read, or
    /// [`CoreError::UnsupportedImageFormat`] if the format is not recognized.
    pub fn image_file(
        mut self,
        path: impl AsRef<Path>,
        width: impl Into<Pt>,
    ) -> Result<Self, CoreError> {
        let path_ref = path.as_ref();
        let bytes = std::fs::read(path_ref)?;
        let format = ImageFormat::detect(&bytes, Some(path_ref)).ok_or_else(|| {
            CoreError::UnsupportedImageFormat(format!("file '{}'", path_ref.display()))
        })?;
        let alt = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .map(ToOwned::to_owned);
        let id = self.resources.insert_image_with_metadata(
            format,
            bytes,
            None,
            None,
            path_ref
                .file_name()
                .and_then(|s| s.to_str())
                .map(ToOwned::to_owned),
        );
        self.active_section_mut()
            .push_block(Block::Image(ImageBlock {
                resource_id: id,
                width: Some(width.into()),
                height: None,
                alt_text: alt,
                alignment: Some(Alignment::Center),
            }));
        Ok(self)
    }

    /// Reads an image file from disk (`PNG`, `JPEG`, `WebP`, or `SVG`) and appends it with
    /// explicit `(width, height)` dimensions in points.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Io`] if the file cannot be read, or
    /// [`CoreError::UnsupportedImageFormat`] if the format is not recognized.
    pub fn image_fit(
        mut self,
        path: impl AsRef<Path>,
        width: impl Into<Pt>,
        height: impl Into<Pt>,
    ) -> Result<Self, CoreError> {
        let path_ref = path.as_ref();
        let bytes = std::fs::read(path_ref)?;
        let format = ImageFormat::detect(&bytes, Some(path_ref)).ok_or_else(|| {
            CoreError::UnsupportedImageFormat(format!("file '{}'", path_ref.display()))
        })?;
        let alt = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .map(ToOwned::to_owned);
        let id = self.resources.insert_image(format, bytes);
        self.active_section_mut()
            .push_block(Block::Image(ImageBlock {
                resource_id: id,
                width: Some(width.into()),
                height: Some(height.into()),
                alt_text: alt,
                alignment: Some(Alignment::Center),
            }));
        Ok(self)
    }

    /// Registers an image in [`Document::resources`] and appends it as a centered block image.
    ///
    /// Pass `None` for either `width` or `height` to automatically preserve the image's
    /// intrinsic aspect ratio during layout.
    pub fn image_block_proportional(
        mut self,
        format: ImageFormat,
        bytes: impl Into<std::sync::Arc<[u8]>>,
        width: Option<Pt>,
        height: Option<Pt>,
        alt_text: impl Into<String>,
    ) -> Self {
        let id = self.resources.insert_image(format, bytes);
        self.active_section_mut()
            .push_block(Block::Image(ImageBlock {
                resource_id: id,
                width,
                height,
                alt_text: Some(alt_text.into()),
                alignment: Some(Alignment::Center),
            }));
        self
    }

    /// Registers an image in [`Document::resources`] and appends it as a centered block image.
    pub fn image_block(
        mut self,
        format: ImageFormat,
        bytes: impl Into<std::sync::Arc<[u8]>>,
        width: Pt,
        height: Pt,
        alt_text: impl Into<String>,
    ) -> Self {
        let id = self.resources.insert_image(format, bytes);
        self.active_section_mut()
            .push_block(Block::Image(ImageBlock {
                resource_id: id,
                width: Some(width),
                height: Some(height),
                alt_text: Some(alt_text.into()),
                alignment: Some(Alignment::Center),
            }));
        self
    }

    /// Appends an explicit page break to the active section.
    pub fn page_break(mut self) -> Self {
        self.active_section_mut().push_block(Block::PageBreak);
        self
    }

    /// Returns a clean, human-readable structural summary of this document,
    /// ideal for quick terminal debugging (`println!("{}", doc.summary())`).
    pub fn summary(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Document");
        if let Some(title) = &self.metadata.title {
            let _ = writeln!(out, "  title: \"{title}\"");
        }
        if let Some(author) = &self.metadata.author {
            let _ = writeln!(out, "  author: \"{author}\"");
        }
        if let Some(lang) = &self.metadata.language {
            let _ = writeln!(out, "  language: \"{lang}\"");
        }
        let _ = writeln!(
            out,
            "  styles: {}, resources: {}, sections: {}",
            self.stylesheet.len(),
            self.resources.len(),
            self.sections.len()
        );

        for (s_idx, section) in self.sections.iter().enumerate() {
            let ps = section.page_setup;
            let _ = writeln!(
                out,
                "  Section[{s_idx}] ({:.1}×{:.1}pt {:?}, header={}, footer={}, blocks={})",
                ps.width.get(),
                ps.height.get(),
                ps.orientation,
                section.header.is_some(),
                section.footer.is_some(),
                section.blocks.len()
            );
            for (b_idx, block) in section.blocks.iter().enumerate() {
                match block {
                    Block::Paragraph(p) => {
                        let preview = truncate_preview(&p.plain_text(), 60);
                        let _ = writeln!(
                            out,
                            "    [{b_idx}] Paragraph ({} inlines): \"{preview}\"",
                            p.inlines.len()
                        );
                    }
                    Block::Table(t) => {
                        let _ = writeln!(
                            out,
                            "    [{b_idx}] Table ({} rows, {} cols)",
                            t.rows.len(),
                            t.column_widths.len()
                        );
                    }
                    Block::List(l) => {
                        let _ = writeln!(
                            out,
                            "    [{b_idx}] List ({:?}, {} items)",
                            l.kind,
                            l.items.len()
                        );
                    }
                    Block::Image(img) => {
                        let _ = writeln!(out, "    [{b_idx}] Image ({})", img.resource_id);
                    }
                    Block::TableOfContents(toc) => {
                        let _ = writeln!(
                            out,
                            "    [{b_idx}] TableOfContents (\"{}\", max_level={})",
                            toc.title, toc.max_level
                        );
                    }
                    Block::PageBreak => {
                        let _ = writeln!(out, "    [{b_idx}] PageBreak");
                    }
                }
            }
        }
        out
    }
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    let single_line = text.replace('\n', " ");
    let mut chars = single_line.chars();
    let preview: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{preview}...")
    } else {
        preview
    }
}

impl Paragraph {
    /// Sets the horizontal alignment of this paragraph.
    pub const fn align(mut self, alignment: Alignment) -> Self {
        self.style.alignment = Some(alignment);
        self
    }

    /// Appends a plain text run.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.inlines.push(Inline::TextRun(TextRun::new(text)));
        self
    }

    /// Appends a bold text run.
    pub fn bold(mut self, text: impl Into<String>) -> Self {
        self.inlines.push(Inline::TextRun(
            TextRun::new(text).with_style(TextStyle::bold()),
        ));
        self
    }

    /// Appends an italic text run.
    pub fn italic(mut self, text: impl Into<String>) -> Self {
        self.inlines.push(Inline::TextRun(
            TextRun::new(text).with_style(TextStyle::italic()),
        ));
        self
    }

    /// Appends a text run with a custom [`TextStyle`].
    pub fn styled(mut self, text: impl Into<String>, style: TextStyle) -> Self {
        self.inlines
            .push(Inline::TextRun(TextRun::new(text).with_style(style)));
        self
    }

    /// Appends an external hyperlink.
    pub fn link(mut self, url: impl Into<String>, label: impl Into<String>) -> Self {
        self.inlines.push(Inline::Link(Link::new(url, label)));
        self
    }

    /// Appends an inline image referencing a [`ResourceId`].
    pub fn image(mut self, resource_id: ResourceId, width: Pt, height: Pt) -> Self {
        self.inlines.push(Inline::Image(InlineImage {
            resource_id,
            width: Some(width),
            height: Some(height),
            alt_text: None,
        }));
        self
    }

    /// Appends a soft line break.
    pub fn line_break(mut self) -> Self {
        self.inlines.push(Inline::LineBreak(LineBreak));
        self
    }
}

impl List {
    /// Builds an unordered (bulleted) list from an iterator of text items.
    pub fn unordered<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut list = Self::new(ListKind::Unordered);
        for item in items {
            list.push_item(ListItem::from_text(item));
        }
        list
    }

    /// Builds an ordered (numbered) list from an iterator of text items.
    pub fn ordered<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut list = Self::new(ListKind::Ordered);
        for item in items {
            list.push_item(ListItem::from_text(item));
        }
        list
    }
}

impl Table {
    /// Builds a [`Table`] from an iterator of rows, where each row is an iterator of cell texts.
    pub fn from_rows<R, C, S>(rows: R) -> Self
    where
        R: IntoIterator<Item = C>,
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut table = Self::new();
        for row_cells in rows {
            let mut row = TableRow::new();
            for text in row_cells {
                row.push_cell(TableCell::from_text(text));
            }
            table.push_row(row);
        }
        table
    }

    /// Builds a [`Table`] with a marked header row followed by body rows.
    pub fn with_header<H, HS, R, C, S>(headers: H, rows: R) -> Self
    where
        H: IntoIterator<Item = HS>,
        HS: Into<String>,
        R: IntoIterator<Item = C>,
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut table = Self::new();
        let header_cells: Vec<TableCell> = headers.into_iter().map(TableCell::from_text).collect();
        table.push_row(TableRow::header(header_cells));
        for row_cells in rows {
            let mut row = TableRow::new();
            for text in row_cells {
                row.push_cell(TableCell::from_text(text));
            }
            table.push_row(row);
        }
        table
    }

    /// Enables zebra striping by applying `stripe_color` to alternating body rows
    /// (accepts [`crate::Color`], hex `"#F1F5F9"`, or RGB tuple).
    pub fn striped(mut self, stripe_color: impl IntoColor) -> Self {
        self.style.stripe_color = Some(stripe_color.into_color());
        self
    }

    /// Sets the default background fill color for header rows
    /// (accepts [`crate::Color`], hex `"#1E293B"`, or RGB tuple).
    pub fn with_header_background(mut self, color: impl IntoColor) -> Self {
        self.style.header_background = Some(color.into_color());
        self
    }

    /// Short alias for [`Table::with_header_background`].
    pub fn header_bg(self, color: impl IntoColor) -> Self {
        self.with_header_background(color)
    }

    /// Sets the table-level borders.
    pub const fn with_borders(mut self, borders: Borders) -> Self {
        self.style.borders = borders;
        self
    }

    /// Sets the default cell padding in points.
    pub fn with_cell_padding(mut self, padding: impl Into<Pt>) -> Self {
        self.style.cell_padding = Some(padding.into());
        self
    }

    /// Short alias for [`Table::with_cell_padding`].
    pub fn padding(self, padding: impl Into<Pt>) -> Self {
        self.with_cell_padding(padding)
    }
}

/// Fluent Layer-1 builder for constructing richly styled tables inside [`Document::table`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableBuilder {
    table: Table,
}

impl TableBuilder {
    /// Creates an empty [`TableBuilder`].
    pub const fn new() -> Self {
        Self {
            table: Table::new(),
        }
    }

    /// Appends a header row from plain-text cell values.
    pub fn header<I, S>(mut self, cells: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let row_cells: Vec<TableCell> = cells.into_iter().map(TableCell::from_text).collect();
        self.table.push_row(TableRow::header(row_cells));
        self
    }

    /// Appends a styled header row built with a [`RowBuilder`] closure.
    pub fn styled_header<F>(mut self, build: F) -> Self
    where
        F: FnOnce(RowBuilder) -> RowBuilder,
    {
        let mut row = build(RowBuilder::new()).build();
        row.is_header = true;
        self.table.push_row(row);
        self
    }

    /// Appends a body row from plain-text cell values.
    pub fn row<I, S>(mut self, cells: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut row = TableRow::new();
        for text in cells {
            row.push_cell(TableCell::from_text(text));
        }
        self.table.push_row(row);
        self
    }

    /// Appends a styled body row built with a [`RowBuilder`] closure.
    pub fn styled_row<F>(mut self, build: F) -> Self
    where
        F: FnOnce(RowBuilder) -> RowBuilder,
    {
        let row = build(RowBuilder::new()).build();
        self.table.push_row(row);
        self
    }

    /// Sets the default background fill color for header rows (e.g. `"#1E293B"`).
    pub fn header_bg(mut self, color: impl IntoColor) -> Self {
        self.table.style.header_background = Some(color.into_color());
        self
    }

    /// Enables alternating zebra-stripe shading on body rows (e.g. `"#F1F5F9"`).
    pub fn striped(mut self, color: impl IntoColor) -> Self {
        self.table.style.stripe_color = Some(color.into_color());
        self
    }

    /// Sets uniform cell padding in points (e.g. `6.0`).
    pub fn padding(mut self, padding: impl Into<Pt>) -> Self {
        self.table.style.cell_padding = Some(padding.into());
        self
    }

    /// Sets uniform borders on all sides of the table (e.g. `.borders(0.5, "#CBD5E1")`).
    pub fn borders(mut self, width: impl Into<Pt>, color: impl IntoColor) -> Self {
        self.table.style.borders = Borders::all(Border::new(width, color));
        self
    }

    /// Sets custom per-side table borders.
    pub const fn custom_borders(mut self, borders: Borders) -> Self {
        self.table.style.borders = borders;
        self
    }

    /// Sets explicit column widths in points.
    pub fn column_widths<I, P>(mut self, widths: I) -> Self
    where
        I: IntoIterator<Item = P>,
        P: Into<Pt>,
    {
        self.table.column_widths = widths.into_iter().map(Into::into).collect();
        self
    }

    /// Sets horizontal alignment of the table on the page.
    pub const fn align(mut self, alignment: Alignment) -> Self {
        self.table.style.alignment = Some(alignment);
        self
    }

    /// Consumes this builder and returns the constructed [`Table`].
    pub fn build(self) -> Table {
        self.table
    }
}

/// Fluent builder for a single row with per-cell styling inside [`TableBuilder::styled_row`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowBuilder {
    row: TableRow,
}

impl RowBuilder {
    /// Creates an empty [`RowBuilder`].
    pub const fn new() -> Self {
        Self {
            row: TableRow::new(),
        }
    }

    /// Appends a new cell with plain text. Subsequent cell modifiers (`.bg()`, `.bold()`,
    /// `.valign()`, `.col_span()`, etc.) apply to this cell.
    pub fn cell(mut self, text: impl Into<String>) -> Self {
        self.row.push_cell(TableCell::from_text(text));
        self
    }

    /// Sets the background color of the most recently added cell (e.g. `"#FEF3C7"`).
    pub fn bg(mut self, color: impl IntoColor) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            cell.background = Some(color.into_color());
        }
        self
    }

    /// Sets the vertical alignment of the most recently added cell.
    pub fn valign(mut self, alignment: VerticalAlignment) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            cell.vertical_alignment = Some(alignment);
        }
        self
    }

    /// Sets the horizontal column span of the most recently added cell.
    pub fn col_span(mut self, span: u32) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            cell.col_span = span;
        }
        self
    }

    /// Sets the vertical row span of the most recently added cell.
    pub fn row_span(mut self, span: u32) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            cell.row_span = span;
        }
        self
    }

    /// Sets an explicit width in points on the most recently added cell.
    pub fn width(mut self, width: impl Into<Pt>) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            cell.width = Some(width.into());
        }
        self
    }

    /// Sets custom borders on the most recently added cell.
    pub fn borders(mut self, borders: Borders) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            cell.borders = Some(borders);
        }
        self
    }

    /// Makes the text in the most recently added cell bold.
    pub fn bold(mut self) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            for block in &mut cell.blocks {
                if let Block::Paragraph(p) = block {
                    p.style.text.bold = Some(true);
                }
            }
        }
        self
    }

    /// Sets the text color of the most recently added cell (e.g. `"#FFFFFF"`).
    pub fn color(mut self, color: impl IntoColor) -> Self {
        let c = color.into_color();
        if let Some(cell) = self.row.cells.last_mut() {
            for block in &mut cell.blocks {
                if let Block::Paragraph(p) = block {
                    p.style.text.color = Some(c);
                }
            }
        }
        self
    }

    /// Sets the horizontal alignment of paragraphs inside the most recently added cell.
    pub fn align(mut self, alignment: Alignment) -> Self {
        if let Some(cell) = self.row.cells.last_mut() {
            for block in &mut cell.blocks {
                if let Block::Paragraph(p) = block {
                    p.style.alignment = Some(alignment);
                }
            }
        }
        self
    }

    /// Consumes this builder and returns the constructed [`TableRow`].
    pub fn build(self) -> TableRow {
        self.row
    }
}
