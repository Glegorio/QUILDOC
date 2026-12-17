//! PDF 1.7 emission backend converting [`LayoutTree`] into valid PDF bytes.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use pdf_writer::types::{
    ActionType, AnnotationType, BorderType, CidFontType, FontFlags, SystemInfo,
};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use quildoc_ir::{Diagnostic, DiagnosticCode, Diagnostics, Document, ResourceId};
use quildoc_layout::{FontId, FontRegistry, LayoutEngine, LayoutItem, LayoutTree, StandardFont};
use ttf_parser::Face;

use crate::error::PdfError;
use crate::image::{JpegColorSpace, PdfImageData, prepare_pdf_image, zlib_compress};

/// Renders `quildoc_ir::Document` (via `quildoc-layout`) into PDF 1.7 bytes.
pub struct PdfRenderer<'a> {
    fonts: &'a FontRegistry,
}

impl<'a> PdfRenderer<'a> {
    /// Creates a new [`PdfRenderer`] using the provided [`FontRegistry`].
    pub const fn new(fonts: &'a FontRegistry) -> Self {
        Self { fonts }
    }

    /// Lays out and renders `document` into PDF 1.7 bytes.
    ///
    /// # Errors
    ///
    /// Returns [`PdfError::Layout`] if document validation or layout fails, or
    /// [`PdfError::Io`] if stream compression fails.
    pub fn render(&self, document: &Document) -> Result<Vec<u8>, PdfError> {
        let (bytes, _) = self.render_with_diagnostics(document)?;
        Ok(bytes)
    }

    /// Lays out and renders `document` into PDF 1.7 bytes, returning non-fatal [`Diagnostics`].
    ///
    /// # Errors
    ///
    /// Returns [`PdfError::Layout`] if document validation or layout fails, or
    /// [`PdfError::Io`] if stream compression fails.
    pub fn render_with_diagnostics(
        &self,
        document: &Document,
    ) -> Result<(Vec<u8>, Diagnostics), PdfError> {
        let layout = LayoutEngine::new(self.fonts).layout(document)?;
        let mut diagnostics = layout.diagnostics.clone();
        let bytes = self.render_layout(&layout, document, &mut diagnostics)?;
        Ok((bytes, diagnostics))
    }

    /// Lays out, renders, and saves `document` directly to a `.pdf` file path.
    ///
    /// # Errors
    ///
    /// Returns [`PdfError::Layout`] if document validation or layout fails, or
    /// [`PdfError::Io`] if writing the `.pdf` file to disk fails.
    pub fn save(
        &self,
        document: &Document,
        path: impl AsRef<Path>,
    ) -> Result<Diagnostics, PdfError> {
        let (bytes, diagnostics) = self.render_with_diagnostics(document)?;
        std::fs::write(path, bytes)?;
        Ok(diagnostics)
    }

