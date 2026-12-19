//! Greedy block layout, line wrapping, multi-page table splitting, and pagination engine.

use quildoc_ir::{
    Alignment, Block, Border, Borders, Color, Diagnostics, Document, HeaderFooter, ImageBlock,
    ImageFormat, Inline, List, ListKind, PageSetup, Paragraph, Pt, ResolvedParagraphStyle,
    ResolvedTextStyle, ResourceId, Section, Table, TableOfContents, TableRow, TextStyle,
    UnderlineStyle, VerticalAlignment,
};

use crate::error::LayoutError;
use crate::font::{FontId, FontRegistry};
use crate::tree::{
    LayoutItem, LayoutPage, LayoutTree, PositionedImage, PositionedLine, PositionedLink,
    PositionedRect, PositionedText, PositionedWatermark,
};

#[derive(Debug, Clone)]
struct TocEntry {
    title: String,
    level: u8,
    page_number: u32,
}

/// Format-independent document layout and pagination engine.
pub struct LayoutEngine<'a> {
    fonts: &'a FontRegistry,
}

impl<'a> LayoutEngine<'a> {
    /// Creates a new [`LayoutEngine`] backed by the given [`FontRegistry`].
    pub const fn new(fonts: &'a FontRegistry) -> Self {
        Self { fonts }
    }

    /// Validates and lays out `document` into a paginated [`LayoutTree`].
    ///
    /// # Errors
    ///
    /// Returns [`LayoutError::Core`] if `document` fails structural validation
    /// (`Document::validate`) or stylesheet inheritance resolution (such as a
    /// missing style or inheritance cycle).
    pub fn layout(&self, document: &Document) -> Result<LayoutTree, LayoutError> {
        document.validate()?;

        let has_toc = document.sections.iter().any(|s| {
            s.blocks
                .iter()
                .any(|b| matches!(b, Block::TableOfContents(_)))
        });

        if has_toc {
            // Pass 1: collect real heading page numbers.
            let (_, recorded_headings) = self.layout_pass(document, &[])?;
            // Pass 2: render final layout with populated TOC page numbers.
            let (tree, _) = self.layout_pass(document, &recorded_headings)?;
            Ok(tree)
        } else {
            let (tree, _) = self.layout_pass(document, &[])?;
            Ok(tree)
        }
    }

    #[allow(clippy::too_many_lines)]
    fn layout_pass(
        &self,
        document: &Document,
        toc_entries: &[TocEntry],
    ) -> Result<(LayoutTree, Vec<TocEntry>), LayoutError> {
        let mut diagnostics = Diagnostics::new();
        let mut pages: Vec<LayoutPage> = Vec::new();
        let mut page_sections: Vec<(usize, usize)> = Vec::new();
        let mut recorded_headings: Vec<TocEntry> = Vec::new();

        if document.sections.is_empty() {
            let ps = PageSetup::a4();
            pages.push(LayoutPage {
                number: 1,
                total_pages: 1,
                width: ps.width,
                height: ps.height,
                items: Vec::new(),
            });
            return Ok((LayoutTree { pages, diagnostics }, recorded_headings));
        }

        for (sec_idx, section) in document.sections.iter().enumerate() {
            let start_page = pages.len();
            self.layout_section(
                document,
                section,
                toc_entries,
                &mut recorded_headings,
                &mut pages,
                &mut diagnostics,
            )?;
            for (local_idx, _) in (start_page..pages.len()).enumerate() {
                page_sections.push((sec_idx, local_idx));
            }
        }

        // Assign final 1-based page numbers, total_pages, watermarks, and headers/footers.
        let total = u32::try_from(pages.len()).unwrap_or(u32::MAX);
        for (idx, page) in pages.iter_mut().enumerate() {
            let number = u32::try_from(idx + 1).unwrap_or(u32::MAX);
            page.number = number;
            page.total_pages = total;

            // Render optional translucent diagonal watermark behind page content.
            if let Some(wm) = &document.watermark
                && !wm.text.is_empty()
            {
                let font_id = self
                    .fonts
                    .resolve("sans-serif", true, false, &mut diagnostics);
                let width = self.fonts.measure_text(font_id, wm.font_size, &wm.text);
                page.items.insert(
                    0,
                    LayoutItem::Watermark(PositionedWatermark {
                        text: wm.text.clone(),
                        x: Pt::new(page.width.get() / 2.0),
                        y: Pt::new(page.height.get() / 2.0),
                        width,
                        font_id,
                        font_size: wm.font_size,
                        color: wm.color,
                        opacity: wm.opacity,
                        angle_deg: wm.angle_deg,
                    }),
                );
            }

            if let Some(&(sec_idx, local_idx)) = page_sections.get(idx) {
                let section = &document.sections[sec_idx];
                let (header, footer) = if section.different_first_page && local_idx == 0 {
                    (
                        section.first_page_header.as_ref(),
                        section.first_page_footer.as_ref(),
                    )
                } else {
                    (section.header.as_ref(), section.footer.as_ref())
                };

                if let Some(hdr) = header {
                    self.render_header_footer(
                        document,
                        hdr,
                        section.page_setup,
                        true,
                        number,
                        total,
                        &mut page.items,
                        &mut diagnostics,
                    )?;
                }
                if let Some(ftr) = footer {
                    self.render_header_footer(
                        document,
                        ftr,
                        section.page_setup,
                        false,
                        number,
                        total,
                        &mut page.items,
                        &mut diagnostics,
                    )?;
                }
            }
        }

        Ok((LayoutTree { pages, diagnostics }, recorded_headings))
    }

