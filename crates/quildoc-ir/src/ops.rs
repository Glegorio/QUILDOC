//! Document IR manipulation, traversal, text replacement, and structural validation.

use crate::error::CoreError;
use crate::ir::{Block, Document, Inline, Paragraph, Table, TextRun};
use crate::style::{StyleId, Stylesheet};
use crate::units::Pt;

impl Document {
    /// Replaces all non-overlapping occurrences of `pattern` with `replacement`
    /// across the entire document (body paragraphs, table cells, list items,
    /// hyperlinks, headers, and footers), returning the number of replacements made.
    ///
    /// # Multi-run behavior
    ///
    /// Matches are evaluated across consecutive [`TextRun`]s so placeholders
    /// split by word processors (for example `["{{CLI", "ENTE}}"]`) are still
    /// matched and replaced cleanly. When a match spans multiple runs, the
    /// replacement text inherits the style of the first run involved in the
    /// match, and any remaining prefix or suffix in the affected runs is
    /// preserved.
    ///
    /// If `pattern` is empty, no changes are made and `0` is returned.
    pub fn replace_text(&mut self, pattern: &str, replacement: &str) -> usize {
        if pattern.is_empty() {
            return 0;
        }
        let mut count = 0;
        for section in &mut self.sections {
            if let Some(header) = &mut section.header {
                count += replace_in_blocks(&mut header.blocks, pattern, replacement);
            }
            if let Some(footer) = &mut section.footer {
                count += replace_in_blocks(&mut footer.blocks, pattern, replacement);
            }
            count += replace_in_blocks(&mut section.blocks, pattern, replacement);
        }
        count
    }

