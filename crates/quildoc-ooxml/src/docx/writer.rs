//! `WordprocessingML` (`.docx`) writer serializing `quildoc_ir::Document` into valid OOXML.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Cursor, Seek, Write};

use quick_xml::escape::escape;
use quildoc_ir::{
    Alignment, Block, Border, Borders, Color, Diagnostics, Document, DocumentWriter, HeaderFooter,
    ImageFormat, Inline, ListKind, Orientation, PageSetup, Paragraph, ParagraphStyle, ResourceId,
    Section, Stylesheet, Table, TextRun, TextStyle, UnderlineStyle, VerticalAlignment,
};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::error::OoxmlError;

/// Writer for Office Open XML `WordprocessingML` (`.docx`) documents.
pub struct DocxWriter;

impl DocumentWriter for DocxWriter {
    type Error = OoxmlError;

    /// Serializes a [`Document`] into a sequential [`Write`] sink.
    ///
    /// Because ZIP creation requires seeking to write the central directory,
    /// this buffers the generated archive in memory and writes it to `writer`.
    /// Prefer [`DocxWriter::write_seek`] when writing directly to a seekable
    /// destination such as `std::fs::File`.
    fn write<W: Write>(document: &Document, mut writer: W) -> Result<Diagnostics, Self::Error> {
        let (bytes, diagnostics) = Self::write_to_bytes(document)?;
        writer.write_all(&bytes)?;
        Ok(diagnostics)
    }
}

impl DocxWriter {
    /// Serializes a [`Document`] and saves it directly to a `.docx` file path.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Core`] if `document` fails validation, or
    /// [`OoxmlError::Io`] / [`OoxmlError::Zip`] if creating or writing the file fails.
    pub fn save(
        document: &Document,
        path: impl AsRef<std::path::Path>,
    ) -> Result<Diagnostics, OoxmlError> {
        let file = std::fs::File::create(path)?;
        Self::write_seek(document, file)
    }

    /// Serializes a [`Document`] directly into an in-memory `.docx` byte vector.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Core`] if `document` fails validation, or
    /// [`OoxmlError::Zip`] if ZIP archive generation fails.
    pub fn write_to_bytes(document: &Document) -> Result<(Vec<u8>, Diagnostics), OoxmlError> {
        let mut cursor = Cursor::new(Vec::new());
        let diagnostics = Self::write_seek(document, &mut cursor)?;
        Ok((cursor.into_inner(), diagnostics))
    }

