//! Integration tests for `quildoc-ir`.

use std::sync::Arc;

use quildoc_ir::{
    Alignment, Block, Border, Borders, Color, CoreError, Diagnostic, DiagnosticCode,
    DiagnosticLevel, Diagnostics, Document, HeaderFooter, ImageBlock, ImageFormat, Inline,
    InlineImage, Link, List, ListItem, ListKind, Margins, Orientation, PageSetup, Paragraph,
    ParagraphStyle, Pt, ResourceId, Section, Style, StyleId, Stylesheet, Table, TableCell,
    TableRow, TextRun, TextStyle, UnderlineStyle,
};

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn document_is_send_and_sync() {
    assert_send_sync::<Document>();
}

#[test]
fn unit_conversions_are_accurate() {
    assert!((Pt::from_inches(1.0).get() - 72.0).abs() < 1e-4);
    assert!((Pt::new(72.0).to_inches() - 1.0).abs() < 1e-4);

    assert!((Pt::from_mm(25.4).get() - 72.0).abs() < 1e-3);
    assert!((Pt::new(72.0).to_mm() - 25.4).abs() < 1e-3);

    assert_eq!(Pt::from_twips(240), Pt::new(12.0));
    assert_eq!(Pt::new(12.0).to_twips(), 240);

    assert_eq!(Pt::from_half_points(22), Pt::new(11.0));
    assert_eq!(Pt::new(11.5).to_half_points(), 23);

    assert!((Pt::from_emus(12_700).get() - 1.0).abs() < 1e-4);
    assert_eq!(Pt::new(1.0).to_emus(), 12_700);

    assert_eq!(Pt::new(10.0) + Pt::new(5.0), Pt::new(15.0));
    assert_eq!(Pt::new(10.0) - Pt::new(3.0), Pt::new(7.0));
    assert!(!Pt::new(f32::NAN).is_finite());
    assert!(!Pt::new(0.0).is_positive());
    assert!(Pt::new(0.0).is_non_negative());
}

#[test]
fn color_hex_parsing() {
    assert_eq!(
        Color::from_hex("#1A2B3C"),
        Some(Color::rgb(0x1A, 0x2B, 0x3C))
    );
    assert_eq!(
        Color::from_hex("FF0088"),
        Some(Color::rgb(0xFF, 0x00, 0x88))
    );
    assert_eq!(
        Color::from_hex("#11223344"),
        Some(Color::rgba(0x11, 0x22, 0x33, 0x44))
    );
    assert_eq!(Color::from_hex("12345"), None);
    assert_eq!(Color::from_hex("#GGGGGG"), None);
}

#[test]
fn style_resolution_respects_four_level_precedence() {
    let mut sheet = Stylesheet::new();

    sheet.insert(
        Style::new("Normal", "Normal")
            .with_paragraph(ParagraphStyle::new().with_alignment(Alignment::Justify))
            .with_text(
                TextStyle::new()
                    .with_font_family("Inter")
                    .with_font_size(Pt::new(12.0))
                    .with_color(Color::rgb(30, 30, 30)),
            ),
    );

    sheet.insert(
        Style::new("Heading1", "Heading 1")
            .based_on("Normal")
            .with_paragraph(ParagraphStyle::new().with_alignment(Alignment::Center))
            .with_text(
                TextStyle::new()
                    .with_font_size(Pt::new(20.0))
                    .with_bold(true),
            ),
    );

    let block_direct = ParagraphStyle {
        alignment: Some(Alignment::Right),
        text: TextStyle::new().with_italic(true),
        ..ParagraphStyle::new()
    };

    let inline_direct = TextStyle::new()
        .with_bold(false)
        .with_underline(UnderlineStyle::Single);

    let p_resolved = sheet
        .resolve_paragraph_style(Some(&StyleId::from("Heading1")), &block_direct)
        .expect("style resolution should succeed");

    // Block direct overrides Heading1's Center alignment.
    assert_eq!(p_resolved.alignment, Alignment::Right);
    // Inherited from Normal -> Heading1 -> block direct.
    assert_eq!(p_resolved.text.font_family, "Inter");
    assert_eq!(p_resolved.text.font_size, Pt::new(20.0));
    assert!(p_resolved.text.bold);
    assert!(p_resolved.text.italic);

    let t_resolved = sheet
        .resolve_text_style(
            Some(&StyleId::from("Heading1")),
            &block_direct,
            None,
            &inline_direct,
        )
        .expect("inline style resolution should succeed");

    // Inline direct explicitly sets bold = false, overriding Heading1's bold = true.
    assert!(!t_resolved.bold);
    assert!(t_resolved.italic);
    assert_eq!(t_resolved.underline, UnderlineStyle::Single);
    assert_eq!(t_resolved.font_family, "Inter");
    assert_eq!(t_resolved.font_size, Pt::new(20.0));
}