    /// Replaces multiple `(pattern, replacement)` pairs in order across the entire
    /// document, returning the total number of replacements performed.
    pub fn replace_all<K, V>(&mut self, replacements: &[(K, V)]) -> usize
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut total = 0;
        for (pattern, replacement) in replacements {
            total += self.replace_text(pattern.as_ref(), replacement.as_ref());
        }
        total
    }

    /// Returns all top-level paragraphs across all sections in document order.
    pub fn paragraphs(&self) -> impl Iterator<Item = &Paragraph> {
        self.sections.iter().flat_map(|section| {
            section.blocks.iter().filter_map(|block| match block {
                Block::Paragraph(p) => Some(p),
                _ => None,
            })
        })
    }

    /// Returns all top-level tables across all sections in document order.
    pub fn tables(&self) -> impl Iterator<Item = &Table> {
        self.sections.iter().flat_map(|section| {
            section.blocks.iter().filter_map(|block| match block {
                Block::Table(t) => Some(t),
                _ => None,
            })
        })
    }

    /// Finds all paragraphs (including those nested inside tables and lists)
    /// that satisfy `predicate`.
    pub fn find_paragraphs<F>(&self, mut predicate: F) -> Vec<&Paragraph>
    where
        F: FnMut(&Paragraph) -> bool,
    {
        let mut matches = Vec::new();
        for section in &self.sections {
            collect_matching_paragraphs(&section.blocks, &mut predicate, &mut matches);
        }
        matches
    }

    /// Extracts plain text from all body paragraphs across all sections,
    /// joined by `\n`.
    pub fn plain_text(&self) -> String {
        let mut lines = Vec::new();
        for section in &self.sections {
            collect_plain_text(&section.blocks, &mut lines);
        }
        lines.join("\n")
    }

    /// Validates the structural integrity of the document, returning the first
    /// [`CoreError`] encountered, if any.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::StyleInheritanceCycle`] or [`CoreError::MissingStyle`]
    /// for broken stylesheet references, [`CoreError::MissingResource`] for
    /// dangling image IDs, [`CoreError::InvalidPageSetup`] for invalid page
    /// bounds/margins, [`CoreError::InvalidTableStructure`] for invalid cell
    /// spans (`0` or `> MAX_TABLE_SPAN`), or [`CoreError::InvalidDimension`]
    /// for non-finite or out-of-range measurements.
    pub fn validate(&self) -> Result<(), CoreError> {
        let mut errors = self.validate_all();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.remove(0))
        }
    }

    /// Validates the structural integrity of the document and returns all
    /// detected [`CoreError`]s.
    pub fn validate_all(&self) -> Vec<CoreError> {
        let mut errors = Vec::new();

        // 1. Validate stylesheet inheritance chains and cycles.
        for (style_id, _) in self.stylesheet.iter() {
            if let Err(err) = self
                .stylesheet
                .resolve_paragraph_style(Some(style_id), &crate::style::ParagraphStyle::new())
            {
                errors.push(err);
            }
        }

        // 1b. Validate optional watermark settings.
        if let Some(wm) = &self.watermark {
            if !wm.font_size.is_positive() {
                errors.push(CoreError::InvalidDimension {
                    location: "document.watermark".to_owned(),
                    reason: format!(
                        "watermark font_size must be positive (got {})",
                        wm.font_size
                    ),
                });
            }
            if !wm.opacity.is_finite() || !(0.0..=1.0).contains(&wm.opacity) {
                errors.push(CoreError::InvalidDimension {
                    location: "document.watermark".to_owned(),
                    reason: format!(
                        "watermark opacity must be in 0.0..=1.0 (got {})",
                        wm.opacity
                    ),
                });
            }
            if !wm.angle_deg.is_finite() {
                errors.push(CoreError::InvalidDimension {
                    location: "document.watermark".to_owned(),
                    reason: format!("watermark angle_deg must be finite (got {})", wm.angle_deg),
                });
            }
        }

        // 2. Validate sections, page setups, headers, footers, and blocks.
        for (sec_idx, section) in self.sections.iter().enumerate() {
            let ps = &section.page_setup;
            if !ps.width.is_positive() || !ps.height.is_positive() {
                errors.push(CoreError::InvalidPageSetup {
                    section_index: sec_idx,
                    reason: format!(
                        "page dimensions must be positive (got {} × {})",
                        ps.width, ps.height
                    ),
                });
            } else if !ps.margins.top.is_non_negative()
                || !ps.margins.right.is_non_negative()
                || !ps.margins.bottom.is_non_negative()
                || !ps.margins.left.is_non_negative()
            {
                errors.push(CoreError::InvalidPageSetup {
                    section_index: sec_idx,
                    reason: "margins must be finite and non-negative".to_owned(),
                });
            } else if !ps.content_width().is_positive() || !ps.content_height().is_positive() {
                errors.push(CoreError::InvalidPageSetup {
                    section_index: sec_idx,
                    reason: "margins leave non-positive printable area".to_owned(),
                });
            }

            if let Some(header) = &section.header {
                validate_blocks(
                    &header.blocks,
                    &self.stylesheet,
                    &self.resources,
                    &format!("section[{sec_idx}].header"),
                    &mut errors,
                );
            }
            if let Some(footer) = &section.footer {
                validate_blocks(
                    &footer.blocks,
                    &self.stylesheet,
                    &self.resources,
                    &format!("section[{sec_idx}].footer"),
                    &mut errors,
                );
            }
            validate_blocks(
                &section.blocks,
                &self.stylesheet,
                &self.resources,
                &format!("section[{sec_idx}]"),
                &mut errors,
            );
        }

        errors
    }
}

impl Paragraph {
    /// Returns the concatenated plain text of all runs and hyperlinks in this paragraph.
    /// [`Inline::LineBreak`] is represented as `\n`.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for inline in &self.inlines {
            match inline {
                Inline::TextRun(run) => out.push_str(&run.text),
                Inline::Link(link) => {
                    for run in &link.runs {
                        out.push_str(&run.text);
                    }
                }
                Inline::LineBreak(_) => out.push('\n'),
                Inline::Image(_) => {}
            }
        }
        out
    }

    /// Replaces all non-overlapping occurrences of `pattern` with `replacement`
    /// in this paragraph, including matches spanning consecutive [`TextRun`]s.
    pub fn replace_text(&mut self, pattern: &str, replacement: &str) -> usize {
        if pattern.is_empty() {
            return 0;
        }
        let mut total = 0;

        // First, replace inside hyperlink runs independently.
        for inline in &mut self.inlines {
            if let Inline::Link(link) = inline {
                total += replace_across_runs(&mut link.runs, pattern, replacement);
            }
        }

        // Next, group contiguous Inline::TextRun slices and replace across each segment.
        let mut rebuilt: Vec<Inline> = Vec::with_capacity(self.inlines.len());
        let mut run_segment: Vec<TextRun> = Vec::new();

        for inline in std::mem::take(&mut self.inlines) {
            match inline {
                Inline::TextRun(run) => run_segment.push(run),
                other => {
                    if !run_segment.is_empty() {
                        total += replace_across_runs(&mut run_segment, pattern, replacement);
                        rebuilt.extend(run_segment.drain(..).map(Inline::TextRun));
                    }
                    rebuilt.push(other);
                }
            }
        }

        if !run_segment.is_empty() {
            total += replace_across_runs(&mut run_segment, pattern, replacement);
            rebuilt.extend(run_segment.drain(..).map(Inline::TextRun));
        }

        self.inlines = rebuilt;
        total
    }
}

