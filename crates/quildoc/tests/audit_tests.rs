//! Adversarial functional and security audit tests for `quildoc`.

use std::io::{Cursor, Write};

use quildoc::prelude::*;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for &(name, data) in entries {
            writer.start_file(name, options).expect("start zip");
            writer.write_all(data).expect("write zip");
        }
        writer.finish().expect("finish zip");
    }
    cursor.into_inner()
}

// ============================================================================
// 1. SECURITY TESTS
// ============================================================================

#[test]
fn sec_xxe_doctype_is_not_resolved() {
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE foo [ <!ENTITY xxe SYSTEM "file:///etc/passwd"> ]>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body><w:p><w:r><w:t>&xxe;</w:t></w:r></w:p></w:body>
</w:document>"#;
    let docx = build_zip(&[("word/document.xml", xml)]);
    // Must either return an XML error (unknown entity) or never contain file contents.
    match DocxReader::read_bytes(&docx) {
        Err(OoxmlError::Xml { .. }) => {}
        Ok(out) => {
            assert!(!out.document.plain_text().contains("root:"));
        }
        Err(other) => panic!("unexpected error variant for XXE: {other:?}"),
    }
}

#[test]
fn sec_billion_laughs_entity_expansion_does_not_expand() {
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE lolz [
 <!ENTITY lol "lol">
 <!ENTITY lol2 "&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;">
]>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body><w:p><w:r><w:t>&lol2;</w:t></w:r></w:p></w:body>
</w:document>"#;
    let docx = build_zip(&[("word/document.xml", xml)]);
    assert!(DocxReader::read_bytes(&docx).is_err());
}

#[test]
fn sec_backslash_and_absolute_zip_paths_rejected() {
    let z1 = build_zip(&[("word\\document.xml", b"<w:document/>")]);
    assert!(matches!(
        DocxReader::read_bytes(&z1),
        Err(OoxmlError::InvalidPath { .. })
    ));

    let z2 = build_zip(&[("/word/document.xml", b"<w:document/>")]);
    assert!(matches!(
        DocxReader::read_bytes(&z2),
        Err(OoxmlError::InvalidPath { .. })
    ));
}

#[test]
fn sec_truncated_and_garbage_inputs_do_not_panic() {
    assert!(DocxReader::read_bytes(b"").is_err());
    assert!(DocxReader::read_bytes(b"not a zip file at all").is_err());
    assert!(DocxReader::read_bytes(&[0x50, 0x4B, 0x03, 0x04, 0x00]).is_err());
    assert!(XlsxWorkbook::from_bytes(b"not an xlsx").is_err());
}

#[test]
fn sec_corrupt_jpeg_with_zero_segment_length_does_not_infinite_loop() {
    // Valid SOI (FF D8), APP0 marker (FF E0), invalid segment length 0x0000
    let evil_jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x00, 0xFF, 0xD9];
    let doc = Document::a4().image_block(
        ImageFormat::Jpeg,
        evil_jpeg,
        Pt::new(50.0),
        Pt::new(50.0),
        "bad jpeg",
    );
    let fonts = FontRegistry::new();
    let (pdf, diags) = PdfRenderer::new(&fonts)
        .render_with_diagnostics(&doc)
        .expect("should skip corrupt JPEG gracefully");
    assert!(pdf.starts_with(b"%PDF-1.7"));
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::UnsupportedImage)
    );
}

#[test]
fn sec_max_entries_limit_is_enforced() {
    let entries: Vec<(String, Vec<u8>)> = (0..20)
        .map(|i| (format!("word/file{i}.xml"), b"<a/>".to_vec()))
        .collect();
    let refs: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_slice()))
        .collect();
    let zip = build_zip(&refs);
    let limits = SecurityLimits {
        max_entries: 10,
        ..SecurityLimits::default()
    };
    let err = DocxReader::read_bytes_with_limits(&zip, limits).expect_err("must reject");
    assert!(matches!(
        err,
        OoxmlError::SecurityLimitExceeded {
            limit: "max_entries",
            ..
        }
    ));
}

