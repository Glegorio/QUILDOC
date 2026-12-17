//! Integration tests for `quildoc-pdf` emission (text, tables, links, PNG+alpha, metadata).

use quildoc_ir::{DiagnosticCode, Document, ImageFormat, Pt};
use quildoc_layout::FontRegistry;
use quildoc_pdf::PdfRenderer;

fn create_test_rgba_png() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        // 2x2 RGBA with semi-transparent pixels to exercise /SMask emission.
        let pixels = [
            255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 200, 255, 255, 0, 255,
        ];
        writer.write_image_data(&pixels).expect("png pixels");
    }
    out
}

#[test]
fn renders_rich_document_with_png_alpha_links_and_tables_to_valid_pdf() {
    let png_bytes = create_test_rgba_png();

    let doc = Document::a4()
        .title("Relatório PDF")
        .author("Equipe quildoc")
        .header_text("Cabeçalho")
        .footer_text("Página {{PAGE}} de {{PAGES}}")
        .heading("Relatório Completo")
        .rich_paragraph(|p| {
            p.text("Visite o ")
                .bold("site oficial")
                .text(": ")
                .link("https://rust-lang.org", "rust-lang.org")
        })
        .bullet_list(["Item A", "Item B"])
        .table_with_header(["Coluna 1", "Coluna 2"], [["A", "B"], ["C", "D"]])
        .image_block(
            ImageFormat::Png,
            png_bytes,
            Pt::new(40.0),
            Pt::new(40.0),
            "Logo",
        )
        .page_break()
        .paragraph("Conteúdo da segunda página.");

    let fonts = FontRegistry::new();
    let (pdf_bytes, diags) = PdfRenderer::new(&fonts)
        .render_with_diagnostics(&doc)
        .expect("PDF rendering should succeed");

    assert!(!diags.has_warnings(), "unexpected warnings: {diags:?}");
    assert!(pdf_bytes.starts_with(b"%PDF-1.7"));
    assert!(pdf_bytes.ends_with(b"%%EOF\n") || pdf_bytes.ends_with(b"%%EOF"));

    let raw_str = String::from_utf8_lossy(&pdf_bytes);
    assert!(raw_str.contains("/Count 2"), "expected 2 PDF pages");
    assert!(
        raw_str.contains("/Subtype /Link"),
        "expected clickable link annotation"
    );
    assert!(
        raw_str.contains("https://rust-lang.org"),
        "expected URI target"
    );
    assert!(raw_str.contains("/SMask"), "expected PNG alpha SMask");
    assert!(raw_str.contains("/Creator (quildoc)"));
}

#[test]
fn skips_corrupt_image_with_diagnostic_instead_of_crashing() {
    let doc = Document::a4()
        .paragraph("Antes da imagem inválida.")
        .image_block(
            ImageFormat::Png,
            vec![0, 1, 2, 3],
            Pt::new(50.0),
            Pt::new(50.0),
            "Corrupt",
        );

    let fonts = FontRegistry::new();
    let (pdf_bytes, diags) = PdfRenderer::new(&fonts)
        .render_with_diagnostics(&doc)
        .expect("PDF should still render when skipping invalid image");

    assert!(pdf_bytes.starts_with(b"%PDF-1.7"));
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::UnsupportedImage)
    );
}