fn replace_in_blocks(blocks: &mut [Block], pattern: &str, replacement: &str) -> usize {
    let mut count = 0;
    for block in blocks {
        match block {
            Block::Paragraph(p) => count += p.replace_text(pattern, replacement),
            Block::Table(table) => {
                for row in &mut table.rows {
                    for cell in &mut row.cells {
                        count += replace_in_blocks(&mut cell.blocks, pattern, replacement);
                    }
                }
            }
            Block::List(list) => {
                for item in &mut list.items {
                    count += replace_in_blocks(&mut item.blocks, pattern, replacement);
                }
            }
            Block::Image(_) | Block::TableOfContents(_) | Block::PageBreak => {}
        }
    }
    count
}

/// Replaces all non-overlapping occurrences of `pattern` across a contiguous
/// slice of [`TextRun`]s, preserving styling of the first run in each match.
fn replace_across_runs(runs: &mut Vec<TextRun>, pattern: &str, replacement: &str) -> usize {
    if runs.is_empty() || pattern.is_empty() {
        return 0;
    }

    let mut combined = String::new();
    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(runs.len());
    for run in runs.iter() {
        let start = combined.len();
        combined.push_str(&run.text);
        spans.push((start, combined.len()));
    }

    let match_ranges: Vec<(usize, usize)> = combined
        .match_indices(pattern)
        .map(|(start, matched)| (start, start + matched.len()))
        .collect();

    if match_ranges.is_empty() {
        return 0;
    }

    let mut new_runs: Vec<TextRun> = Vec::with_capacity(runs.len());
    let mut cursor = 0usize;

    for &(m_start, m_end) in &match_ranges {
        // Emit untouched slices before this match.
        emit_slice(runs, &spans, cursor, m_start, &mut new_runs);

        // Determine the style of the first run overlapping m_start.
        if let Some(first_idx) = find_run_at(&spans, m_start) {
            let replaced_run = TextRun {
                text: replacement.to_owned(),
                style_id: runs[first_idx].style_id.clone(),
                style: runs[first_idx].style.clone(),
            };
            // Merge with the previous emitted run if it has identical styling.
            if let Some(last) = new_runs.last_mut()
                && last.style_id == replaced_run.style_id
                && last.style == replaced_run.style
            {
                last.text.push_str(&replaced_run.text);
            } else if !replaced_run.text.is_empty() {
                new_runs.push(replaced_run);
            }
        }

        cursor = m_end;
    }

    // Emit any remaining text after the last match.
    emit_slice(runs, &spans, cursor, combined.len(), &mut new_runs);

    *runs = new_runs;
    match_ranges.len()
}

fn find_run_at(spans: &[(usize, usize)], byte_offset: usize) -> Option<usize> {
    spans
        .iter()
        .position(|&(start, end)| byte_offset >= start && byte_offset < end)
}

fn emit_slice(
    runs: &[TextRun],
    spans: &[(usize, usize)],
    from: usize,
    to: usize,
    out: &mut Vec<TextRun>,
) {
    if from >= to {
        return;
    }
    for (run, &(r_start, r_end)) in runs.iter().zip(spans.iter()) {
        if r_end <= from {
            continue;
        }
        if r_start >= to {
            break;
        }
        let local_start = from.saturating_sub(r_start);
        let local_end = (to.min(r_end)).saturating_sub(r_start);
        if local_start < local_end {
            let slice = &run.text[local_start..local_end];
            if let Some(last) = out.last_mut()
                && last.style_id == run.style_id
                && last.style == run.style
            {
                last.text.push_str(slice);
            } else {
                out.push(TextRun {
                    text: slice.to_owned(),
                    style_id: run.style_id.clone(),
                    style: run.style.clone(),
                });
            }
        }
    }
}