// ============================================================================
// 2. FUNCTIONAL EDGE-CASE TESTS
// ============================================================================

#[test]
fn func_replace_text_self_containing_pattern_and_deletion_and_emojis() {
    let mut doc =
        Document::a4().rich_paragraph(|p| p.text("🚀 ").bold("{{X").italic("}}").text(" aaa 🎉"));

    // Self-containing replacement must NOT infinite loop!
    assert_eq!(doc.replace_text("a", "aa"), 3);
    assert!(doc.plain_text().contains("aaaaaa"));

    // Deletion (empty replacement) across fragmented runs with UTF-8 emojis.
    assert_eq!(doc.replace_text("{{X}}", ""), 1);
    assert_eq!(doc.plain_text(), "🚀  aaaaaa 🎉");
}

#[test]
fn func_docx_round_trip_escapes_xml_special_characters() {
    let special = r#"A & B <tag> "quoted" 'single'"#;
    let doc = Document::a4()
        .title(special)
        .heading(special)
        .rich_paragraph(|p| p.link("https://example.org/?a=1&b=2", special));

    let bytes = quildoc::to_docx_bytes(&doc).expect("write docx");
    let parsed = quildoc::read_docx_bytes(&bytes).expect("read docx");
    assert_eq!(parsed.metadata.title.as_deref(), Some(special));
    assert!(parsed.plain_text().contains(special));
}

#[test]
fn func_empty_document_and_empty_table_do_not_panic() {
    let empty_doc = Document::new();
    let docx = quildoc::to_docx_bytes(&empty_doc).expect("empty docx writes");
    let parsed = quildoc::read_docx_bytes(&docx).expect("empty docx reads");
    let pdf = quildoc::to_pdf_default(&parsed).expect("empty pdf renders");
    assert!(pdf.starts_with(b"%PDF-1.7"));

    let doc_empty_table = Document::a4().add_table(Table::new());
    let pdf2 = quildoc::to_pdf_default(&doc_empty_table).expect("empty table pdf renders");
    assert!(pdf2.starts_with(b"%PDF-1.7"));
}

#[test]
fn func_xlsx_serial_dates_boundaries() {
    assert_eq!(
        XlsxDateTime::from_excel_serial(f64::NAN, DateSystem::Epoch1900),
        None
    );
    assert_eq!(
        XlsxDateTime::from_excel_serial(f64::INFINITY, DateSystem::Epoch1900),
        None
    );
    assert_eq!(
        XlsxDateTime::from_excel_serial(-5.0, DateSystem::Epoch1900),
        None
    );
    // 1970-01-01 in 1900 system = serial 25569
    let unix_epoch =
        XlsxDateTime::from_excel_serial(25_569.0, DateSystem::Epoch1900).expect("valid date");
    assert_eq!(
        (unix_epoch.year, unix_epoch.month, unix_epoch.day),
        (1970, 1, 1)
    );
}

// ============================================================================
// 3. REGRESSION TESTS FOR FIXED AUDIT FINDINGS
// ============================================================================

#[test]
fn reg_sec_001_rejects_giant_grid_span_in_docx_table() {
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:tbl><w:tr><w:tc>
      <w:tcPr><w:gridSpan w:val="1000000000"/></w:tcPr>
      <w:p><w:r><w:t>boom</w:t></w:r></w:p>
    </w:tc></w:tr></w:tbl>
  </w:body>
</w:document>"#;
    let docx = build_zip(&[("word/document.xml", xml)]);
    let err = DocxReader::read_bytes(&docx).expect_err("giant gridSpan must be rejected");
    assert!(matches!(
        err,
        OoxmlError::SecurityLimitExceeded {
            limit: "max_table_span",
            ..
        }
    ));
}

