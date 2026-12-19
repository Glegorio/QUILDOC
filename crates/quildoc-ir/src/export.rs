//! Clean export of [`Document`] IR to GitHub Flavored Markdown (GFM) and
//! self-contained semantic HTML5.
//!
//! Zero external dependencies; ideal for web previews, email bodies, and
//! RAG/search indexing pipelines.

use std::fmt::Write as _;

use crate::ir::{
    Block, Document, Inline, Link, List, ListKind, Paragraph, Table, TableCell, TextRun,
};
use crate::resource::Resources;
use crate::style::{
    Alignment, Border, Borders, Color, Stylesheet, UnderlineStyle, VerticalAlignment,
};

/// Exports a [`Document`] to clean GitHub Flavored Markdown (GFM).
pub fn to_markdown(document: &Document) -> String {
    let mut out = String::new();
    let mut first_section = true;

    for section in &document.sections {
        if !first_section && !out.is_empty() {
            if !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str("---\n\n");
        }
        first_section = false;
        render_md_blocks(&section.blocks, &document.stylesheet, &mut out);
    }

    out.trim_end().to_owned()
}

/// Exports a [`Document`] to a complete, self-contained semantic HTML5 document
/// with embedded CSS and Base64-encoded raster images.
pub fn to_html(document: &Document) -> String {
    let lang = document.metadata.language.as_deref().unwrap_or("en");
    let title = document.metadata.title.as_deref().unwrap_or("Document");

    let mut out = String::with_capacity(1024);
    let _ = writeln!(out, "<!DOCTYPE html>");
    let _ = writeln!(out, r#"<html lang="{}">"#, escape_html(lang));
    out.push_str("<head>\n<meta charset=\"UTF-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n");
    let _ = writeln!(out, "<title>{}</title>", escape_html(title));
    if let Some(author) = &document.metadata.author {
        let _ = writeln!(
            out,
            r#"<meta name="author" content="{}">"#,
            escape_html(author)
        );
    }
    if let Some(subject) = &document.metadata.subject {
        let _ = writeln!(
            out,
            r#"<meta name="description" content="{}">"#,
            escape_html(subject)
        );
    }
    out.push_str(DEFAULT_HTML_STYLE);
    out.push_str("</head>\n<body>\n<main class=\"quildoc-document\">\n");
    out.push_str(&to_html_fragment(document));
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

/// Exports only the inner semantic HTML body content of a [`Document`]
/// (without `<!DOCTYPE>`, `<head>`, or `<body>` wrappers).
pub fn to_html_fragment(document: &Document) -> String {
    let mut out = String::new();
    for (idx, section) in document.sections.iter().enumerate() {
        if idx > 0 {
            out.push_str("<hr class=\"quildoc-section-break\">\n");
        }
        render_html_blocks(
            &section.blocks,
            &document.stylesheet,
            &document.resources,
            &mut out,
        );
    }
    out
}

impl Document {
    /// Exports this document to clean GitHub Flavored Markdown (GFM).
    pub fn to_markdown(&self) -> String {
        to_markdown(self)
    }

    /// Exports this document to a complete, self-contained HTML5 string.
    pub fn to_html(&self) -> String {
        to_html(self)
    }

    /// Exports only the inner HTML body fragment of this document.
    pub fn to_html_fragment(&self) -> String {
        to_html_fragment(self)
    }
}

const DEFAULT_HTML_STYLE: &str = r#"<style>
body { font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; line-height: 1.5; color: #1a1a1a; margin: 0; padding: 2rem; background: #ffffff; }
.quildoc-document { max-width: 820px; margin: 0 auto; }
h1, h2, h3, h4 { margin-top: 1.4em; margin-bottom: 0.5em; line-height: 1.25; }
p { margin: 0 0 0.75em 0; }
table { border-collapse: collapse; width: 100%; margin: 1em 0; }
th, td { border: 1px solid #d0d7de; padding: 6px 10px; text-align: left; }
th { background-color: #f0f2f5; font-weight: 600; }
img { max-width: 100%; height: auto; }
hr.quildoc-page-break, hr.quildoc-section-break { border: 0; border-top: 1px solid #d0d7de; margin: 1.5em 0; page-break-after: always; }
</style>
"#;

// ---------------------------------------------------------------------------
// Heading detection shared by Markdown and HTML exporters
// ---------------------------------------------------------------------------

fn detect_heading_level(p: &Paragraph, stylesheet: &Stylesheet) -> Option<u8> {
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

    // Heuristic for `Document::heading(...)`: single bold text run with large font size.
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

// ---------------------------------------------------------------------------
// Markdown (GFM) rendering
// ---------------------------------------------------------------------------

fn render_md_blocks(blocks: &[Block], stylesheet: &Stylesheet, out: &mut String) {
    for block in blocks {
        match block {
            Block::Paragraph(p) => {
                if let Some(level) = detect_heading_level(p, stylesheet) {
                    for _ in 0..level {
                        out.push('#');
                    }
                    out.push(' ');
                    out.push_str(p.plain_text().trim());
                    out.push_str("\n\n");
                } else {
                    let line = render_md_inlines(&p.inlines, p, stylesheet);
                    out.push_str(&line);
                    out.push_str("\n\n");
                }
            }
            Block::List(list) => {
                render_md_list(list, stylesheet, out);
                out.push('\n');
            }
            Block::Table(table) => {
                render_md_table(table, stylesheet, out);
                out.push('\n');
            }
            Block::Image(img) => {
                let alt = img.alt_text.as_deref().unwrap_or("image");
                let _ = writeln!(out, "![{}](resource:{})\n", escape_md(alt), img.resource_id);
            }
            Block::TableOfContents(toc) => {
                let _ = writeln!(out, "## {}\n", toc.title);
            }
            Block::PageBreak => {
                out.push_str("---\n\n");
            }
        }
    }
}

fn render_md_inlines(inlines: &[Inline], p: &Paragraph, stylesheet: &Stylesheet) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::TextRun(run) => {
                render_md_run(run, p, stylesheet, &mut out);
            }
            Inline::Link(link) => {
                let label: String = link.runs.iter().map(|r| r.text.as_str()).collect();
                let _ = write!(out, "[{}]({})", escape_md(&label), link.target);
            }
            Inline::Image(img) => {
                let alt = img.alt_text.as_deref().unwrap_or("image");
                let _ = write!(out, "![{}](resource:{})", escape_md(alt), img.resource_id);
            }
            Inline::LineBreak(_) => {
                out.push_str("  \n");
            }
        }
    }
    out
}

fn render_md_run(run: &TextRun, p: &Paragraph, stylesheet: &Stylesheet, out: &mut String) {
    if run.text.is_empty() {
        return;
    }
    let resolved = stylesheet
        .resolve_text_style(
            p.style_id.as_ref(),
            &p.style,
            run.style_id.as_ref(),
            &run.style,
        )
        .unwrap_or_default();

    let escaped = escape_md(&run.text);
    match (resolved.bold, resolved.italic) {
        (true, true) => {
            let _ = write!(out, "***{escaped}***");
        }
        (true, false) => {
            let _ = write!(out, "**{escaped}**");
        }
        (false, true) => {
            let _ = write!(out, "*{escaped}*");
        }
        (false, false) => {
            out.push_str(&escaped);
        }
    }
}

fn render_md_list(list: &List, stylesheet: &Stylesheet, out: &mut String) {
    let mut counters: [usize; 16] = [0; 16];
    for item in &list.items {
        let lvl = usize::from(item.level).min(15);
        for c in &mut counters[lvl + 1..] {
            *c = 0;
        }
        counters[lvl] += 1;

        for _ in 0..lvl {
            out.push_str("  ");
        }
        match list.kind {
            ListKind::Unordered => out.push_str("- "),
            ListKind::Ordered => {
                let _ = write!(out, "{}. ", counters[lvl]);
            }
        }

        let item_text = item
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Paragraph(p) => Some(render_md_inlines(&p.inlines, p, stylesheet)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(item_text.trim());
        out.push('\n');
    }
}

fn render_md_table(table: &Table, stylesheet: &Stylesheet, out: &mut String) {
    if table.rows.is_empty() {
        return;
    }

    let max_cols = table.rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
    if max_cols == 0 {
        return;
    }

    for (r_idx, row) in table.rows.iter().enumerate() {
        out.push('|');
        for c_idx in 0..max_cols {
            let text = row
                .cells
                .get(c_idx)
                .map(|cell| render_md_cell(cell, stylesheet))
                .unwrap_or_default();
            let _ = write!(out, " {text} |");
        }
        out.push('\n');

        if r_idx == 0 {
            out.push('|');
            for _ in 0..max_cols {
                out.push_str(" --- |");
            }
            out.push('\n');
        }
    }
}

fn render_md_cell(cell: &TableCell, stylesheet: &Stylesheet) -> String {
    let parts: Vec<String> = cell
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Paragraph(p) => Some(render_md_inlines(&p.inlines, p, stylesheet)),
            _ => None,
        })
        .collect();
    parts
        .join("<br>")
        .replace('|', "\\|")
        .replace('\n', "<br>")
        .trim()
        .to_owned()
}

fn escape_md(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' | '`' | '*' | '_' | '[' | ']' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Semantic HTML5 rendering
// ---------------------------------------------------------------------------

fn render_html_blocks(
    blocks: &[Block],
    stylesheet: &Stylesheet,
    resources: &Resources,
    out: &mut String,
) {
    for block in blocks {
        match block {
            Block::Paragraph(p) => render_html_paragraph(p, stylesheet, resources, out),
            Block::List(list) => render_html_list(list, stylesheet, resources, out),
            Block::Table(table) => render_html_table(table, stylesheet, resources, out),
            Block::Image(img) => {
                let align_style = match img.alignment {
                    Some(Alignment::Center) => " style=\"text-align:center\"",
                    Some(Alignment::Right) => " style=\"text-align:right\"",
                    _ => "",
                };
                let _ = write!(out, "<figure{align_style}>");
                render_html_image_tag(
                    img.resource_id,
                    img.width.map(crate::Pt::get),
                    img.height.map(crate::Pt::get),
                    img.alt_text.as_deref(),
                    resources,
                    out,
                );
                out.push_str("</figure>\n");
            }
            Block::TableOfContents(toc) => {
                let _ = writeln!(
                    out,
                    "<nav class=\"quildoc-toc\"><h2>{}</h2></nav>",
                    escape_html(&toc.title)
                );
            }
            Block::PageBreak => {
                out.push_str("<hr class=\"quildoc-page-break\">\n");
            }
        }
    }
}

fn render_html_paragraph(
    p: &Paragraph,
    stylesheet: &Stylesheet,
    resources: &Resources,
    out: &mut String,
) {
    let align_attr = p.style.alignment.map_or("", |a| match a {
        Alignment::Left => "",
        Alignment::Center => r#" style="text-align:center""#,
        Alignment::Right => r#" style="text-align:right""#,
        Alignment::Justify => r#" style="text-align:justify""#,
    });

    if let Some(level) = detect_heading_level(p, stylesheet) {
        let _ = write!(out, "<h{level}{align_attr}>");
        out.push_str(&escape_html(&p.plain_text()));
        let _ = writeln!(out, "</h{level}>");
        return;
    }

    let _ = write!(out, "<p{align_attr}>");
    render_html_inlines(&p.inlines, p, stylesheet, resources, out);
    out.push_str("</p>\n");
}

fn render_html_inlines(
    inlines: &[Inline],
    p: &Paragraph,
    stylesheet: &Stylesheet,
    resources: &Resources,
    out: &mut String,
) {
    for inline in inlines {
        match inline {
            Inline::TextRun(run) => render_html_run(run, p, stylesheet, out),
            Inline::Link(link) => render_html_link(link, p, stylesheet, out),
            Inline::Image(img) => {
                render_html_image_tag(
                    img.resource_id,
                    img.width.map(crate::Pt::get),
                    img.height.map(crate::Pt::get),
                    img.alt_text.as_deref(),
                    resources,
                    out,
                );
            }
            Inline::LineBreak(_) => out.push_str("<br>"),
        }
    }
}

fn render_html_run(run: &TextRun, p: &Paragraph, stylesheet: &Stylesheet, out: &mut String) {
    if run.text.is_empty() {
        return;
    }
    let resolved = stylesheet
        .resolve_text_style(
            p.style_id.as_ref(),
            &p.style,
            run.style_id.as_ref(),
            &run.style,
        )
        .unwrap_or_default();

    let has_color = run.style.color.is_some();
    if has_color {
        let Color { r, g, b, .. } = resolved.color;
        let _ = write!(out, r#"<span style="color:#{r:02x}{g:02x}{b:02x}">"#);
    }
    if resolved.bold {
        out.push_str("<strong>");
    }
    if resolved.italic {
        out.push_str("<em>");
    }
    if resolved.underline != UnderlineStyle::None {
        out.push_str("<u>");
    }

    out.push_str(&escape_html(&run.text));

    if resolved.underline != UnderlineStyle::None {
        out.push_str("</u>");
    }
    if resolved.italic {
        out.push_str("</em>");
    }
    if resolved.bold {
        out.push_str("</strong>");
    }
    if has_color {
        out.push_str("</span>");
    }
}

fn render_html_link(link: &Link, p: &Paragraph, stylesheet: &Stylesheet, out: &mut String) {
    if is_safe_html_href(&link.target) {
        let _ = write!(out, r#"<a href="{}""#, escape_html(&link.target));
        if let Some(tip) = &link.tooltip {
            let _ = write!(out, r#" title="{}""#, escape_html(tip));
        }
        out.push('>');
        for run in &link.runs {
            render_html_run(run, p, stylesheet, out);
        }
        out.push_str("</a>");
    } else {
        for run in &link.runs {
            render_html_run(run, p, stylesheet, out);
        }
    }
}

fn render_html_image_tag(
    resource_id: crate::ResourceId,
    width_pt: Option<f32>,
    height_pt: Option<f32>,
    alt: Option<&str>,
    resources: &Resources,
    out: &mut String,
) {
    let alt_esc = escape_html(alt.unwrap_or(""));
    let Some(res) = resources.get_image(resource_id) else {
        let _ = write!(out, r#"<img alt="{alt_esc}">"#);
        return;
    };
    let b64 = encode_base64(&res.bytes);
    let mime = res.format.mime_type();
    let _ = write!(
        out,
        r#"<img src="data:{mime};base64,{b64}" alt="{alt_esc}""#
    );
    if width_pt.is_some() || height_pt.is_some() {
        out.push_str(r#" style=""#);
        if let Some(w) = width_pt {
            let _ = write!(out, "width:{w:.1}pt;");
        }
        if let Some(h) = height_pt {
            let _ = write!(out, "height:{h:.1}pt;");
        }
        out.push('"');
    }
    out.push('>');
}

fn render_html_list(list: &List, stylesheet: &Stylesheet, resources: &Resources, out: &mut String) {
    let tag = match list.kind {
        ListKind::Unordered => "ul",
        ListKind::Ordered => "ol",
    };
    let _ = writeln!(out, "<{tag}>");
    for item in &list.items {
        out.push_str("<li>");
        if item.blocks.len() == 1
            && let Block::Paragraph(p) = &item.blocks[0]
        {
            render_html_inlines(&p.inlines, p, stylesheet, resources, out);
        } else {
            render_html_blocks(&item.blocks, stylesheet, resources, out);
        }
        out.push_str("</li>\n");
    }
    let _ = writeln!(out, "</{tag}>");
}

fn render_html_table(
    table: &Table,
    stylesheet: &Stylesheet,
    resources: &Resources,
    out: &mut String,
) {
    out.push_str("<table>\n");

    let has_header = table.rows.iter().any(|r| r.is_header);
    let mut in_thead = false;
    let mut in_tbody = false;
    let mut body_row_idx = 0usize;

    for row in &table.rows {
        if row.is_header {
            if !in_thead {
                out.push_str("<thead>\n");
                in_thead = true;
            }
        } else {
            if in_thead {
                out.push_str("</thead>\n");
                in_thead = false;
            }
            if !in_tbody {
                out.push_str("<tbody>\n");
                in_tbody = true;
            }
        }

        let is_striped = !row.is_header && body_row_idx % 2 == 1;
        if !row.is_header {
            body_row_idx += 1;
        }

        out.push_str("<tr>");
        let cell_tag = if row.is_header { "th" } else { "td" };

        for cell in &row.cells {
            let _ = write!(out, "<{cell_tag}");
            if cell.col_span > 1 {
                let _ = write!(out, r#" colspan="{}""#, cell.col_span);
            }
            if cell.row_span > 1 {
                let _ = write!(out, r#" rowspan="{}""#, cell.row_span);
            }

            let style_css = build_cell_css(cell, table, row.is_header, is_striped);
            if !style_css.is_empty() {
                let _ = write!(out, r#" style="{style_css}""#);
            }
            out.push('>');

            if cell.blocks.len() == 1
                && let Block::Paragraph(p) = &cell.blocks[0]
            {
                render_html_inlines(&p.inlines, p, stylesheet, resources, out);
            } else {
                render_html_blocks(&cell.blocks, stylesheet, resources, out);
            }
            let _ = write!(out, "</{cell_tag}>");
        }
        out.push_str("</tr>\n");
    }

    if in_thead {
        out.push_str("</thead>\n");
    }
    if in_tbody {
        out.push_str("</tbody>\n");
    } else if !has_header && table.rows.is_empty() {
        // Empty table.
    }
    out.push_str("</table>\n");
}

fn build_cell_css(cell: &TableCell, table: &Table, is_header: bool, is_striped: bool) -> String {
    let mut css = String::new();
    let effective_bg = cell.background.or(if is_header {
        table.style.header_background
    } else if is_striped {
        table.style.stripe_color
    } else {
        None
    });
    if let Some(Color { r, g, b, .. }) = effective_bg {
        let _ = write!(css, "background-color:#{r:02x}{g:02x}{b:02x};");
    }
    if let Some(va) = cell.vertical_alignment {
        let val = match va {
            VerticalAlignment::Top => "top",
            VerticalAlignment::Middle => "middle",
            VerticalAlignment::Bottom => "bottom",
        };
        let _ = write!(css, "vertical-align:{val};");
    }
    let borders: Option<&Borders> = cell
        .borders
        .as_ref()
        .or_else(|| (!table.style.borders.is_empty()).then_some(&table.style.borders));
    if let Some(b) = borders {
        append_css_border("border-top", b.top, &mut css);
        append_css_border("border-right", b.right, &mut css);
        append_css_border("border-bottom", b.bottom, &mut css);
        append_css_border("border-left", b.left, &mut css);
    }
    css
}

fn append_css_border(prop: &str, border: Option<Border>, css: &mut String) {
    match border {
        Some(b) if b.width.get() > 0.0 => {
            let Color { r, g, b: bl, .. } = b.color;
            let _ = write!(
                css,
                "{prop}:{:.2}pt solid #{r:02x}{g:02x}{bl:02x};",
                b.width.get()
            );
        }
        _ => {
            let _ = write!(css, "{prop}:none;");
        }
    }
}

fn is_safe_html_href(uri: &str) -> bool {
    let trimmed = uri.trim();
    if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with('#')
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Minimal RFC 4648 Base64 encoder (zero dependencies) for self-contained HTML images.
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