fn collect_matching_paragraphs<'a, F>(
    blocks: &'a [Block],
    predicate: &mut F,
    out: &mut Vec<&'a Paragraph>,
) where
    F: FnMut(&Paragraph) -> bool,
{
    for block in blocks {
        match block {
            Block::Paragraph(p) => {
                if predicate(p) {
                    out.push(p);
                }
            }
            Block::Table(table) => {
                for row in &table.rows {
                    for cell in &row.cells {
                        collect_matching_paragraphs(&cell.blocks, predicate, out);
                    }
                }
            }
            Block::List(list) => {
                for item in &list.items {
                    collect_matching_paragraphs(&item.blocks, predicate, out);
                }
            }
            Block::Image(_) | Block::TableOfContents(_) | Block::PageBreak => {}
        }
    }
}

fn collect_plain_text(blocks: &[Block], out: &mut Vec<String>) {
    for block in blocks {
        match block {
            Block::Paragraph(p) => out.push(p.plain_text()),
            Block::Table(table) => {
                for row in &table.rows {
                    for cell in &row.cells {
                        collect_plain_text(&cell.blocks, out);
                    }
                }
            }
            Block::List(list) => {
                for item in &list.items {
                    collect_plain_text(&item.blocks, out);
                }
            }
            Block::Image(_) | Block::TableOfContents(_) | Block::PageBreak => {}
        }
    }
}

/// Maximum allowed `col_span` or `row_span` on a table cell to prevent
/// excessive memory allocation during layout (SEC-001).
pub const MAX_TABLE_SPAN: u32 = 1_024;

fn validate_optional_style(
    style_id: Option<&StyleId>,
    stylesheet: &Stylesheet,
    location: &str,
    errors: &mut Vec<CoreError>,
) {
    if let Some(id) = style_id
        && !stylesheet.contains(id)
    {
        errors.push(CoreError::MissingStyle {
            style_id: id.clone(),
            location: location.to_owned(),
        });
    }
}

fn validate_optional_positive(
    dim: Option<Pt>,
    name: &str,
    location: &str,
    errors: &mut Vec<CoreError>,
) {
    if let Some(val) = dim
        && !val.is_positive()
    {
        errors.push(CoreError::InvalidDimension {
            location: location.to_owned(),
            reason: format!("{name} must be finite and positive (got {val})"),
        });
    }
}

fn validate_optional_non_negative(
    dim: Option<Pt>,
    name: &str,
    location: &str,
    errors: &mut Vec<CoreError>,
) {
    if let Some(val) = dim
        && !val.is_non_negative()
    {
        errors.push(CoreError::InvalidDimension {
            location: location.to_owned(),
            reason: format!("{name} must be finite and non-negative (got {val})"),
        });
    }
}

fn validate_optional_finite(
    dim: Option<Pt>,
    name: &str,
    location: &str,
    errors: &mut Vec<CoreError>,
) {
    if let Some(val) = dim
        && !val.is_finite()
    {
        errors.push(CoreError::InvalidDimension {
            location: location.to_owned(),
            reason: format!("{name} must be finite (got {val})"),
        });
    }
}

fn validate_borders(borders: &crate::style::Borders, location: &str, errors: &mut Vec<CoreError>) {
    for (side, border) in [
        ("top", borders.top),
        ("right", borders.right),
        ("bottom", borders.bottom),
        ("left", borders.left),
    ] {
        if let Some(b) = border
            && !b.width.is_non_negative()
        {
            errors.push(CoreError::InvalidDimension {
                location: format!("{location}.border.{side}"),
                reason: format!(
                    "border width must be finite and non-negative (got {})",
                    b.width
                ),
            });
        }
    }
}