    /// Emits PDF 1.7 bytes from a pre-computed [`LayoutTree`] and its source [`Document`].
    ///
    /// # Errors
    ///
    /// Returns [`PdfError::Io`] if zlib compression of content streams, fonts,
    /// or image data fails. Invalid images are skipped with a non-fatal
    /// diagnostic in `diagnostics` rather than aborting emission.
    #[allow(clippy::too_many_lines)]
    pub fn render_layout(
        &self,
        layout: &LayoutTree,
        document: &Document,
        diagnostics: &mut Diagnostics,
    ) -> Result<Vec<u8>, PdfError> {
        let mut pdf = Pdf::new();
        let mut next_id = 1i32;
        let mut alloc = || {
            let r = Ref::new(next_id);
            next_id += 1;
            r
        };

        let catalog_id = alloc();
        let pages_id = alloc();
        let info_id = alloc();

        // Collect all fonts and images actually referenced in the layout tree.
        let mut font_map: BTreeMap<FontId, (String, Ref)> = BTreeMap::new();
        let mut image_map: BTreeMap<ResourceId, (String, Ref)> = BTreeMap::new();

        for page in &layout.pages {
            for item in &page.items {
                match item {
                    LayoutItem::Text(t) => {
                        let next_idx = font_map.len() + 1;
                        font_map
                            .entry(t.font_id)
                            .or_insert_with(|| (format!("F{next_idx}"), alloc()));
                    }
                    LayoutItem::Image(img)
                        if !image_map.contains_key(&img.resource_id)
                            && document.resources.contains_image(img.resource_id) =>
                    {
                        let next_idx = image_map.len() + 1;
                        image_map.insert(img.resource_id, (format!("Im{next_idx}"), alloc()));
                    }
                    _ => {}
                }
            }
        }

        // Emit Font objects (Standard 14 Type1 or embedded TrueType Type0/CIDFontType2).
        let mut loaded_font_glyphs: BTreeMap<usize, BTreeMap<char, u16>> = BTreeMap::new();
        for page in &layout.pages {
            for item in &page.items {
                if let LayoutItem::Text(t) = item
                    && let FontId::Loaded(idx) = t.font_id
                    && let Some(loaded) = self.fonts.get_loaded(idx)
                    && let Ok(face) = Face::parse(&loaded.bytes, 0)
                {
                    let map = loaded_font_glyphs.entry(idx).or_default();
                    for ch in t.text.chars() {
                        if let Some(gid) = face.glyph_index(ch) {
                            map.insert(ch, gid.0);
                        }
                    }
                }
            }
        }

        for (&font_id, (_, font_ref)) in &font_map {
            match font_id {
                FontId::Standard(std_font) => {
                    emit_standard_font(&mut pdf, *font_ref, std_font);
                }
                FontId::Loaded(idx) => {
                    if let Some(loaded) = self.fonts.get_loaded(idx) {
                        let cid_ref = alloc();
                        let desc_ref = alloc();
                        let stream_ref = alloc();
                        let cmap_ref = alloc();
                        let glyphs = loaded_font_glyphs.get(&idx);
                        emit_truetype_font(
                            &mut pdf, *font_ref, cid_ref, desc_ref, stream_ref, cmap_ref, loaded,
                            glyphs,
                        )?;
                    } else {
                        emit_standard_font(&mut pdf, *font_ref, StandardFont::Helvetica);
                    }
                }
            }
        }

        // Emit Image XObjects (JPEG DCTDecode or PNG FlateDecode + optional SMask).
        let mut valid_images: BTreeMap<ResourceId, (String, Ref)> = BTreeMap::new();
        for (&res_id, (name, img_ref)) in &image_map {
            if let Some(resource) = document.resources.get_image(res_id) {
                match prepare_pdf_image(resource) {
                    Ok(PdfImageData::Jpeg {
                        width,
                        height,
                        color_space,
                        bytes,
                    }) => {
                        let mut xobj = pdf.image_xobject(*img_ref, &bytes);
                        xobj.filter(Filter::DctDecode);
                        xobj.width(i32::try_from(width).unwrap_or(1));
                        xobj.height(i32::try_from(height).unwrap_or(1));
                        match color_space {
                            JpegColorSpace::Gray => {
                                xobj.color_space().device_gray();
                            }
                            JpegColorSpace::Rgb => {
                                xobj.color_space().device_rgb();
                            }
                            JpegColorSpace::Cmyk => {
                                xobj.color_space().device_cmyk();
                            }
                        }
                        xobj.bits_per_component(8);
                        xobj.finish();
                        valid_images.insert(res_id, (name.clone(), *img_ref));
                    }
                    Ok(PdfImageData::FlateRgb {
                        width,
                        height,
                        rgb_deflated,
                        alpha_deflated,
                    }) => {
                        let smask_ref = if let Some(alpha) = alpha_deflated {
                            let s_ref = alloc();
                            let mut smask = pdf.image_xobject(s_ref, &alpha);
                            smask.filter(Filter::FlateDecode);
                            smask.width(i32::try_from(width).unwrap_or(1));
                            smask.height(i32::try_from(height).unwrap_or(1));
                            smask.color_space().device_gray();
                            smask.bits_per_component(8);
                            smask.finish();
                            Some(s_ref)
                        } else {
                            None
                        };

                        let mut xobj = pdf.image_xobject(*img_ref, &rgb_deflated);
                        xobj.filter(Filter::FlateDecode);
                        xobj.width(i32::try_from(width).unwrap_or(1));
                        xobj.height(i32::try_from(height).unwrap_or(1));
                        xobj.color_space().device_rgb();
                        xobj.bits_per_component(8);
                        if let Some(s_ref) = smask_ref {
                            xobj.s_mask(s_ref);
                        }
                        xobj.finish();
                        valid_images.insert(res_id, (name.clone(), *img_ref));
                    }
                    Err(err) => {
                        diagnostics.push(Diagnostic::warning(
                            DiagnosticCode::UnsupportedImage,
                            format!("skipped image {res_id} during PDF export: {err}"),
                        ));
                    }
                }
            }
        }

        // Emit Pages & Page Content Streams.
        let mut page_refs = Vec::with_capacity(layout.pages.len());

        for page in &layout.pages {
            let page_ref = alloc();
            let content_ref = alloc();
            page_refs.push(page_ref);

            let page_h = page.height.get();
            let mut content = Content::new();
            let mut link_annots: Vec<(Rect, String)> = Vec::new();

            for item in &page.items {
                match item {
                    LayoutItem::Rect(r) => {
                        let pdf_y = page_h - r.y.get() - r.height.get();
                        content.save_state();
                        if let Some(fill) = r.fill {
                            content.set_fill_rgb(
                                f32::from(fill.r) / 255.0,
                                f32::from(fill.g) / 255.0,
                                f32::from(fill.b) / 255.0,
                            );
                        }
                        if let Some(stroke) = r.stroke {
                            content.set_line_width(stroke.width.get());
                            content.set_stroke_rgb(
                                f32::from(stroke.color.r) / 255.0,
                                f32::from(stroke.color.g) / 255.0,
                                f32::from(stroke.color.b) / 255.0,
                            );
                        }
                        content.rect(r.x.get(), pdf_y, r.width.get(), r.height.get());
                        match (r.fill.is_some(), r.stroke.is_some()) {
                            (true, true) => {
                                content.fill_nonzero_and_stroke();
                            }
                            (true, false) => {
                                content.fill_nonzero();
                            }
                            (false, true) => {
                                content.stroke();
                            }
                            (false, false) => {
                                content.end_path();
                            }
                        }
                        content.restore_state();
                    }
                    LayoutItem::Line(l) => {
                        content.save_state();
                        content.set_line_width(l.width.get());
                        content.set_stroke_rgb(
                            f32::from(l.color.r) / 255.0,
                            f32::from(l.color.g) / 255.0,
                            f32::from(l.color.b) / 255.0,
                        );
                        content.move_to(l.x1.get(), page_h - l.y1.get());
                        content.line_to(l.x2.get(), page_h - l.y2.get());
                        content.stroke();
                        content.restore_state();
                    }
                    LayoutItem::Text(t) => {
                        if let Some((font_name, _)) = font_map.get(&t.font_id) {
                            let baseline_y = page_h - (t.y.get() + t.baseline_offset.get());
                            content.save_state();
                            content.set_fill_rgb(
                                f32::from(t.color.r) / 255.0,
                                f32::from(t.color.g) / 255.0,
                                f32::from(t.color.b) / 255.0,
                            );
                            content.begin_text();
                            content.set_font(Name(font_name.as_bytes()), t.font_size.get());
                            content.next_line(t.x.get(), baseline_y);

                            match t.font_id {
                                FontId::Standard(_) => {
                                    let encoded = encode_winansi(&t.text);
                                    content.show(Str(&encoded));
                                }
                                FontId::Loaded(idx) => {
                                    let glyph_bytes =
                                        encode_cid_glyphs(&t.text, loaded_font_glyphs.get(&idx));
                                    content.show(Str(&glyph_bytes));
                                }
                            }
                            content.end_text();
                            content.restore_state();
                        }
                    }
                    LayoutItem::Image(img) => {
                        if let Some((img_name, _)) = valid_images.get(&img.resource_id) {
                            let pdf_y = page_h - img.y.get() - img.height.get();
                            content.save_state();
                            content.transform([
                                img.width.get(),
                                0.0,
                                0.0,
                                img.height.get(),
                                img.x.get(),
                                pdf_y,
                            ]);
                            content.x_object(Name(img_name.as_bytes()));
                            content.restore_state();
                        }
                    }
                    LayoutItem::Link(link) => {
                        if is_safe_pdf_uri(&link.target) {
                            let y1 = page_h - link.y.get() - link.height.get();
                            let y2 = page_h - link.y.get();
                            link_annots.push((
                                Rect::new(link.x.get(), y1, link.x.get() + link.width.get(), y2),
                                link.target.clone(),
                            ));
                        } else if !link.target.is_empty() {
                            diagnostics.push(Diagnostic::warning(
                                DiagnosticCode::UnsupportedPdfFeature,
                                format!(
                                    "blocked unsafe or malformed PDF link URI '{}'",
                                    link.target
                                ),
                            ));
                        }
                    }
                }
            }

            let raw_stream = content.finish();
            let compressed_stream = zlib_compress(&raw_stream)?;
            pdf.stream(content_ref, &compressed_stream)
                .filter(Filter::FlateDecode);

            // Emit link annotations for this page.
            let mut annot_refs = Vec::with_capacity(link_annots.len());
            for (rect, target) in link_annots {
                let annot_ref = alloc();
                annot_refs.push(annot_ref);
                let mut annot = pdf.annotation(annot_ref);
                annot.subtype(AnnotationType::Link);
                annot.rect(rect);
                annot.border(0.0, 0.0, 0.0, None);
                annot.border_style().width(0.0).style(BorderType::Solid);
                annot
                    .action()
                    .action_type(ActionType::Uri)
                    .uri(Str(target.as_bytes()));
                annot.finish();
            }

            let mut pdf_page = pdf.page(page_ref);
            pdf_page.parent(pages_id);
            pdf_page.media_box(Rect::new(0.0, 0.0, page.width.get(), page.height.get()));
            pdf_page.contents(content_ref);
            if !annot_refs.is_empty() {
                pdf_page.annotations(annot_refs);
            }

            let mut resources = pdf_page.resources();
            {
                let mut fonts_dict = resources.fonts();
                for (name, font_ref) in font_map.values() {
                    fonts_dict.pair(Name(name.as_bytes()), *font_ref);
                }
            }
            if !valid_images.is_empty() {
                let mut xobjs = resources.x_objects();
                for (name, img_ref) in valid_images.values() {
                    xobjs.pair(Name(name.as_bytes()), *img_ref);
                }
            }
            resources.finish();
            pdf_page.finish();
        }

        // Document Info metadata dictionary.
        {
            let mut info = pdf.document_info(info_id);
            info.creator(TextStr("quildoc"));
            if let Some(title) = &document.metadata.title {
                info.title(TextStr(title));
            }
            if let Some(author) = &document.metadata.author {
                info.author(TextStr(author));
            }
            if let Some(subject) = &document.metadata.subject {
                info.subject(TextStr(subject));
            }
        }

        pdf.pages(pages_id)
            .kids(page_refs.iter().copied())
            .count(i32::try_from(page_refs.len()).unwrap_or(0));
        pdf.catalog(catalog_id).pages(pages_id);

        Ok(pdf.finish())
    }
}