    fn layout_section(
        &self,
        doc: &Document,
        section: &Section,
        toc_entries: &[TocEntry],
        recorded_headings: &mut Vec<TocEntry>,
        pages: &mut Vec<LayoutPage>,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), LayoutError> {
        let ps = section.page_setup;
        let mut cursor_y = ps.margins.top;
        let content_x = ps.margins.left;
        let content_w = ps.content_width();
        let bottom_limit = ps.height - ps.margins.bottom;

        pages.push(new_page(ps));

        for block in &section.blocks {
            match block {
                Block::PageBreak => {
                    pages.push(new_page(ps));
                    cursor_y = ps.margins.top;
                }
                Block::Paragraph(para) => {
                    let heading_level = detect_heading_level(para, &doc.stylesheet);
                    self.layout_paragraph(
                        doc,
                        para,
                        content_x,
                        content_w,
                        ps,
                        bottom_limit,
                        &mut cursor_y,
                        pages,
                        diagnostics,
                    )?;
                    if let Some(level) = heading_level {
                        let page_num = u32::try_from(pages.len()).unwrap_or(u32::MAX);
                        let title = para.plain_text().trim().to_owned();
                        if !title.is_empty() {
                            recorded_headings.push(TocEntry {
                                title,
                                level,
                                page_number: page_num,
                            });
                        }
                    }
                }
                Block::List(list) => {
                    self.layout_list(
                        doc,
                        list,
                        content_x,
                        content_w,
                        ps,
                        bottom_limit,
                        &mut cursor_y,
                        pages,
                        diagnostics,
                    )?;
                }
                Block::Table(table) => {
                    self.layout_table(
                        doc,
                        table,
                        content_x,
                        content_w,
                        ps,
                        bottom_limit,
                        &mut cursor_y,
                        pages,
                        diagnostics,
                    )?;
                }
                Block::Image(img) => {
                    self.layout_image_block(
                        doc,
                        img,
                        content_x,
                        content_w,
                        ps,
                        bottom_limit,
                        &mut cursor_y,
                        pages,
                    );
                }
                Block::TableOfContents(toc) => {
                    self.layout_toc(
                        doc,
                        toc,
                        toc_entries,
                        content_x,
                        content_w,
                        ps,
                        bottom_limit,
                        &mut cursor_y,
                        pages,
                        diagnostics,
                    )?;
                }
            }
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_toc(
        &self,
        doc: &Document,
        toc: &TableOfContents,
        entries: &[TocEntry],
        origin_x: Pt,
        avail_w: Pt,
        ps: PageSetup,
        bottom_limit: Pt,
        cursor_y: &mut Pt,
        pages: &mut Vec<LayoutPage>,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), LayoutError> {
        let title_para = Paragraph::new()
            .with_style(
                quildoc_ir::ParagraphStyle::new()
                    .with_space_before(Pt::new(8.0))
                    .with_space_after(Pt::new(6.0)),
            )
            .with_run(
                quildoc_ir::TextRun::new(&toc.title)
                    .with_style(TextStyle::bold().with_font_size(Pt::new(14.0))),
            );
        self.layout_paragraph(
            doc,
            &title_para,
            origin_x,
            avail_w,
            ps,
            bottom_limit,
            cursor_y,
            pages,
            diagnostics,
        )?;

        let font_id = self.fonts.resolve("sans-serif", false, false, diagnostics);
        let font_size = Pt::new(10.5);
        let metrics = self.fonts.metrics(font_id, font_size);
        let line_h = Pt::new(font_size.get() * 1.45);

        for entry in entries.iter().filter(|e| e.level <= toc.max_level) {
            if cursor_y.get() + line_h.get() > bottom_limit.get()
                && cursor_y.get() > ps.margins.top.get()
            {
                pages.push(new_page(ps));
                *cursor_y = ps.margins.top;
            }
            let indent = Pt::new(f32::from(entry.level.saturating_sub(1)) * 14.0);
            let title_x = origin_x + indent;
            let page_str = entry.page_number.to_string();
            let title_w = self.fonts.measure_text(font_id, font_size, &entry.title);
            let page_w = self.fonts.measure_text(font_id, font_size, &page_str);
            let page_x = origin_x + Pt::new((avail_w.get() - page_w.get()).max(0.0));

            let title_glyphs = self
                .fonts
                .shape_text(font_id, font_size, &entry.title)
                .unwrap_or_default();
            let page_glyphs = self
                .fonts
                .shape_text(font_id, font_size, &page_str)
                .unwrap_or_default();

            if let Some(page) = pages.last_mut() {
                page.items.push(LayoutItem::Text(PositionedText {
                    x: title_x,
                    y: *cursor_y,
                    baseline_offset: metrics.ascent,
                    width: title_w,
                    height: line_h,
                    text: entry.title.clone(),
                    font_id,
                    font_size,
                    color: Color::BLACK,
                    underline: UnderlineStyle::None,
                    shaped_glyphs: title_glyphs,
                }));
                page.items.push(LayoutItem::Text(PositionedText {
                    x: page_x,
                    y: *cursor_y,
                    baseline_offset: metrics.ascent,
                    width: page_w,
                    height: line_h,
                    text: page_str,
                    font_id,
                    font_size,
                    color: Color::rgb(90, 90, 90),
                    underline: UnderlineStyle::None,
                    shaped_glyphs: page_glyphs,
                }));
            }
            *cursor_y += line_h;
        }
        *cursor_y += Pt::new(8.0);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn render_header_footer(
        &self,
        doc: &Document,
        hf: &HeaderFooter,
        ps: PageSetup,
        is_header: bool,
        page_num: u32,
        total_pages: u32,
        out_items: &mut Vec<LayoutItem>,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), LayoutError> {
        let mut y = if is_header {
            Pt::new((ps.margins.top.get() * 0.45).max(12.0))
        } else {
            Pt::new((ps.height.get() - ps.margins.bottom.get() * 0.65).max(0.0))
        };
        let x = ps.margins.left;
        let w = ps.content_width();

        for block in &hf.blocks {
            if let Block::Paragraph(para) = block {
                let mut replaced = para.clone();
                replaced.replace_text("{{PAGE}}", &page_num.to_string());
                replaced.replace_text("{{PAGES}}", &total_pages.to_string());

                let p_style = doc
                    .stylesheet
                    .resolve_paragraph_style(replaced.style_id.as_ref(), &replaced.style)?;
                let lines = self.wrap_paragraph(doc, &replaced, &p_style, w, diagnostics)?;
                let line_count = lines.len();
                for (l_idx, line) in lines.iter().enumerate() {
                    emit_line(
                        self.fonts,
                        line,
                        x,
                        y,
                        w,
                        p_style.alignment,
                        l_idx + 1 == line_count,
                        out_items,
                    );
                    y += line.height;
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_paragraph(
        &self,
        doc: &Document,
        para: &Paragraph,
        origin_x: Pt,
        avail_w: Pt,
        ps: PageSetup,
        bottom_limit: Pt,
        cursor_y: &mut Pt,
        pages: &mut Vec<LayoutPage>,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), LayoutError> {
        let p_style = doc
            .stylesheet
            .resolve_paragraph_style(para.style_id.as_ref(), &para.style)?;

        let left_x = origin_x + p_style.indent_left;
        let effective_w = Pt::new(
            (avail_w.get() - p_style.indent_left.get() - p_style.indent_right.get()).max(20.0),
        );

        let lines = self.wrap_paragraph(doc, para, &p_style, effective_w, diagnostics)?;
        *cursor_y += p_style.space_before;

        // If keep_together is set and the whole paragraph fits on a fresh page, move it together.
        let total_height: f32 = lines.iter().map(|l| l.height.get()).sum();
        if p_style.keep_together
            && cursor_y.get() + total_height > bottom_limit.get()
            && cursor_y.get() > ps.margins.top.get()
            && total_height <= ps.content_height().get()
        {
            pages.push(new_page(ps));
            *cursor_y = ps.margins.top;
        }

        let line_count = lines.len();
        for (line_idx, line) in lines.iter().enumerate() {
            if cursor_y.get() + line.height.get() > bottom_limit.get()
                && cursor_y.get() > ps.margins.top.get()
            {
                pages.push(new_page(ps));
                *cursor_y = ps.margins.top;
            }
            let indent = if line_idx == 0 {
                p_style.indent_first_line
            } else {
                Pt::ZERO
            };
            let line_x = left_x + indent;
            let line_w = Pt::new((effective_w.get() - indent.get()).max(10.0));
            if let Some(page) = pages.last_mut() {
                emit_line(
                    self.fonts,
                    line,
                    line_x,
                    *cursor_y,
                    line_w,
                    p_style.alignment,
                    line_idx + 1 == line_count,
                    &mut page.items,
                );
            }
            *cursor_y += line.height;
        }

        *cursor_y += p_style.space_after;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_list(
        &self,
        doc: &Document,
        list: &List,
        origin_x: Pt,
        avail_w: Pt,
        ps: PageSetup,
        bottom_limit: Pt,
        cursor_y: &mut Pt,
        pages: &mut Vec<LayoutPage>,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), LayoutError> {
        let mut counter = 1u32;
        for item in &list.items {
            let level_indent = Pt::new(18.0 * f32::from(item.level + 1));
            let marker = match list.kind {
                ListKind::Unordered => "• ".to_owned(),
                ListKind::Ordered => {
                    let s = format!("{counter}. ");
                    counter += 1;
                    s
                }
            };

            for (b_idx, block) in item.blocks.iter().enumerate() {
                if let Block::Paragraph(p) = block {
                    let mut p_copy = p.clone();
                    if b_idx == 0 {
                        p_copy
                            .inlines
                            .insert(0, Inline::TextRun(quildoc_ir::TextRun::new(marker.clone())));
                    }
                    let item_x = origin_x + level_indent;
                    let item_w = Pt::new((avail_w.get() - level_indent.get()).max(20.0));
                    self.layout_paragraph(
                        doc,
                        &p_copy,
                        item_x,
                        item_w,
                        ps,
                        bottom_limit,
                        cursor_y,
                        pages,
                        diagnostics,
                    )?;
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_image_block(
        &self,
        doc: &Document,
        img: &ImageBlock,
        origin_x: Pt,
        avail_w: Pt,
        ps: PageSetup,
        bottom_limit: Pt,
        cursor_y: &mut Pt,
        pages: &mut Vec<LayoutPage>,
    ) {
        let _ = self;
        let (raw_w, raw_h) =
            resolve_image_dimensions(doc, img.resource_id, img.width, img.height, 120.0, 80.0);
        let (clamped_w, height) = if raw_w.get() > avail_w.get() && raw_w.get() > 0.0 {
            let scale = avail_w.get() / raw_w.get();
            (avail_w, Pt::new(raw_h.get() * scale))
        } else {
            (raw_w, raw_h)
        };

        if cursor_y.get() + height.get() > bottom_limit.get()
            && cursor_y.get() > ps.margins.top.get()
        {
            pages.push(new_page(ps));
            *cursor_y = ps.margins.top;
        }

        let x = match img.alignment.unwrap_or(Alignment::Left) {
            Alignment::Left | Alignment::Justify => origin_x,
            Alignment::Center => {
                origin_x + Pt::new((avail_w.get() - clamped_w.get()).max(0.0) / 2.0)
            }
            Alignment::Right => origin_x + Pt::new((avail_w.get() - clamped_w.get()).max(0.0)),
        };

        if let Some(page) = pages.last_mut() {
            page.items.push(LayoutItem::Image(PositionedImage {
                x,
                y: *cursor_y,
                width: clamped_w,
                height,
                resource_id: img.resource_id,
            }));
        }
        *cursor_y += height + Pt::new(6.0);
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn layout_table(
        &self,
        doc: &Document,
        table: &Table,
        origin_x: Pt,
        avail_w: Pt,
        ps: PageSetup,
        bottom_limit: Pt,
        cursor_y: &mut Pt,
        pages: &mut Vec<LayoutPage>,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), LayoutError> {
        if table.rows.is_empty() {
            return Ok(());
        }

        let num_cols = compute_table_columns(table);
        if num_cols == 0 {
            return Ok(());
        }

        let col_widths = resolve_column_widths(table, num_cols, avail_w);
        let padding = table.style.cell_padding.unwrap_or(Pt::new(4.0));
        let default_borders = if table.style.borders.is_empty() {
            Borders::all(Border::new(Pt::new(0.5), Color::rgb(180, 180, 180)))
        } else {
            table.style.borders
        };

        // Pre-layout every row so we know exact row heights and can repeat headers across pages.
        let mut laid_rows: Vec<(bool, LaidTableRow)> = Vec::with_capacity(table.rows.len());
        let mut body_row_idx = 0usize;
        for row in &table.rows {
            let is_striped_row = !row.is_header && body_row_idx % 2 == 1;
            if !row.is_header {
                body_row_idx += 1;
            }
            let laid = self.measure_table_row(
                doc,
                table,
                row,
                is_striped_row,
                &col_widths,
                padding,
                default_borders,
                diagnostics,
            )?;
            laid_rows.push((row.is_header, laid));
        }

        let header_rows: Vec<&LaidTableRow> = laid_rows
            .iter()
            .take_while(|(is_hdr, _)| *is_hdr)
            .map(|(_, r)| r)
            .collect();

        for (row_idx, (_, laid_row)) in laid_rows.iter().enumerate() {
            let needs_break = cursor_y.get() + laid_row.height.get() > bottom_limit.get()
                && cursor_y.get() > ps.margins.top.get();

            if needs_break {
                pages.push(new_page(ps));
                *cursor_y = ps.margins.top;

                // Repeat header rows on the new page if we're past the header section.
                if row_idx >= header_rows.len() {
                    for hdr in &header_rows {
                        if let Some(page) = pages.last_mut() {
                            emit_table_row(
                                self.fonts,
                                hdr,
                                origin_x,
                                *cursor_y,
                                padding,
                                &mut page.items,
                            );
                        }
                        *cursor_y += hdr.height;
                    }
                }
            }

            if let Some(page) = pages.last_mut() {
                emit_table_row(
                    self.fonts,
                    laid_row,
                    origin_x,
                    *cursor_y,
                    padding,
                    &mut page.items,
                );
            }
            *cursor_y += laid_row.height;
        }

        *cursor_y += Pt::new(6.0);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn measure_table_row(
        &self,
        doc: &Document,
        table: &Table,
        row: &TableRow,
        is_striped_row: bool,
        col_widths: &[Pt],
        padding: Pt,
        default_borders: Borders,
        diagnostics: &mut Diagnostics,
    ) -> Result<LaidTableRow, LayoutError> {
        let mut cells = Vec::with_capacity(row.cells.len());
        let mut col_idx = 0usize;
        let mut max_height = Pt::new(16.0);
        let mut x_offset = Pt::ZERO;

        for cell in &row.cells {
            let span =
                (cell.col_span.max(1) as usize).min(col_widths.len().saturating_sub(col_idx));
            let cell_w: f32 = col_widths[col_idx..col_idx + span]
                .iter()
                .map(|w| w.get())
                .sum();
            let cell_w = Pt::new(cell_w.max(10.0));
            let inner_w = Pt::new((cell_w.get() - padding.get() * 2.0).max(8.0));

            let mut cell_lines: Vec<(WrappedLine, Alignment)> = Vec::new();
            let mut content_h = 0.0_f32;

            for block in &cell.blocks {
                if let Block::Paragraph(p) = block {
                    let p_style = doc
                        .stylesheet
                        .resolve_paragraph_style(p.style_id.as_ref(), &p.style)?;
                    let wrapped = self.wrap_paragraph(doc, p, &p_style, inner_w, diagnostics)?;
                    for line in wrapped {
                        content_h += line.height.get();
                        cell_lines.push((line, p_style.alignment));
                    }
                }
            }

            let cell_h = content_h + padding.get() * 2.0;
            if cell_h > max_height.get() {
                max_height = Pt::new(cell_h);
            }

            let background = cell.background.or(if row.is_header {
                table
                    .style
                    .header_background
                    .or(Some(Color::rgb(240, 242, 245)))
            } else if is_striped_row {
                table.style.stripe_color
            } else {
                None
            });
            let borders = cell.borders.unwrap_or(default_borders);
            let vertical_alignment = cell.vertical_alignment.unwrap_or(VerticalAlignment::Top);

            cells.push(LaidTableCell {
                x_offset,
                width: cell_w,
                lines: cell_lines,
                content_height: Pt::new(content_h),
                background,
                borders,
                vertical_alignment,
            });

            x_offset += cell_w;
            col_idx += span;
            if col_idx >= col_widths.len() {
                break;
            }
        }

        Ok(LaidTableRow {
            height: max_height,
            cells,
        })
    }

    #[allow(clippy::too_many_lines)]
    fn wrap_paragraph(
        &self,
        doc: &Document,
        para: &Paragraph,
        p_style: &ResolvedParagraphStyle,
        max_width: Pt,
        diagnostics: &mut Diagnostics,
    ) -> Result<Vec<WrappedLine>, LayoutError> {
        let mut lines: Vec<WrappedLine> = Vec::new();
        let mut current = WrappedLine::empty();
        let line_height_mult = p_style.line_height.max(1.0);

        let default_font_id = self.fonts.resolve(
            &p_style.text.font_family,
            p_style.text.bold,
            p_style.text.italic,
            diagnostics,
        );
        let default_metrics = self.fonts.metrics(default_font_id, p_style.text.font_size);
        let default_line_h = Pt::new(p_style.text.font_size.get() * line_height_mult);

        for inline in &para.inlines {
            match inline {
                Inline::LineBreak(_) => {
                    if current.height.get() <= 0.0 {
                        current.height = default_line_h;
                        current.baseline_offset = default_metrics.ascent;
                    }
                    lines.push(current);
                    current = WrappedLine::empty();
                }
                Inline::TextRun(run) => {
                    let t_style = doc.stylesheet.resolve_text_style(
                        para.style_id.as_ref(),
                        &para.style,
                        run.style_id.as_ref(),
                        &run.style,
                    )?;
                    self.push_text_tokens(
                        &run.text,
                        &t_style,
                        None,
                        line_height_mult,
                        max_width,
                        &mut current,
                        &mut lines,
                        diagnostics,
                    );
                }
                Inline::Link(link) => {
                    for run in &link.runs {
                        let mut t_style = doc.stylesheet.resolve_text_style(
                            para.style_id.as_ref(),
                            &para.style,
                            run.style_id.as_ref(),
                            &run.style,
                        )?;
                        if run.style.color.is_none() {
                            t_style.color = Color::rgb(0, 82, 204);
                        }
                        if run.style.underline.is_none() {
                            t_style.underline = UnderlineStyle::Single;
                        }
                        self.push_text_tokens(
                            &run.text,
                            &t_style,
                            Some(&link.target),
                            line_height_mult,
                            max_width,
                            &mut current,
                            &mut lines,
                            diagnostics,
                        );
                    }
                }
                Inline::Image(img) => {
                    let (w, h) = resolve_image_dimensions(
                        doc,
                        img.resource_id,
                        img.width,
                        img.height,
                        64.0,
                        64.0,
                    );
                    if !current.fragments.is_empty()
                        && current.width.get() + w.get() > max_width.get()
                    {
                        lines.push(current);
                        current = WrappedLine::empty();
                    }
                    current.fragments.push(LineFragment::Image {
                        resource_id: img.resource_id,
                        width: w,
                        height: h,
                    });
                    current.width += w;
                    if h.get() > current.height.get() {
                        current.height = h;
                    }
                }
            }
        }

        if !current.fragments.is_empty() || lines.is_empty() {
            if current.height.get() <= 0.0 {
                current.height = default_line_h;
                current.baseline_offset = default_metrics.ascent;
            }
            lines.push(current);
        }

        Ok(lines)
    }

    #[allow(clippy::too_many_arguments)]
    fn push_text_tokens(
        &self,
        text: &str,
        style: &ResolvedTextStyle,
        link_target: Option<&str>,
        line_height_mult: f32,
        max_width: Pt,
        current: &mut WrappedLine,
        lines: &mut Vec<WrappedLine>,
        diagnostics: &mut Diagnostics,
    ) {
        let font_id = self
            .fonts
            .resolve(&style.font_family, style.bold, style.italic, diagnostics);
        let metrics = self.fonts.metrics(font_id, style.font_size);
        let line_h = Pt::new(style.font_size.get() * line_height_mult);

        for raw_token in split_preserving_whitespace(text) {
            // Soft-break single words wider than max_width by character boundary (BUG-004).
            let sub_tokens = split_oversized_token(raw_token, max_width, |s| {
                self.fonts.measure_text(font_id, style.font_size, s)
            });
            for token in sub_tokens {
                let token_w = self.fonts.measure_text(font_id, style.font_size, token);

                if !current.fragments.is_empty()
                    && !token.trim().is_empty()
                    && current.width.get() + token_w.get() > max_width.get()
                {
                    let finished = std::mem::replace(current, WrappedLine::empty());
                    lines.push(finished);
                }

                // Skip leading whitespace on a freshly wrapped line.
                if current.fragments.is_empty() && token.trim().is_empty() && !lines.is_empty() {
                    continue;
                }

                current.width += token_w;
                if line_h.get() > current.height.get() {
                    current.height = line_h;
                }
                if metrics.ascent.get() > current.baseline_offset.get() {
                    current.baseline_offset = metrics.ascent;
                }

                // Merge adjacent text fragments with identical styling & link target.
                if let Some(LineFragment::Text {
                    text: prev_text,
                    width: prev_w,
                    font_id: prev_font,
                    font_size: prev_size,
                    color: prev_color,
                    underline: prev_u,
                    link_target: prev_link,
                }) = current.fragments.last_mut()
                    && *prev_font == font_id
                    && *prev_size == style.font_size
                    && *prev_color == style.color
                    && *prev_u == style.underline
                    && prev_link.as_deref() == link_target
                {
                    prev_text.push_str(token);
                    *prev_w += token_w;
                } else {
                    current.fragments.push(LineFragment::Text {
                        text: token.to_owned(),
                        width: token_w,
                        font_id,
                        font_size: style.font_size,
                        color: style.color,
                        underline: style.underline,
                        link_target: link_target.map(ToOwned::to_owned),
                    });
                }
            }
        }
    }
}

fn new_page(ps: PageSetup) -> LayoutPage {
    LayoutPage {
        number: 0,
        total_pages: 0,
        width: ps.width,
        height: ps.height,
        items: Vec::new(),
    }
}

struct WrappedLine {
    fragments: Vec<LineFragment>,
    width: Pt,
    height: Pt,
    baseline_offset: Pt,
}

impl WrappedLine {
    const fn empty() -> Self {
        Self {
            fragments: Vec::new(),
            width: Pt::ZERO,
            height: Pt::ZERO,
            baseline_offset: Pt::ZERO,
        }
    }
}

enum LineFragment {
    Text {
        text: String,
        width: Pt,
        font_id: FontId,
        font_size: Pt,
        color: Color,
        underline: UnderlineStyle,
        link_target: Option<String>,
    },
    Image {
        resource_id: quildoc_ir::ResourceId,
        width: Pt,
        height: Pt,
    },
}

struct LaidTableCell {
    x_offset: Pt,
    width: Pt,
    lines: Vec<(WrappedLine, Alignment)>,
    content_height: Pt,
    background: Option<Color>,
    borders: Borders,
    vertical_alignment: VerticalAlignment,
}

struct LaidTableRow {
    height: Pt,
    cells: Vec<LaidTableCell>,
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn emit_line(
    fonts: &FontRegistry,
    line: &WrappedLine,
    origin_x: Pt,
    y: Pt,
    avail_w: Pt,
    alignment: Alignment,
    is_last_line: bool,
    out: &mut Vec<LayoutItem>,
) {
    let extra = (avail_w.get() - line.width.get()).max(0.0);

    // True full-width justification on non-last lines by distributing extra width across spaces.
    if alignment == Alignment::Justify
        && !is_last_line
        && extra > 0.5
        && extra < avail_w.get() * 0.45
        && line
            .fragments
            .iter()
            .all(|f| matches!(f, LineFragment::Text { .. }))
    {
        struct WordPiece {
            text: String,
            width: Pt,
            font_id: FontId,
            font_size: Pt,
            color: Color,
            underline: UnderlineStyle,
            link_target: Option<String>,
            is_ws: bool,
        }
        let mut word_pieces: Vec<WordPiece> = Vec::new();
        for frag in &line.fragments {
            if let LineFragment::Text {
                text,
                font_id,
                font_size,
                color,
                underline,
                link_target,
                ..
            } = frag
            {
                for tok in split_preserving_whitespace(text) {
                    let is_ws = tok.trim().is_empty();
                    let width = fonts.measure_text(*font_id, *font_size, tok);
                    word_pieces.push(WordPiece {
                        text: tok.to_owned(),
                        width,
                        font_id: *font_id,
                        font_size: *font_size,
                        color: *color,
                        underline: *underline,
                        link_target: link_target.clone(),
                        is_ws,
                    });
                }
            }
        }
        while word_pieces.last().is_some_and(|p| p.is_ws) {
            word_pieces.pop();
        }
        let ws_count = word_pieces.iter().filter(|p| p.is_ws).count();
        if ws_count > 0 {
            let content_w: f32 = word_pieces.iter().map(|p| p.width.get()).sum();
            let gap_extra = (avail_w.get() - content_w).max(0.0);
            #[allow(clippy::cast_precision_loss)]
            let per_space = gap_extra / ws_count as f32;
            let mut x = origin_x;
            for piece in word_pieces {
                if piece.is_ws {
                    x += Pt::new(piece.width.get() + per_space);
                    continue;
                }
                let shaped = fonts
                    .shape_text(piece.font_id, piece.font_size, &piece.text)
                    .unwrap_or_default();
                out.push(LayoutItem::Text(PositionedText {
                    x,
                    y,
                    baseline_offset: line.baseline_offset,
                    width: piece.width,
                    height: line.height,
                    text: piece.text,
                    font_id: piece.font_id,
                    font_size: piece.font_size,
                    color: piece.color,
                    underline: piece.underline,
                    shaped_glyphs: shaped,
                }));
                if piece.underline != UnderlineStyle::None {
                    let ul_y = y + line.baseline_offset + Pt::new(1.5);
                    out.push(LayoutItem::Line(PositionedLine {
                        x1: x,
                        y1: ul_y,
                        x2: x + piece.width,
                        y2: ul_y,
                        width: Pt::new(0.6),
                        color: piece.color,
                    }));
                }
                if let Some(target) = piece.link_target {
                    out.push(LayoutItem::Link(PositionedLink {
                        x,
                        y,
                        width: piece.width,
                        height: line.height,
                        target,
                    }));
                }
                x += piece.width;
            }
            return;
        }
    }

    let mut x = match alignment {
        Alignment::Left | Alignment::Justify => origin_x,
        Alignment::Center => origin_x + Pt::new(extra / 2.0),
        Alignment::Right => origin_x + Pt::new(extra),
    };

    for frag in &line.fragments {
        match frag {
            LineFragment::Text {
                text,
                width,
                font_id,
                font_size,
                color,
                underline,
                link_target,
            } => {
                let shaped = fonts
                    .shape_text(*font_id, *font_size, text)
                    .unwrap_or_default();
                out.push(LayoutItem::Text(PositionedText {
                    x,
                    y,
                    baseline_offset: line.baseline_offset,
                    width: *width,
                    height: line.height,
                    text: text.clone(),
                    font_id: *font_id,
                    font_size: *font_size,
                    color: *color,
                    underline: *underline,
                    shaped_glyphs: shaped,
                }));
                if *underline != UnderlineStyle::None {
                    let ul_y = y + line.baseline_offset + Pt::new(1.5);
                    out.push(LayoutItem::Line(PositionedLine {
                        x1: x,
                        y1: ul_y,
                        x2: x + *width,
                        y2: ul_y,
                        width: Pt::new(0.6),
                        color: *color,
                    }));
                }
                if let Some(target) = link_target {
                    out.push(LayoutItem::Link(PositionedLink {
                        x,
                        y,
                        width: *width,
                        height: line.height,
                        target: target.clone(),
                    }));
                }
                x += *width;
            }
            LineFragment::Image {
                resource_id,
                width,
                height,
            } => {
                out.push(LayoutItem::Image(PositionedImage {
                    x,
                    y,
                    width: *width,
                    height: *height,
                    resource_id: *resource_id,
                }));
                x += *width;
            }
        }
    }
}

fn emit_table_row(
    fonts: &FontRegistry,
    row: &LaidTableRow,
    origin_x: Pt,
    y: Pt,
    padding: Pt,
    out: &mut Vec<LayoutItem>,
) {
    for cell in &row.cells {
        let cell_x = origin_x + cell.x_offset;
        if let Some(fill) = cell.background {
            out.push(LayoutItem::Rect(PositionedRect {
                x: cell_x,
                y,
                width: cell.width,
                height: row.height,
                fill: Some(fill),
                stroke: None,
            }));
        }

        // Emit per-side borders as line segments so top/right/bottom/left can differ.
        if let Some(b) = cell.borders.top
            && b.width.is_positive()
        {
            out.push(LayoutItem::Line(PositionedLine {
                x1: cell_x,
                y1: y,
                x2: cell_x + cell.width,
                y2: y,
                width: b.width,
                color: b.color,
            }));
        }
        if let Some(b) = cell.borders.right
            && b.width.is_positive()
        {
            let rx = cell_x + cell.width;
            out.push(LayoutItem::Line(PositionedLine {
                x1: rx,
                y1: y,
                x2: rx,
                y2: y + row.height,
                width: b.width,
                color: b.color,
            }));
        }
        if let Some(b) = cell.borders.bottom
            && b.width.is_positive()
        {
            let by = y + row.height;
            out.push(LayoutItem::Line(PositionedLine {
                x1: cell_x,
                y1: by,
                x2: cell_x + cell.width,
                y2: by,
                width: b.width,
                color: b.color,
            }));
        }
        if let Some(b) = cell.borders.left
            && b.width.is_positive()
        {
            out.push(LayoutItem::Line(PositionedLine {
                x1: cell_x,
                y1: y,
                x2: cell_x,
                y2: y + row.height,
                width: b.width,
                color: b.color,
            }));
        }

        let inner_h = (row.height.get() - padding.get() * 2.0).max(0.0);
        let extra_v = (inner_h - cell.content_height.get()).max(0.0);
        let v_offset = match cell.vertical_alignment {
            VerticalAlignment::Top => 0.0,
            VerticalAlignment::Middle => extra_v / 2.0,
            VerticalAlignment::Bottom => extra_v,
        };

        let mut text_y = y + padding + Pt::new(v_offset);
        let text_x = cell_x + padding;
        let text_w = Pt::new((cell.width.get() - padding.get() * 2.0).max(8.0));
        let cell_line_count = cell.lines.len();
        for (l_idx, (line, align)) in cell.lines.iter().enumerate() {
            emit_line(
                fonts,
                line,
                text_x,
                text_y,
                text_w,
                *align,
                l_idx + 1 == cell_line_count,
                out,
            );
            text_y += line.height;
        }
    }
}

fn compute_table_columns(table: &Table) -> usize {
    const MAX_TABLE_COLUMNS: usize = 1_024;
    let from_widths = table.column_widths.len();
    let from_rows = table
        .rows
        .iter()
        .map(|r| {
            r.cells
                .iter()
                .map(|c| c.col_span.max(1) as usize)
                .fold(0usize, usize::saturating_add)
        })
        .max()
        .unwrap_or(0);
    from_widths.max(from_rows).min(MAX_TABLE_COLUMNS)
}

/// Splits a single oversized non-whitespace token into chunks that fit within `max_width`.
fn split_oversized_token<F>(token: &str, max_width: Pt, measure: F) -> Vec<&str>
where
    F: Fn(&str) -> Pt,
{
    if token.trim().is_empty() || measure(token).get() <= max_width.get() {
        return vec![token];
    }
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut last_fit = 0usize;
    for (idx, ch) in token.char_indices() {
        let next_end = idx + ch.len_utf8();
        if measure(&token[start..next_end]).get() <= max_width.get() || last_fit == start {
            last_fit = next_end;
        } else {
            parts.push(&token[start..last_fit]);
            start = last_fit;
            last_fit = next_end;
        }
    }
    if start < token.len() {
        parts.push(&token[start..]);
    }
    parts
}

fn resolve_column_widths(table: &Table, num_cols: usize, avail_w: Pt) -> Vec<Pt> {
    if table.column_widths.len() == num_cols {
        let sum: f32 = table.column_widths.iter().map(|w| w.get()).sum();
        if sum > avail_w.get() && sum > 0.0 {
            let scale = avail_w.get() / sum;
            return table
                .column_widths
                .iter()
                .map(|w| Pt::new(w.get() * scale))
                .collect();
        }
        return table.column_widths.clone();
    }
    #[allow(clippy::cast_precision_loss)]
    let equal = Pt::new(avail_w.get() / num_cols as f32);
    vec![equal; num_cols]
}

/// Splits text into alternating non-whitespace words and whitespace tokens.
fn split_preserving_whitespace(text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start = 0usize;
    let mut in_ws: Option<bool> = None;

    for (idx, ch) in text.char_indices() {
        let ws = ch.is_whitespace();
        match in_ws {
            None => {
                in_ws = Some(ws);
                start = idx;
            }
            Some(prev) if prev != ws => {
                tokens.push(&text[start..idx]);
                start = idx;
                in_ws = Some(ws);
            }
            _ => {}
        }
    }
    if start < text.len() {
        tokens.push(&text[start..]);
    }
    tokens
}

fn detect_heading_level(p: &Paragraph, stylesheet: &quildoc_ir::Stylesheet) -> Option<u8> {
    if let Some(id) = &p.style_id {
        let lower = id.as_str().to_ascii_lowercase();
        if lower == "title" || lower == "heading1" || lower == "heading 1" || lower == "h1" {
            return Some(1);
        }
        if lower == "heading2" || lower == "heading 2" || lower == "h2" {
            return Some(2);
        }
        if lower == "heading3" || lower == "heading 3" || lower == "h3" {
            return Some(3);
        }
        if lower == "heading4" || lower == "heading 4" || lower == "h4" {
            return Some(4);
        }
    }
    if p.inlines.len() == 1
        && let Inline::TextRun(run) = &p.inlines[0]
        && let Ok(resolved) = stylesheet.resolve_text_style(
            p.style_id.as_ref(),
            &p.style,
            run.style_id.as_ref(),
            &run.style,
        )
        && resolved.bold
    {
        let size = resolved.font_size.get();
        if size >= 20.0 {
            return Some(1);
        }
        if size >= 15.0 {
            return Some(2);
        }
        if size >= 13.0 {
            return Some(3);
        }
    }
    None
}

/// Resolves display `(width, height)` for an image, preserving the intrinsic aspect ratio
/// whenever only one dimension is specified.
fn resolve_image_dimensions(
    doc: &Document,
    resource_id: ResourceId,
    width: Option<Pt>,
    height: Option<Pt>,
    default_w: f32,
    default_h: f32,
) -> (Pt, Pt) {
    match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => {
            if let Some((iw, ih)) = probe_intrinsic_size(doc, resource_id)
                && iw > 0.0
                && ih > 0.0
            {
                (w, Pt::new(w.get() * (ih / iw)))
            } else {
                (w, Pt::new(default_h))
            }
        }
        (None, Some(h)) => {
            if let Some((iw, ih)) = probe_intrinsic_size(doc, resource_id)
                && iw > 0.0
                && ih > 0.0
            {
                (Pt::new(h.get() * (iw / ih)), h)
            } else {
                (Pt::new(default_w), h)
            }
        }
        (None, None) => {
            if let Some((iw, ih)) = probe_intrinsic_size(doc, resource_id)
                && iw > 0.0
                && ih > 0.0
            {
                // Convert CSS px (96 DPI) to pt (72 DPI) when neither dimension is given.
                (Pt::new(iw * 0.75), Pt::new(ih * 0.75))
            } else {
                (Pt::new(default_w), Pt::new(default_h))
            }
        }
    }
}

fn probe_intrinsic_size(doc: &Document, resource_id: ResourceId) -> Option<(f32, f32)> {
    let res = doc.resources.get_image(resource_id)?;
    if let (Some(w), Some(h)) = (res.width_px, res.height_px)
        && w > 0
        && h > 0
    {
        #[allow(clippy::cast_precision_loss)]
        return Some((w as f32, h as f32));
    }
    let bytes = &res.bytes;
    match res.format {
        ImageFormat::Png => probe_png_dimensions(bytes),
        ImageFormat::Jpeg => probe_jpeg_dimensions(bytes),
        ImageFormat::WebP => probe_webp_dimensions(bytes),
        ImageFormat::Svg => probe_svg_dimensions(bytes),
    }
}

fn probe_png_dimensions(bytes: &[u8]) -> Option<(f32, f32)> {
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    #[allow(clippy::cast_precision_loss)]
    Some((w as f32, h as f32))
}

fn probe_jpeg_dimensions(bytes: &[u8]) -> Option<(f32, f32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i + 1 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            continue;
        }
        if i + 1 >= bytes.len() {
            break;
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[i], bytes[i + 1]]));
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        if matches!(marker, 0xC0..=0xC2) && seg_len >= 8 {
            let h = u32::from(u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]));
            let w = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
            #[allow(clippy::cast_precision_loss)]
            return Some((w as f32, h as f32));
        }
        i += seg_len;
    }
    None
}

fn probe_webp_dimensions(bytes: &[u8]) -> Option<(f32, f32)> {
    if bytes.len() < 30 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    match &bytes[12..16] {
        b"VP8 "
            if bytes.len() >= 30 && bytes[23] == 0x9D && bytes[24] == 0x01 && bytes[25] == 0x2A =>
        {
            let w = u32::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF);
            let h = u32::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF);
            #[allow(clippy::cast_precision_loss)]
            Some((w as f32, h as f32))
        }
        b"VP8L" if bytes.len() >= 25 && bytes[20] == 0x2F => {
            let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            let w = (bits & 0x3FFF) + 1;
            let h = ((bits >> 14) & 0x3FFF) + 1;
            #[allow(clippy::cast_precision_loss)]
            Some((w as f32, h as f32))
        }
        b"VP8X" if bytes.len() >= 30 => {
            let w = 1
                + (u32::from(bytes[24])
                    | (u32::from(bytes[25]) << 8)
                    | (u32::from(bytes[26]) << 16));
            let h = 1
                + (u32::from(bytes[27])
                    | (u32::from(bytes[28]) << 8)
                    | (u32::from(bytes[29]) << 16));
            #[allow(clippy::cast_precision_loss)]
            Some((w as f32, h as f32))
        }
        _ => None,
    }
}

fn probe_svg_dimensions(bytes: &[u8]) -> Option<(f32, f32)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let svg_pos = text.find("<svg")?;
    let tag_end = text[svg_pos..].find('>')?;
    let header = &text[svg_pos..svg_pos + tag_end];

    if let Some(vb) = extract_xml_attr(header, "viewBox") {
        let nums: Vec<f32> = vb
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f32>().ok())
            .collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            return Some((nums[2], nums[3]));
        }
    }
    let w = extract_xml_attr(header, "width").and_then(parse_svg_len)?;
    let h = extract_xml_attr(header, "height").and_then(parse_svg_len)?;
    (w > 0.0 && h > 0.0).then_some((w, h))
}

fn extract_xml_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=");
    let pos = tag.find(&needle)? + needle.len();
    let rest = tag[pos..].trim_start();
    let quote = rest.as_bytes().first().copied()?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let inner = &rest[1..];
    let end = inner.find(quote as char)?;
    Some(&inner[..end])
}

fn parse_svg_len(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    let num = trimmed.trim_end_matches("px").trim_end_matches("pt").trim();
    num.parse::<f32>().ok()
}
