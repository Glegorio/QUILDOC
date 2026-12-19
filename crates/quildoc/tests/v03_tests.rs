//! End-to-end integration tests for `quildoc` v0.3.0 (Onda 2):
//! - TrueType font subsetting (`subsetter`) & optional `bundled-fonts` (`Lato` OFL)
//! - `rustybuzz` OpenType shaping (kerning, ligatures, `BiDi`) & true `Alignment::Justify`
//! - Translucent diagonal `Watermark`, `different_first_page` headers/footers, and 2-pass TOC
//! - Proportional image sizing, pure-Rust SVG vector rendering, and WebP decoding

#![cfg(feature = "pdf")]

use quildoc::layout::{FontRegistry, LayoutEngine, LayoutItem};
use quildoc::pdf::PdfRenderer;
use quildoc::prelude::*;

#[cfg(feature = "bundled-fonts")]
#[test]
fn bundled_fonts_and_truetype_subsetting_produce_compact_unicode_pdf() {
    let doc = Document::a4()
        .title("Relatório Unicode v0.3.0")
        .heading("Ação e Eficiência")
        .paragraph("Coração, avião, €1.250,00 — texto em português com Lato embutida.");

    let pdf = quildoc::to_pdf_bundled(&doc).expect("render pdf with bundled fonts");
    assert!(pdf.starts_with(b"%PDF-1.7"));

    // Lato-Regular.ttf + Lato-Bold.ttf are ~1.3 MB raw; subsetted PDF must be tiny (< 60 KB).
    assert!(
        pdf.len() < 60_000,
        "expected subsetted PDF < 60 KB, got {} bytes",
        pdf.len()
    );
    let pdf_str = String::from_utf8_lossy(&pdf);
    assert!(
        pdf_str.contains("QDOCA"),
        "expected standard PDF subset font tag prefix"
    );
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn rustybuzz_shaping_applies_kerning_and_supports_rtl_scripts() {
    let fonts = FontRegistry::with_bundled_fonts();
    let mut diag = Diagnostics::new();
    let font_id = fonts.resolve("Lato", false, false, &mut diag);

    let size = Pt::new(24.0);
    let av_width = fonts.measure_text(font_id, size, "AV");
    let a_plus_v = fonts.measure_text(font_id, size, "A") + fonts.measure_text(font_id, size, "V");
    assert!(
        av_width.get() < a_plus_v.get(),
        "expected kerning on 'AV' ({}) to be tighter than 'A'+'V' ({})",
        av_width.get(),
        a_plus_v.get()
    );

    let shaped = fonts
        .shape_text(font_id, size, "office flow")
        .expect("shaped glyphs");
    assert!(!shaped.is_empty(), "shaped glyphs must be non-empty");

    // Arabic / Hebrew RTL input shapes cleanly without panicking.
    let rtl_shaped = fonts
        .shape_text(font_id, size, "مرحبا שלום")
        .expect("rtl shaped glyphs");
    assert!(
        !rtl_shaped.is_empty(),
        "rtl shaped glyphs must be non-empty"
    );
}

#[test]
fn true_justification_distributes_space_across_non_last_lines() {
    let long_text = "O motor de layout do quildoc agora distribui espaços entre palavras \
                     para entregar texto justificado real nas linhas intermediárias de um \
                     parágrafo longo mantendo a última linha alinhada à esquerda.";
    let doc = Document::a4().rich_paragraph(|p| p.align(Alignment::Justify).text(long_text));

    let fonts = FontRegistry::new();
    let tree = LayoutEngine::new(&fonts).layout(&doc).expect("layout doc");
    let page = &tree.pages[0];

    // Collect distinct Y lines; the first line must be split into multiple justified word runs.
    let first_y = page
        .items
        .iter()
        .find_map(|i| match i {
            LayoutItem::Text(t) => Some(t.y.get()),
            _ => None,
        })
        .expect("first line text");

    let first_line_runs: Vec<_> = page
        .items
        .iter()
        .filter_map(|i| match i {
            LayoutItem::Text(t) if (t.y.get() - first_y).abs() < 0.1 => Some(t),
            _ => None,
        })
        .collect();

    assert!(
        first_line_runs.len() > 1,
        "justified non-last line should emit multiple positioned word runs"
    );

    let right_edge = first_line_runs
        .last()
        .map_or(0.0, |t| t.x.get() + t.width.get());
    let expected_right = page.width.get() - 72.0; // standard 1-inch right margin
    assert!(
        (right_edge - expected_right).abs() < 2.0,
        "expected justified right edge ~{expected_right}, got {right_edge}"
    );
}

#[test]
fn watermark_different_first_page_and_two_pass_toc_work_end_to_end() {
    let doc = Document::a4()
        .watermark("CONFIDENCIAL")
        .first_page_header_text("Capa Oficial")
        .header_text("Página {{PAGE}} de {{PAGES}}")
        .table_of_contents("Sumário")
        .heading("Introdução")
        .paragraph("Conteúdo inicial na página 1.")
        .page_break()
        .heading("Arquitetura")
        .paragraph("Detalhes técnicos na página 2.")
        .page_break()
        .heading("Conclusão")
        .paragraph("Encerramento na página 3.");

    let fonts = FontRegistry::new();
    let tree = LayoutEngine::new(&fonts).layout(&doc).expect("layout doc");
    assert_eq!(tree.pages.len(), 3);

    // 1. Watermark present as first item (behind content) on every page.
    for page in &tree.pages {
        assert!(
            matches!(page.items.first(), Some(LayoutItem::Watermark(w)) if w.text == "CONFIDENCIAL"),
            "page {} should start with CONFIDENCIAL watermark",
            page.number
        );
    }

    // 2. Different first-page header on page 1 vs running header on page 2.
    let page_texts = |idx: usize| -> String {
        tree.pages[idx]
            .items
            .iter()
            .filter_map(|i| match i {
                LayoutItem::Text(t) => Some(t.text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let p1 = page_texts(0);
    let p2 = page_texts(1);
    assert!(p1.contains("Capa Oficial"));
    assert!(!p1.contains("Página 1 de 3"));
    assert!(p2.contains("Página 2 de 3"));

    // 3. 2-pass TOC on page 1 lists headings with real page numbers 1, 2, 3.
    assert!(p1.contains("Sumário"));
    assert!(p1.contains("Arquitetura"));
    assert!(p1.contains("Conclusão"));
    assert!(p1.contains(" 2 ") || p1.ends_with('2'));
    assert!(p1.contains(" 3 ") || p1.ends_with('3'));

    // 4. PDF emits ExtGState for translucent watermark cleanly.
    let (pdf, diag) = PdfRenderer::new(&fonts)
        .render_with_diagnostics(&doc)
        .expect("render pdf");
    assert!(pdf.starts_with(b"%PDF-1.7"));
    assert!(!diag.has_warnings());
    let pdf_str = String::from_utf8_lossy(&pdf);
    assert!(pdf_str.contains("/ExtGState"));
}

#[test]
fn svg_vector_webp_and_proportional_image_sizing_render_cleanly() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 200">
        <rect x="0" y="0" width="400" height="200" fill="#7C3AED"/>
        <circle cx="100" cy="100" r="60" fill="#FFFFFF" stroke="#1E293B" stroke-width="4"/>
        <polygon points="220,40 360,100 220,160" fill="#0EA5E9"/>
        <path d="M 50 180 Q 200 120 350 180" fill="none" stroke="#F8FAFC" stroke-width="3"/>
    </svg>"##;

    // Valid minimal 1×1 lossless WebP (VP8L) image.
    let webp_1x1: &[u8] = &[
        0x52, 0x49, 0x46, 0x46, 0x1A, 0x00, 0x00, 0x00, 0x57, 0x45, 0x42, 0x50, 0x56, 0x50, 0x38,
        0x4C, 0x0D, 0x00, 0x00, 0x00, 0x2F, 0x00, 0x00, 0x00, 0x10, 0x07, 0x10, 0x11, 0x11, 0x88,
        0x88, 0xFE, 0x07, 0x00,
    ];

    let doc = Document::a4()
        .heading("Imagens Vetoriais e WebP")
        // Only width specified -> height must resolve proportionally to 100pt (400×200 -> 200×100).
        .image_block_proportional(
            ImageFormat::Svg,
            svg.to_vec(),
            Some(Pt::new(200.0)),
            None,
            "Logo SVG",
        )
        // WebP with only height specified -> 1×1 aspect ratio resolves to 40×40.
        .image_block_proportional(
            ImageFormat::WebP,
            webp_1x1.to_vec(),
            None,
            Some(Pt::new(40.0)),
            "Pixel WebP",
        );

    let fonts = FontRegistry::new();
    let tree = LayoutEngine::new(&fonts).layout(&doc).expect("layout doc");
    let images: Vec<_> = tree.pages[0]
        .items
        .iter()
        .filter_map(|i| match i {
            LayoutItem::Image(img) => Some(img),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 2);
    assert!((images[0].width.get() - 200.0).abs() < 0.01);
    assert!((images[0].height.get() - 100.0).abs() < 0.01);
    assert!((images[1].width.get() - 40.0).abs() < 0.01);
    assert!((images[1].height.get() - 40.0).abs() < 0.01);

    let (pdf, diag) = PdfRenderer::new(&fonts)
        .render_with_diagnostics(&doc)
        .expect("render svg + webp pdf");
    assert!(pdf.starts_with(b"%PDF-1.7"));
    assert!(
        !diag.has_warnings(),
        "unexpected PDF diagnostics: {:?}",
        diag.as_slice()
    );
}