fn emit_standard_font(pdf: &mut Pdf, font_ref: Ref, std_font: StandardFont) {
    let mut font = pdf.type1_font(font_ref);
    font.base_font(Name(std_font.pdf_name().as_bytes()));
    font.encoding_predefined(Name(b"WinAnsiEncoding"));
    font.finish();
}

#[allow(clippy::too_many_arguments)]
fn emit_truetype_font(
    pdf: &mut Pdf,
    type0_ref: Ref,
    cid_ref: Ref,
    desc_ref: Ref,
    stream_ref: Ref,
    cmap_ref: Ref,
    loaded: &quildoc_layout::LoadedFont,
    glyphs: Option<&BTreeMap<char, u16>>,
) -> Result<(), PdfError> {
    let ps_name: String = loaded
        .name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let base_name = if ps_name.is_empty() {
        "QuildocFont".to_owned()
    } else {
        ps_name
    };

    // Compress and embed raw TTF bytes in FontFile2.
    let compressed_ttf = zlib_compress(&loaded.bytes)?;
    pdf.stream(stream_ref, &compressed_ttf)
        .filter(Filter::FlateDecode)
        .pair(
            Name(b"Length1"),
            i32::try_from(loaded.bytes.len()).unwrap_or(0),
        );

    let scale = 1000.0 / f32::from(loaded.units_per_em.max(1));
    let ascent = f32::from(loaded.ascender) * scale;
    let descent = f32::from(loaded.descender) * scale;

    // FontDescriptor.
    {
        let mut desc = pdf.font_descriptor(desc_ref);
        desc.name(Name(base_name.as_bytes()));
        desc.flags(FontFlags::SYMBOLIC);
        desc.bbox(Rect::new(-200.0, descent, 1200.0, ascent));
        desc.italic_angle(if loaded.is_italic { -12.0 } else { 0.0 });
        desc.ascent(ascent);
        desc.descent(descent);
        desc.cap_height(ascent * 0.85);
        desc.stem_v(if loaded.is_bold { 120.0 } else { 80.0 });
        desc.font_file2(stream_ref);
        desc.finish();
    }

    // CIDFontType2 with per-glyph horizontal widths.
    {
        let mut cid = pdf.cid_font(cid_ref);
        cid.subtype(CidFontType::Type2);
        cid.base_font(Name(base_name.as_bytes()));
        cid.system_info(SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"Identity"),
            supplement: 0,
        });
        cid.font_descriptor(desc_ref);
        cid.default_width(500.0);
        cid.cid_to_gid_map_predefined(Name(b"Identity"));

        if let Some(glyph_map) = glyphs
            && let Ok(face) = Face::parse(&loaded.bytes, 0)
        {
            let mut widths = cid.widths();
            for &gid in glyph_map.values() {
                let adv = face
                    .glyph_hor_advance(ttf_parser::GlyphId(gid))
                    .unwrap_or(loaded.units_per_em / 2);
                let w = f32::from(adv) * scale;
                widths.same(gid, gid, w);
            }
            widths.finish();
        }
        cid.finish();
    }

    // ToUnicode CMap so text copy/paste and search work in PDF viewers.
    let cmap = build_to_unicode_cmap(glyphs);
    let compressed_cmap = zlib_compress(cmap.as_bytes())?;
    pdf.stream(cmap_ref, &compressed_cmap)
        .filter(Filter::FlateDecode);

    // Type0 composite font.
    {
        let mut type0 = pdf.type0_font(type0_ref);
        type0.base_font(Name(base_name.as_bytes()));
        type0.encoding_predefined(Name(b"Identity-H"));
        type0.descendant_font(cid_ref);
        type0.to_unicode(cmap_ref);
        type0.finish();
    }

    Ok(())
}