    /// Serializes a [`Document`] into a seekable writer (`Write + Seek`).
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Core`] if `document` fails validation, or
    /// [`OoxmlError::Zip`] / [`OoxmlError::Io`] if writing to `writer` fails.
    #[allow(clippy::too_many_lines)]
    pub fn write_seek<W: Write + Seek>(
        document: &Document,
        writer: W,
    ) -> Result<Diagnostics, OoxmlError> {
        // Validate structural integrity before writing.
        document.validate()?;

        let diagnostics = Diagnostics::new();
        let mut zip = ZipWriter::new(writer);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        let mut doc_rels = RelsBuilder::new();
        let mut media_parts: BTreeMap<ResourceId, (String, ImageFormat)> = BTreeMap::new();

        // Register styles and numbering relationships.
        let has_styles = !document.stylesheet.is_empty();
        if has_styles {
            doc_rels.add(
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles",
                "styles.xml",
                false,
            );
        }

        let has_lists = document_has_lists(document);
        if has_lists {
            doc_rels.add(
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering",
                "numbering.xml",
                false,
            );
        }

        // Write headers and footers from the first section (if any).
        let primary_section = document.sections.first();
        let mut header_rel_id = None;
        let mut footer_rel_id = None;
        let mut has_header = false;
        let mut has_footer = false;

        if let Some(section) = primary_section {
            if let Some(header) = &section.header {
                let mut hdr_rels = RelsBuilder::new();
                let hdr_xml = render_header_footer(
                    "w:hdr",
                    header,
                    document,
                    &mut hdr_rels,
                    &mut media_parts,
                );
                write_zip_entry(&mut zip, options, "word/header1.xml", hdr_xml.as_bytes())?;
                if !hdr_rels.is_empty() {
                    write_zip_entry(
                        &mut zip,
                        options,
                        "word/_rels/header1.xml.rels",
                        hdr_rels.finish().as_bytes(),
                    )?;
                }
                header_rel_id = Some(doc_rels.add(
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header",
                    "header1.xml",
                    false,
                ));
                has_header = true;
            }

            if let Some(footer) = &section.footer {
                let mut ftr_rels = RelsBuilder::new();
                let ftr_xml = render_header_footer(
                    "w:ftr",
                    footer,
                    document,
                    &mut ftr_rels,
                    &mut media_parts,
                );
                write_zip_entry(&mut zip, options, "word/footer1.xml", ftr_xml.as_bytes())?;
                if !ftr_rels.is_empty() {
                    write_zip_entry(
                        &mut zip,
                        options,
                        "word/_rels/footer1.xml.rels",
                        ftr_rels.finish().as_bytes(),
                    )?;
                }
                footer_rel_id = Some(doc_rels.add(
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer",
                    "footer1.xml",
                    false,
                ));
                has_footer = true;
            }
        }

        // Render word/document.xml.
        let document_xml = render_document_xml(
            document,
            &mut doc_rels,
            &mut media_parts,
            header_rel_id.as_deref(),
            footer_rel_id.as_deref(),
        );

        // Write core OOXML parts.
        let content_types =
            render_content_types(has_styles, has_lists, has_header, has_footer, &media_parts);
        write_zip_entry(
            &mut zip,
            options,
            "[Content_Types].xml",
            content_types.as_bytes(),
        )?;

        let mut root_rels = RelsBuilder::new();
        root_rels.add(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
            "word/document.xml",
            false,
        );
        root_rels.add(
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
            "docProps/core.xml",
            false,
        );
        write_zip_entry(
            &mut zip,
            options,
            "_rels/.rels",
            root_rels.finish().as_bytes(),
        )?;

        let core_xml = render_core_properties(document);
        write_zip_entry(&mut zip, options, "docProps/core.xml", core_xml.as_bytes())?;

        if has_styles {
            let styles_xml = render_styles_xml(&document.stylesheet);
            write_zip_entry(&mut zip, options, "word/styles.xml", styles_xml.as_bytes())?;
        }

        if has_lists {
            write_zip_entry(
                &mut zip,
                options,
                "word/numbering.xml",
                DEFAULT_NUMBERING_XML.as_bytes(),
            )?;
        }

        write_zip_entry(
            &mut zip,
            options,
            "word/document.xml",
            document_xml.as_bytes(),
        )?;

        if !doc_rels.is_empty() {
            write_zip_entry(
                &mut zip,
                options,
                "word/_rels/document.xml.rels",
                doc_rels.finish().as_bytes(),
            )?;
        }

        // Write all referenced raster images.
        for (&res_id, (rel_target, _)) in &media_parts {
            if let Some(img) = document.resources.get_image(res_id) {
                let zip_path = format!("word/{rel_target}");
                write_zip_entry(&mut zip, options, &zip_path, &img.bytes)?;
            }
        }

        zip.finish()?;
        Ok(diagnostics)
    }
}

fn write_zip_entry<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    options: SimpleFileOptions,
    path: &str,
    data: &[u8],
) -> Result<(), OoxmlError> {
    zip.start_file(path, options)?;
    zip.write_all(data)?;
    Ok(())
}

struct RelsBuilder {
    next_id: usize,
    entries: Vec<(String, String, String, bool)>,
}

impl RelsBuilder {
    const fn new() -> Self {
        Self {
            next_id: 1,
            entries: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn add(&mut self, rel_type: &str, target: &str, is_external: bool) -> String {
        let id = format!("rId{}", self.next_id);
        self.next_id += 1;
        self.entries.push((
            id.clone(),
            rel_type.to_owned(),
            target.to_owned(),
            is_external,
        ));
        id
    }

    fn finish(&self) -> String {
        let mut out = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        );
        for (id, rel_type, target, is_external) in &self.entries {
            out.push_str(r#"<Relationship Id=""#);
            out.push_str(&escape(id));
            out.push_str(r#"" Type=""#);
            out.push_str(&escape(rel_type));
            out.push_str(r#"" Target=""#);
            out.push_str(&escape(target));
            out.push('"');
            if *is_external {
                out.push_str(r#" TargetMode="External""#);
            }
            out.push_str("/>");
        }
        out.push_str("</Relationships>");
        out
    }
}

fn document_has_lists(doc: &Document) -> bool {
    doc.sections.iter().any(|s| blocks_have_lists(&s.blocks))
}

fn blocks_have_lists(blocks: &[Block]) -> bool {
    blocks.iter().any(|b| match b {
        Block::List(_) => true,
        Block::Table(t) => t
            .rows
            .iter()
            .any(|r| r.cells.iter().any(|c| blocks_have_lists(&c.blocks))),
        _ => false,
    })
}

#[allow(clippy::fn_params_excessive_bools)]
fn render_content_types(
    has_styles: bool,
    has_lists: bool,
    has_header: bool,
    has_footer: bool,
    media_parts: &BTreeMap<ResourceId, (String, ImageFormat)>,
) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
    );
    out.push_str(r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#);
    out.push_str(r#"<Default Extension="xml" ContentType="application/xml"/>"#);
    if media_parts
        .values()
        .any(|(_, fmt)| *fmt == ImageFormat::Png)
    {
        out.push_str(r#"<Default Extension="png" ContentType="image/png"/>"#);
    }
    if media_parts
        .values()
        .any(|(_, fmt)| *fmt == ImageFormat::Jpeg)
    {
        out.push_str(r#"<Default Extension="jpeg" ContentType="image/jpeg"/>"#);
    }
    if media_parts
        .values()
        .any(|(_, fmt)| *fmt == ImageFormat::WebP)
    {
        out.push_str(r#"<Default Extension="webp" ContentType="image/webp"/>"#);
    }
    if media_parts
        .values()
        .any(|(_, fmt)| *fmt == ImageFormat::Svg)
    {
        out.push_str(r#"<Default Extension="svg" ContentType="image/svg+xml"/>"#);
    }
    out.push_str(r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#);
    out.push_str(r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#);
    if has_styles {
        out.push_str(r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>"#);
    }
    if has_lists {
        out.push_str(r#"<Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/>"#);
    }
    if has_header {
        out.push_str(r#"<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>"#);
    }
    if has_footer {
        out.push_str(r#"<Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>"#);
    }
    out.push_str("</Types>");
    out
}

fn render_core_properties(doc: &Document) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">"#,
    );
    if let Some(title) = &doc.metadata.title {
        out.push_str("<dc:title>");
        out.push_str(&escape(title));
        out.push_str("</dc:title>");
    }
    if let Some(author) = &doc.metadata.author {
        out.push_str("<dc:creator>");
        out.push_str(&escape(author));
        out.push_str("</dc:creator>");
    }
    if let Some(subject) = &doc.metadata.subject {
        out.push_str("<dc:subject>");
        out.push_str(&escape(subject));
        out.push_str("</dc:subject>");
    }
    if let Some(language) = &doc.metadata.language {
        out.push_str("<dc:language>");
        out.push_str(&escape(language));
        out.push_str("</dc:language>");
    }
    if !doc.metadata.keywords.is_empty() {
        out.push_str("<cp:keywords>");
        out.push_str(&escape(doc.metadata.keywords.join(", ")));
        out.push_str("</cp:keywords>");
    }
    out.push_str("</cp:coreProperties>");
    out
}

fn render_styles_xml(stylesheet: &Stylesheet) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    );
    for (_, style) in stylesheet.iter() {
        out.push_str(r#"<w:style w:type="paragraph" w:styleId=""#);
        out.push_str(&escape(style.id.as_str()));
        out.push_str(r#""><w:name w:val=""#);
        out.push_str(&escape(&style.name));
        out.push_str(r#""/>"#);
        if let Some(parent) = &style.based_on {
            out.push_str(r#"<w:basedOn w:val=""#);
            out.push_str(&escape(parent.as_str()));
            out.push_str(r#""/>"#);
        }
        render_ppr(&style.paragraph, None, None, &mut out);
        render_rpr(&style.text, None, &mut out);
        out.push_str("</w:style>");
    }
    out.push_str("</w:styles>");
    out
}

fn render_header_footer(
    root_tag: &str,
    hf: &HeaderFooter,
    doc: &Document,
    rels: &mut RelsBuilder,
    media_parts: &mut BTreeMap<ResourceId, (String, ImageFormat)>,
) -> String {
    let mut out = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><{root_tag} xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
    );
    let mut doc_pr_id = 1u32;
    render_blocks(&hf.blocks, doc, rels, media_parts, &mut doc_pr_id, &mut out);
    out.push_str("</");
    out.push_str(root_tag);
    out.push('>');
    out
}

fn render_document_xml(
    doc: &Document,
    rels: &mut RelsBuilder,
    media_parts: &mut BTreeMap<ResourceId, (String, ImageFormat)>,
    header_rel_id: Option<&str>,
    footer_rel_id: Option<&str>,
) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>"#,
    );

    let mut doc_pr_id = 1u32;
    let total_sections = doc.sections.len();
    for (idx, section) in doc.sections.iter().enumerate() {
        render_blocks(
            &section.blocks,
            doc,
            rels,
            media_parts,
            &mut doc_pr_id,
            &mut out,
        );
        // Intermediate sections terminate with a paragraph-level <w:sectPr> (BUG-003).
        if idx + 1 < total_sections {
            out.push_str("<w:p><w:pPr>");
            let (hdr, ftr) = if idx == 0 {
                (header_rel_id, footer_rel_id)
            } else {
                (None, None)
            };
            render_sect_pr(section.page_setup, hdr, ftr, &mut out);
            out.push_str("</w:pPr></w:p>");
        }
    }

    let last_setup = doc
        .sections
        .last()
        .map_or_else(PageSetup::a4, |s: &Section| s.page_setup);
    let (final_hdr, final_ftr) = if total_sections <= 1 {
        (header_rel_id, footer_rel_id)
    } else {
        (None, None)
    };
    render_sect_pr(last_setup, final_hdr, final_ftr, &mut out);

    out.push_str("</w:body></w:document>");
    out
}

fn render_sect_pr(
    ps: PageSetup,
    header_rel_id: Option<&str>,
    footer_rel_id: Option<&str>,
    out: &mut String,
) {
    out.push_str("<w:sectPr>");
    if let Some(rid) = header_rel_id {
        out.push_str(r#"<w:headerReference w:type="default" r:id=""#);
        out.push_str(&escape(rid));
        out.push_str(r#""/>"#);
    }
    if let Some(rid) = footer_rel_id {
        out.push_str(r#"<w:footerReference w:type="default" r:id=""#);
        out.push_str(&escape(rid));
        out.push_str(r#""/>"#);
    }
    let w = ps.width.to_twips().max(1);
    let h = ps.height.to_twips().max(1);
    let _ = write!(out, r#"<w:pgSz w:w="{w}" w:h="{h}""#);
    if ps.orientation == Orientation::Landscape {
        out.push_str(r#" w:orient="landscape""#);
    }
    out.push_str("/>");

    let top = ps.margins.top.to_twips().max(0);
    let right = ps.margins.right.to_twips().max(0);
    let bottom = ps.margins.bottom.to_twips().max(0);
    let left = ps.margins.left.to_twips().max(0);
    let _ = write!(
        out,
        r#"<w:pgMar w:top="{top}" w:right="{right}" w:bottom="{bottom}" w:left="{left}"/>"#
    );
    out.push_str("</w:sectPr>");
}

fn render_blocks(
    blocks: &[Block],
    doc: &Document,
    rels: &mut RelsBuilder,
    media_parts: &mut BTreeMap<ResourceId, (String, ImageFormat)>,
    doc_pr_id: &mut u32,
    out: &mut String,
) {
    for block in blocks {
        match block {
            Block::Paragraph(p) => {
                render_paragraph(p, None, doc, rels, media_parts, doc_pr_id, out);
            }
            Block::List(list) => {
                let num_id = match list.kind {
                    ListKind::Unordered => 1u32,
                    ListKind::Ordered => 2u32,
                };
                for item in &list.items {
                    for (b_idx, item_block) in item.blocks.iter().enumerate() {
                        if let Block::Paragraph(p) = item_block {
                            let num_pr = if b_idx == 0 {
                                Some((num_id, item.level))
                            } else {
                                None
                            };
                            render_paragraph(p, num_pr, doc, rels, media_parts, doc_pr_id, out);
                        } else {
                            render_blocks(
                                std::slice::from_ref(item_block),
                                doc,
                                rels,
                                media_parts,
                                doc_pr_id,
                                out,
                            );
                        }
                    }
                }
            }
            Block::Table(table) => {
                render_table(table, doc, rels, media_parts, doc_pr_id, out);
            }
            Block::Image(img) => {
                let mut para = Paragraph::new();
                para.style.alignment = img.alignment;
                para.inlines.push(Inline::Image(quildoc_ir::InlineImage {
                    resource_id: img.resource_id,
                    width: img.width,
                    height: img.height,
                    alt_text: img.alt_text.clone(),
                }));
                render_paragraph(&para, None, doc, rels, media_parts, doc_pr_id, out);
            }
            Block::TableOfContents(toc) => {
                let heading = Paragraph::new().with_run(
                    TextRun::new(&toc.title)
                        .with_style(TextStyle::bold().with_font_size(quildoc_ir::Pt::new(14.0))),
                );
                render_paragraph(&heading, None, doc, rels, media_parts, doc_pr_id, out);
                // Standard OOXML TOC field that Word/LibreOffice can update on open.
                let max = toc.max_level.clamp(1, 4);
                let _ = write!(
                    out,
                    r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-{max}" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
                );
            }
            Block::PageBreak => {
                out.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#);
            }
        }
    }
}

fn render_paragraph(
    p: &Paragraph,
    num_pr: Option<(u32, u8)>,
    doc: &Document,
    rels: &mut RelsBuilder,
    media_parts: &mut BTreeMap<ResourceId, (String, ImageFormat)>,
    doc_pr_id: &mut u32,
    out: &mut String,
) {
    out.push_str("<w:p>");
    render_ppr(
        &p.style,
        p.style_id.as_ref().map(quildoc_ir::StyleId::as_str),
        num_pr,
        out,
    );
    for inline in &p.inlines {
        match inline {
            Inline::TextRun(run) => render_run(run, out),
            Inline::Link(link) => {
                let rid = rels.add(
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
                    &link.target,
                    true,
                );
                out.push_str(r#"<w:hyperlink r:id=""#);
                out.push_str(&escape(&rid));
                out.push('"');
                if let Some(tip) = &link.tooltip {
                    out.push_str(r#" w:tooltip=""#);
                    out.push_str(&escape(tip));
                    out.push('"');
                }
                out.push('>');
                for run in &link.runs {
                    render_run(run, out);
                }
                out.push_str("</w:hyperlink>");
            }
            Inline::LineBreak(_) => out.push_str("<w:r><w:br/></w:r>"),
            Inline::Image(img) => {
                if let Some(res) = doc.resources.get_image(img.resource_id) {
                    let target = media_parts
                        .entry(img.resource_id)
                        .or_insert_with(|| {
                            (
                                format!(
                                    "media/image{}.{}",
                                    img.resource_id.0,
                                    res.format.extension()
                                ),
                                res.format,
                            )
                        })
                        .0
                        .clone();
                    let rid = rels.add(
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
                        &target,
                        false,
                    );
                    let cx = img.width.map_or(914_400, quildoc_ir::Pt::to_emus).max(1);
                    let cy = img.height.map_or(914_400, quildoc_ir::Pt::to_emus).max(1);
                    let id = *doc_pr_id;
                    *doc_pr_id += 1;
                    let descr = img.alt_text.as_deref().unwrap_or("");
                    let _ = write!(
                        out,
                        r#"<w:r><w:drawing><wp:inline><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{id}" name="Image{id}" descr="{}"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{id}" name="Image{id}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
                        escape(descr),
                        escape(&rid),
                    );
                }
            }
        }
    }
    out.push_str("</w:p>");
}

fn render_ppr(
    style: &ParagraphStyle,
    style_id: Option<&str>,
    num_pr: Option<(u32, u8)>,
    out: &mut String,
) {
    let has_props = style_id.is_some()
        || num_pr.is_some()
        || style.alignment.is_some()
        || style.space_before.is_some()
        || style.space_after.is_some()
        || style.line_height.is_some()
        || style.indent_left.is_some()
        || style.indent_right.is_some()
        || style.indent_first_line.is_some()
        || style.keep_together.is_some()
        || style.keep_with_next.is_some();

    if !has_props {
        return;
    }

    out.push_str("<w:pPr>");
    if let Some(id) = style_id {
        out.push_str(r#"<w:pStyle w:val=""#);
        out.push_str(&escape(id));
        out.push_str(r#""/>"#);
    }
    if let Some((num_id, level)) = num_pr {
        let _ = write!(
            out,
            r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{num_id}"/></w:numPr>"#
        );
    }
    if let Some(keep) = style.keep_with_next {
        out.push_str(if keep {
            "<w:keepNext/>"
        } else {
            r#"<w:keepNext w:val="0"/>"#
        });
    }
    if let Some(keep) = style.keep_together {
        out.push_str(if keep {
            "<w:keepLines/>"
        } else {
            r#"<w:keepLines w:val="0"/>"#
        });
    }
    if style.space_before.is_some() || style.space_after.is_some() || style.line_height.is_some() {
        out.push_str("<w:spacing");
        if let Some(before) = style.space_before {
            let _ = write!(out, r#" w:before="{}""#, before.to_twips().max(0));
        }
        if let Some(after) = style.space_after {
            let _ = write!(out, r#" w:after="{}""#, after.to_twips().max(0));
        }
        if let Some(lh) = style.line_height {
            #[allow(clippy::cast_possible_truncation)]
            let line = (lh * 240.0).round() as i32;
            if line > 0 {
                let _ = write!(out, r#" w:line="{line}" w:lineRule="auto""#);
            }
        }
        out.push_str("/>");
    }
    if style.indent_left.is_some()
        || style.indent_right.is_some()
        || style.indent_first_line.is_some()
    {
        out.push_str("<w:ind");
        if let Some(left) = style.indent_left {
            let _ = write!(out, r#" w:left="{}""#, left.to_twips());
        }
        if let Some(right) = style.indent_right {
            let _ = write!(out, r#" w:right="{}""#, right.to_twips());
        }
        if let Some(first) = style.indent_first_line {
            let twips = first.to_twips();
            if twips >= 0 {
                let _ = write!(out, r#" w:firstLine="{twips}""#);
            } else {
                let _ = write!(out, r#" w:hanging="{}""#, twips.saturating_neg());
            }
        }
        out.push_str("/>");
    }
    if let Some(align) = style.alignment {
        let val = match align {
            Alignment::Left => "left",
            Alignment::Center => "center",
            Alignment::Right => "right",
            Alignment::Justify => "both",
        };
        let _ = write!(out, r#"<w:jc w:val="{val}"/>"#);
    }
    out.push_str("</w:pPr>");
}

fn render_run(run: &TextRun, out: &mut String) {
    out.push_str("<w:r>");
    render_rpr(
        &run.style,
        run.style_id.as_ref().map(quildoc_ir::StyleId::as_str),
        out,
    );
    if !run.text.is_empty() {
        out.push_str(r#"<w:t xml:space="preserve">"#);
        out.push_str(&escape(&run.text));
        out.push_str("</w:t>");
    }
    out.push_str("</w:r>");
}

fn render_rpr(style: &TextStyle, style_id: Option<&str>, out: &mut String) {
    let has_props = style_id.is_some()
        || style.font_family.is_some()
        || style.font_size.is_some()
        || style.bold.is_some()
        || style.italic.is_some()
        || style.underline.is_some()
        || style.color.is_some();

    if !has_props {
        return;
    }

    out.push_str("<w:rPr>");
    if let Some(id) = style_id {
        out.push_str(r#"<w:rStyle w:val=""#);
        out.push_str(&escape(id));
        out.push_str(r#""/>"#);
    }
    if let Some(family) = &style.font_family {
        let esc = escape(family);
        let _ = write!(out, r#"<w:rFonts w:ascii="{esc}" w:hAnsi="{esc}"/>"#);
    }
    if let Some(bold) = style.bold {
        out.push_str(if bold {
            "<w:b/>"
        } else {
            r#"<w:b w:val="0"/>"#
        });
    }
    if let Some(italic) = style.italic {
        out.push_str(if italic {
            "<w:i/>"
        } else {
            r#"<w:i w:val="0"/>"#
        });
    }
    if let Some(Color { r, g, b, .. }) = style.color {
        let _ = write!(out, r#"<w:color w:val="{r:02X}{g:02X}{b:02X}"/>"#);
    }
    if let Some(size) = style.font_size {
        let _ = write!(out, r#"<w:sz w:val="{}"/>"#, size.to_half_points());
    }
    if let Some(u) = style.underline {
        let val = match u {
            UnderlineStyle::None => "none",
            UnderlineStyle::Single => "single",
            UnderlineStyle::Double => "double",
        };
        let _ = write!(out, r#"<w:u w:val="{val}"/>"#);
    }
    out.push_str("</w:rPr>");
}

fn render_border_edge(tag: &str, border: Option<Border>, out: &mut String) {
    match border {
        Some(b) if b.width.get() > 0.0 => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let sz = ((b.width.get() * 8.0).round() as u32).max(2);
            let Color { r, g, b: bl, .. } = b.color;
            let _ = write!(
                out,
                r#"<w:{tag} w:val="single" w:sz="{sz}" w:space="0" w:color="{r:02X}{g:02X}{bl:02X}"/>"#
            );
        }
        _ => {
            let _ = write!(out, r#"<w:{tag} w:val="none"/>"#);
        }
    }
}

fn render_borders_xml(container_tag: &str, borders: &Borders, out: &mut String) {
    let _ = write!(out, "<w:{container_tag}>");
    render_border_edge("top", borders.top, out);
    render_border_edge("left", borders.left, out);
    render_border_edge("bottom", borders.bottom, out);
    render_border_edge("right", borders.right, out);
    let _ = write!(out, "</w:{container_tag}>");
}

#[allow(clippy::too_many_lines)]
fn render_table(
    table: &Table,
    doc: &Document,
    rels: &mut RelsBuilder,
    media_parts: &mut BTreeMap<ResourceId, (String, ImageFormat)>,
    doc_pr_id: &mut u32,
    out: &mut String,
) {
    out.push_str("<w:tbl>");
    let has_tbl_pr = !table.style.borders.is_empty()
        || table.style.alignment.is_some()
        || table.style.cell_padding.is_some();
    if has_tbl_pr {
        out.push_str("<w:tblPr>");
        if let Some(align) = table.style.alignment {
            let val = match align {
                Alignment::Left | Alignment::Justify => "left",
                Alignment::Center => "center",
                Alignment::Right => "right",
            };
            let _ = write!(out, r#"<w:jc w:val="{val}"/>"#);
        }
        if !table.style.borders.is_empty() {
            render_borders_xml("tblBorders", &table.style.borders, out);
        }
        if let Some(pad) = table.style.cell_padding {
            let twips = pad.to_twips().max(0);
            let _ = write!(
                out,
                r#"<w:tblCellMar><w:top w:w="{twips}" w:type="dxa"/><w:left w:w="{twips}" w:type="dxa"/><w:bottom w:w="{twips}" w:type="dxa"/><w:right w:w="{twips}" w:type="dxa"/></w:tblCellMar>"#
            );
        }
        out.push_str("</w:tblPr>");
    }

    if !table.column_widths.is_empty() {
        out.push_str("<w:tblGrid>");
        for &w in &table.column_widths {
            let _ = write!(out, r#"<w:gridCol w:w="{}"/>"#, w.to_twips().max(1));
        }
        out.push_str("</w:tblGrid>");
    }

    // Track active vertical merges: col_index -> (remaining_rows, col_span)
    let mut active_vmerges: BTreeMap<usize, (u32, u32)> = BTreeMap::new();
    let mut body_row_idx = 0usize;

    for row in &table.rows {
        let is_striped_row = !row.is_header && body_row_idx % 2 == 1;
        if !row.is_header {
            body_row_idx += 1;
        }

        out.push_str("<w:tr>");
        if row.is_header {
            out.push_str("<w:trPr><w:tblHeader/></w:trPr>");
        }

        let mut col_cursor = 0usize;
        let mut cell_iter = row.cells.iter().peekable();

        loop {
            // Emit continuation cells for active vertical merges at current column.
            if let Some(&(remaining, span)) = active_vmerges.get(&col_cursor) {
                out.push_str("<w:tc><w:tcPr>");
                if span > 1 {
                    let _ = write!(out, r#"<w:gridSpan w:val="{span}"/>"#);
                }
                out.push_str("<w:vMerge/></w:tcPr><w:p/></w:tc>");

                if remaining <= 1 {
                    active_vmerges.remove(&col_cursor);
                } else {
                    active_vmerges.insert(col_cursor, (remaining - 1, span));
                }
                col_cursor += span.max(1) as usize;
                continue;
            }

            let Some(cell) = cell_iter.next() else {
                break;
            };

            let span = cell.col_span.max(1);
            let effective_bg = cell.background.or(if row.is_header {
                table.style.header_background
            } else if is_striped_row {
                table.style.stripe_color
            } else {
                None
            });

            out.push_str("<w:tc>");
            let has_tc_pr = span > 1
                || cell.row_span > 1
                || cell.width.is_some()
                || cell.borders.is_some()
                || effective_bg.is_some()
                || cell.vertical_alignment.is_some();
            if has_tc_pr {
                out.push_str("<w:tcPr>");
                if let Some(w) = cell.width {
                    let _ = write!(
                        out,
                        r#"<w:tcW w:w="{}" w:type="dxa"/>"#,
                        w.to_twips().max(1)
                    );
                }
                if span > 1 {
                    let _ = write!(out, r#"<w:gridSpan w:val="{span}"/>"#);
                }
                if cell.row_span > 1 {
                    out.push_str(r#"<w:vMerge w:val="restart"/>"#);
                    active_vmerges.insert(col_cursor, (cell.row_span - 1, span));
                }
                if let Some(borders) = &cell.borders {
                    render_borders_xml("tcBorders", borders, out);
                }
                if let Some(Color { r, g, b, .. }) = effective_bg {
                    let _ = write!(
                        out,
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{r:02X}{g:02X}{b:02X}"/>"#
                    );
                }
                if let Some(va) = cell.vertical_alignment {
                    let val = match va {
                        VerticalAlignment::Top => "top",
                        VerticalAlignment::Middle => "center",
                        VerticalAlignment::Bottom => "bottom",
                    };
                    let _ = write!(out, r#"<w:vAlign w:val="{val}"/>"#);
                }
                out.push_str("</w:tcPr>");
            }

            if cell.blocks.is_empty() {
                out.push_str("<w:p/>");
            } else {
                render_blocks(&cell.blocks, doc, rels, media_parts, doc_pr_id, out);
            }
            out.push_str("</w:tc>");
            col_cursor += span as usize;
        }

        out.push_str("</w:tr>");
    }

    out.push_str("</w:tbl>");
}

const DEFAULT_NUMBERING_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/><w:lvlText w:val="◦"/></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%2."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#;