#[allow(clippy::too_many_lines)]
fn validate_blocks(
    blocks: &[Block],
    stylesheet: &Stylesheet,
    resources: &crate::resource::Resources,
    prefix: &str,
    errors: &mut Vec<CoreError>,
) {
    for (idx, block) in blocks.iter().enumerate() {
        let loc = format!("{prefix}.block[{idx}]");
        match block {
            Block::Paragraph(p) => {
                validate_optional_style(p.style_id.as_ref(), stylesheet, &loc, errors);
                validate_optional_non_negative(p.style.space_before, "space_before", &loc, errors);
                validate_optional_non_negative(p.style.space_after, "space_after", &loc, errors);
                validate_optional_finite(p.style.indent_left, "indent_left", &loc, errors);
                validate_optional_finite(p.style.indent_right, "indent_right", &loc, errors);
                validate_optional_finite(
                    p.style.indent_first_line,
                    "indent_first_line",
                    &loc,
                    errors,
                );
                if let Some(lh) = p.style.line_height
                    && (!lh.is_finite() || lh <= 0.0)
                {
                    errors.push(CoreError::InvalidDimension {
                        location: loc.clone(),
                        reason: format!("line_height must be finite and positive (got {lh})"),
                    });
                }
                validate_optional_positive(p.style.text.font_size, "font_size", &loc, errors);
                validate_optional_finite(
                    p.style.text.letter_spacing,
                    "letter_spacing",
                    &loc,
                    errors,
                );
                for (in_idx, inline) in p.inlines.iter().enumerate() {
                    let in_loc = format!("{loc}.inline[{in_idx}]");
                    match inline {
                        Inline::TextRun(run) => {
                            validate_optional_style(
                                run.style_id.as_ref(),
                                stylesheet,
                                &in_loc,
                                errors,
                            );
                            validate_optional_positive(
                                run.style.font_size,
                                "font_size",
                                &in_loc,
                                errors,
                            );
                        }
                        Inline::Link(link) => {
                            for (r_idx, run) in link.runs.iter().enumerate() {
                                let r_loc = format!("{in_loc}.run[{r_idx}]");
                                validate_optional_style(
                                    run.style_id.as_ref(),
                                    stylesheet,
                                    &r_loc,
                                    errors,
                                );
                            }
                        }
                        Inline::Image(img) => {
                            if !resources.contains_image(img.resource_id) {
                                errors.push(CoreError::MissingResource {
                                    resource_id: img.resource_id,
                                    location: in_loc.clone(),
                                });
                            }
                            validate_optional_positive(img.width, "width", &in_loc, errors);
                            validate_optional_positive(img.height, "height", &in_loc, errors);
                        }
                        Inline::LineBreak(_) => {}
                    }
                }
            }
            Block::Table(table) => {
                validate_optional_style(table.style_id.as_ref(), stylesheet, &loc, errors);
                validate_borders(&table.style.borders, &loc, errors);
                validate_optional_non_negative(
                    table.style.cell_padding,
                    "cell_padding",
                    &loc,
                    errors,
                );
                for (c_idx, &w) in table.column_widths.iter().enumerate() {
                    if !w.is_positive() {
                        errors.push(CoreError::InvalidDimension {
                            location: format!("{loc}.column[{c_idx}]"),
                            reason: format!("column width must be positive (got {w})"),
                        });
                    }
                }
                for (r_idx, row) in table.rows.iter().enumerate() {
                    for (c_idx, cell) in row.cells.iter().enumerate() {
                        let cell_loc = format!("{loc}.row[{r_idx}].cell[{c_idx}]");
                        if cell.col_span == 0
                            || cell.row_span == 0
                            || cell.col_span > MAX_TABLE_SPAN
                            || cell.row_span > MAX_TABLE_SPAN
                        {
                            errors.push(CoreError::InvalidTableStructure {
                                location: cell_loc.clone(),
                                reason: format!(
                                    "col_span ({}) and row_span ({}) must be in 1..={MAX_TABLE_SPAN}",
                                    cell.col_span, cell.row_span
                                ),
                            });
                        }
                        if let Some(borders) = &cell.borders {
                            validate_borders(borders, &cell_loc, errors);
                        }
                        validate_optional_positive(cell.width, "cell.width", &cell_loc, errors);
                        validate_blocks(&cell.blocks, stylesheet, resources, &cell_loc, errors);
                    }
                }
            }
            Block::List(list) => {
                validate_optional_style(list.style_id.as_ref(), stylesheet, &loc, errors);
                for (i_idx, item) in list.items.iter().enumerate() {
                    let item_loc = format!("{loc}.item[{i_idx}]");
                    validate_blocks(&item.blocks, stylesheet, resources, &item_loc, errors);
                }
            }
            Block::Image(img) => {
                if !resources.contains_image(img.resource_id) {
                    errors.push(CoreError::MissingResource {
                        resource_id: img.resource_id,
                        location: loc.clone(),
                    });
                }
                validate_optional_positive(img.width, "width", &loc, errors);
                validate_optional_positive(img.height, "height", &loc, errors);
            }
            Block::TableOfContents(_) | Block::PageBreak => {}
        }
    }
}