#[test]
fn stylesheet_detects_inheritance_cycle() {
    let mut sheet = Stylesheet::new();
    sheet.insert(Style::new("A", "A").based_on("B"));
    sheet.insert(Style::new("B", "B").based_on("A"));

    let err = sheet
        .resolve_paragraph_style(Some(&StyleId::from("A")), &ParagraphStyle::new())
        .expect_err("cycle must return error");
    assert!(matches!(err, CoreError::StyleInheritanceCycle { .. }));
}

#[test]
fn replace_text_handles_fragmented_runs_utf8_and_nested_containers() {
    let mut doc = Document::new();
    let mut section = Section::new(PageSetup::a4());

    // Header with placeholder.
    let mut header = HeaderFooter::new();
    header.push_block(Block::Paragraph(Paragraph::from_text("Doc: {{ORG}}")));
    section.header = Some(header);

    // Body paragraph with placeholder split across 3 runs and UTF-8 characters.
    let bold_style = TextStyle::bold();
    let italic_style = TextStyle::italic();
    section.push_paragraph(
        Paragraph::new()
            .with_run(TextRun::new("Atenção, "))
            .with_run(TextRun::new("{{CLI").with_style(bold_style.clone()))
            .with_run(TextRun::new("EN").with_style(italic_style))
            .with_run(TextRun::new("TE}}!").with_style(bold_style.clone()))
            .with_inline(Inline::Link(Link::new(
                "https://example.com",
                "Portal {{ORG}}",
            ))),
    );

    // Table with placeholder.
    let mut table = Table::new();
    let mut row = TableRow::new();
    row.push_cell(TableCell::from_text("Contratante: {{CLIENTE}}"));
    table.push_row(row);
    section.push_table(table);

    // List with placeholder.
    let mut list = List::new(ListKind::Unordered);
    list.push_item(ListItem::from_text("Item para {{CLIENTE}}"));
    section.push_list(list);

    doc.push_section(section);

    // Empty pattern is a no-op.
    assert_eq!(doc.replace_text("", "ignored"), 0);

    let replaced_client = doc.replace_text("{{CLIENTE}}", "João Silva");
    assert_eq!(replaced_client, 3);

    let replaced_org = doc.replace_text("{{ORG}}", "OxDoc SA");
    assert_eq!(replaced_org, 2);

    // Verify paragraph text and preserved style of first run in match.
    let first_para = doc.paragraphs().next().expect("paragraph exists");
    assert_eq!(
        first_para.plain_text(),
        "Atenção, João Silva!Portal OxDoc SA"
    );

    // The replacement "João Silva" inherited bold_style from "{{CLI" and merged with "!" (also bold_style).
    match &first_para.inlines[1] {
        Inline::TextRun(run) => {
            assert_eq!(run.text, "João Silva!");
            assert_eq!(run.style, bold_style);
        }
        other => panic!("expected TextRun, got {other:?}"),
    }

    // Header updated.
    let header_text = match &doc.sections[0].header.as_ref().unwrap().blocks[0] {
        Block::Paragraph(p) => p.plain_text(),
        _ => panic!("expected paragraph in header"),
    };
    assert_eq!(header_text, "Doc: OxDoc SA");

    // Table and list updated.
    let all_matching = doc.find_paragraphs(|p| p.plain_text().contains("João Silva"));
    assert_eq!(all_matching.len(), 3);
}

