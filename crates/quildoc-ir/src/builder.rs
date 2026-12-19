//! Ergonomic fluent builders and human-readable debugging helpers for the Document IR.
//!
//! Designed around the `quildoc` DX principle:
//! **Easy to understand, easy to write, easy to debug.**

use std::fmt::Write as _;

use crate::ir::{
    Block, Document, HeaderFooter, ImageBlock, Inline, InlineImage, LineBreak, Link, List,
    ListItem, ListKind, PageSetup, Paragraph, Section, Table, TableCell, TableOfContents, TableRow,
    TextRun, Watermark,
};
use crate::resource::{ImageFormat, ResourceId};
use crate::style::{Alignment, Borders, Color, ParagraphStyle, Style, TextStyle};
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

    /// Sets a plain-text running footer on the active section.
    pub fn footer_text(mut self, text: impl Into<String>) -> Self {
        let mut hf = HeaderFooter::new();
        hf.push_block(Block::Paragraph(Paragraph::from_text(text)));
        self.active_section_mut().footer = Some(hf);
        self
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

    /// Appends a pre-built [`Table`] to the active section.
    pub fn add_table(mut self, table: Table) -> Self {
        self.active_section_mut().push_table(table);
        self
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

    /// Enables zebra striping by applying `stripe_color` to alternating body rows.
    pub const fn striped(mut self, stripe_color: Color) -> Self {
        self.style.stripe_color = Some(stripe_color);
        self
    }

    /// Sets the default background fill color for header rows.
    pub const fn with_header_background(mut self, color: Color) -> Self {
        self.style.header_background = Some(color);
        self
    }

    /// Sets the table-level borders.
    pub const fn with_borders(mut self, borders: Borders) -> Self {
        self.style.borders = borders;
        self
    }

    /// Sets the default cell padding in points.
    pub const fn with_cell_padding(mut self, padding: Pt) -> Self {
        self.style.cell_padding = Some(padding);
        self
    }
}