#[test]
fn reg_sec_002_blocks_unsafe_javascript_pdf_uri() {
    let doc = Document::a4().rich_paragraph(|p| p.link("javascript:alert(1)", "Click me"));
    let fonts = FontRegistry::new();
    let (pdf, diags) = PdfRenderer::new(&fonts)
        .render_with_diagnostics(&doc)
        .expect("PDF should still render safely");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(!raw.contains("javascript:alert(1)"));
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::UnsupportedPdfFeature)
    );
}

#[test]
fn reg_bug_001_xlsx_extreme_serial_returns_none_without_panic() {
    assert_eq!(
        XlsxDateTime::from_excel_serial(1e20, DateSystem::Epoch1900),
        None
    );
    assert_eq!(
        XlsxDateTime::from_excel_serial(3_000_000.0, DateSystem::Epoch1900),
        None
    );
}

#[test]
fn reg_bug_002_validate_rejects_nan_and_infinity_in_paragraph_style() {
    let mut para = Paragraph::from_text("hello");
    para.style.space_before = Some(Pt::new(f32::NAN));
    para.style.line_height = Some(f32::INFINITY);
    let doc = Document::a4().add_paragraph(para);

    let errors = doc.validate_all();
    assert!(errors.len() >= 2);
    assert!(doc.validate().is_err());
}

#[test]
fn reg_bug_003_docx_round_trips_multi_section_portrait_and_landscape() {
    let doc = Document::a4()
        .paragraph("Page 1 portrait")
        .new_section(PageSetup::a4().landscape())
        .paragraph("Page 2 landscape");

    let bytes = quildoc::to_docx_bytes(&doc).expect("write");
    let parsed = quildoc::read_docx_bytes(&bytes).expect("read");

    assert_eq!(parsed.sections.len(), 2);
    assert_eq!(
        parsed.sections[0].page_setup.orientation,
        Orientation::Portrait
    );
    assert_eq!(
        parsed.sections[1].page_setup.orientation,
        Orientation::Landscape
    );
    assert!(parsed.plain_text().contains("Page 1 portrait"));
    assert!(parsed.plain_text().contains("Page 2 landscape"));
}

#[test]
fn reg_bug_004_layout_breaks_oversized_single_word_within_page_width() {
    let long_url = "https://example.org/".to_owned() + &"a".repeat(160);
    let doc = Document::a4().paragraph(long_url);
    let fonts = FontRegistry::new();
    let tree = LayoutEngine::new(&fonts).layout(&doc).expect("layout");

    let content_w = PageSetup::a4().content_width().get();
    let text_items: Vec<_> = tree.pages[0]
        .items
        .iter()
        .filter_map(|i| match i {
            quildoc::layout::LayoutItem::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    assert!(
        text_items.len() >= 2,
        "oversized word should wrap onto multiple lines"
    );
    for item in text_items {
        assert!(
            item.width.get() <= content_w + 1.0,
            "wrapped fragment width {} exceeded content width {content_w}",
            item.width.get()
        );
    }
}

#[test]
fn reg_bug_005_cmyk_jpeg_emits_device_cmyk_in_pdf() {
    // Minimal synthetic JPEG with SOI (FF D8) + SOF0 (FF C0) declaring 2x2 with 4 components (CMYK) + EOI (FF D9).
    let cmyk_jpeg = vec![
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x02, 0x00, 0x02, 0x04, 0x01, 0x11, 0x00,
        0x02, 0x11, 0x00, 0x03, 0x11, 0x00, 0x04, 0x11, 0x00, 0xFF, 0xD9,
    ];
    let doc = Document::a4().image_block(
        ImageFormat::Jpeg,
        cmyk_jpeg,
        Pt::new(40.0),
        Pt::new(40.0),
        "CMYK",
    );
    let pdf = quildoc::to_pdf_default(&doc).expect("CMYK JPEG PDF");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(
        raw.contains("/DeviceCMYK"),
        "expected /DeviceCMYK for 4-component JPEG"
    );
}