#[test]
fn resources_share_bytes_without_copying() {
    let mut doc = Document::new();
    let raw: Arc<[u8]> = Arc::from(vec![0x89, 0x50, 0x4E, 0x47]);
    let id = doc.resources.insert_image_with_metadata(
        ImageFormat::Png,
        Arc::clone(&raw),
        Some(100),
        Some(50),
        Some("logo.png".into()),
    );

    let stored = doc.resources.get_image(id).expect("image exists");
    assert!(Arc::ptr_eq(&stored.bytes, &raw));
    assert_eq!(stored.format.mime_type(), "image/png");
    assert_eq!(stored.width_px, Some(100));
    assert_eq!(stored.height_px, Some(50));
}

#[test]
fn validation_catches_structural_errors() {
    let mut doc = Document::new();
    doc.stylesheet
        .insert(Style::new("LoopA", "LoopA").based_on("LoopB"));
    doc.stylesheet
        .insert(Style::new("LoopB", "LoopB").based_on("LoopA"));

    let mut section =
        Section::new(PageSetup::letter().with_margins(Margins::uniform(Pt::new(500.0))));
    section.push_paragraph(
        Paragraph::from_text("hello")
            .with_style_id("NonExistentStyle")
            .with_inline(Inline::Image(InlineImage {
                resource_id: ResourceId(999),
                width: Some(Pt::new(-5.0)),
                height: None,
                alt_text: None,
            })),
    );
    section.push_block(Block::Image(ImageBlock {
        resource_id: ResourceId(888),
        width: Some(Pt::new(0.0)),
        height: Some(Pt::new(20.0)),
        alt_text: None,
        alignment: Some(Alignment::Center),
    }));

    let mut table = Table::new();
    table.style.borders = Borders::all(Border::new(Pt::new(0.5), Color::BLACK));
    let mut row = TableRow::new();
    row.push_cell(TableCell::new().with_col_span(0));
    table.push_row(row);
    section.push_table(table);

    doc.push_section(section);

    let errors = doc.validate_all();
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, CoreError::StyleInheritanceCycle { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, CoreError::InvalidPageSetup { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, CoreError::MissingStyle { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, CoreError::MissingResource { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, CoreError::InvalidDimension { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, CoreError::InvalidTableStructure { .. }))
    );
    assert!(doc.validate().is_err());
}

#[test]
fn diagnostics_collect_warnings_and_info() {
    let mut diags = Diagnostics::new();
    assert!(diags.is_empty());
    assert!(!diags.has_warnings());

    diags.info(
        DiagnosticCode::FontSubstituted,
        "Substituted Arial with Liberation Sans",
    );
    assert!(!diags.has_warnings());

    diags.push(
        Diagnostic::warning(
            DiagnosticCode::UnsupportedOoxmlElement,
            "SmartArt diagram is not supported",
        )
        .with_location("word/document.xml:42"),
    );

    assert!(diags.has_warnings());
    assert_eq!(diags.len(), 2);
    assert_eq!(diags.as_slice()[1].level, DiagnosticLevel::Warning);
    assert!(
        diags.as_slice()[1]
            .to_string()
            .contains("word/document.xml:42")
    );
}

#[test]
fn page_setup_landscape_swaps_dimensions() {
    let a4_land = PageSetup::a4().landscape();
    assert_eq!(a4_land.orientation, Orientation::Landscape);
    assert!(a4_land.width > a4_land.height);
    assert!(a4_land.content_width().is_positive());
    assert!(a4_land.content_height().is_positive());
}

#[test]
fn fluent_dialect_builds_valid_document_and_readable_summary() {
    let mut doc = Document::a4()
        .title("Guia Rápido")
        .author("quildoc")
        .header_text("Topo")
        .footer_text("Base")
        .heading("Introdução")
        .rich_paragraph(|p| p.text("Olá, ").bold("{{NOME}}").text("!"))
        .bullet_list(["Simples", "Intuitivo"])
        .numbered_list(["Ler", "Editar"])
        .table_with_header(["Col A", "Col B"], [["1", "2"]])
        .page_break();

    assert_eq!(doc.replace_text("{{NOME}}", "Rust"), 1);
    doc.validate().expect("fluent document should validate");

    let summary = doc.summary();
    assert!(summary.contains("Guia Rápido"));
    assert!(summary.contains("Olá, Rust!"));
    assert!(summary.contains("Table (2 rows"));
    assert!(summary.contains("PageBreak"));
}