fn build_to_unicode_cmap(glyphs: Option<&BTreeMap<char, u16>>) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n",
    );

    if let Some(map) = glyphs {
        let entries: Vec<(u16, u32)> = map.iter().map(|(&ch, &gid)| (gid, ch as u32)).collect();
        for chunk in entries.chunks(100) {
            let _ = writeln!(out, "{} beginbfchar", chunk.len());
            for &(gid, cp) in chunk {
                if cp <= 0xFFFF {
                    let _ = writeln!(out, "<{gid:04X}> <{cp:04X}>");
                }
            }
            out.push_str("endbfchar\n");
        }
    }

    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

fn encode_cid_glyphs(text: &str, glyphs: Option<&BTreeMap<char, u16>>) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for ch in text.chars() {
        let gid = glyphs.and_then(|m| m.get(&ch).copied()).unwrap_or(0);
        out.extend_from_slice(&gid.to_be_bytes());
    }
    out
}

/// Validates that a PDF URI action target is safe (allows `http://`, `https://`,
/// and `mailto:` without control characters, blocking `javascript:`, `data:`, etc.).
fn is_safe_pdf_uri(uri: &str) -> bool {
    if uri.is_empty() || uri.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return false;
    }
    let lower = uri.trim_start().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

/// Encodes UTF-8 text to Windows-1252 (`WinAnsiEncoding`) for PDF Standard 14 fonts.
fn encode_winansi(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let cp = ch as u32;
        let byte = match cp {
            0x20..=0x7E | 0xA0..=0xFF => {
                #[allow(clippy::cast_possible_truncation)]
                {
                    cp as u8
                }
            }
            0x2022 => 0x95, // bullet •
            0x2013 => 0x96, // en-dash –
            0x2014 => 0x97, // em-dash —
            0x2018 => 0x91, // ‘
            0x2019 => 0x92, // ’
            0x201C => 0x93, // “
            0x201D => 0x94, // ”
            0x2026 => 0x85, // …
            0x20AC => 0x80, // €
            _ => b'?',
        };
        out.push(byte);
    }
    out
}
