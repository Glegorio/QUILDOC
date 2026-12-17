//! Integration and security tests for `quildoc-ooxml` DOCX reading.

use std::io::{Cursor, Write};

use quildoc_ir::{
    Alignment, Block, Color, DiagnosticCode, Document, DocumentReader, DocumentWriter,
    HeaderFooter, ImageBlock, ImageFormat, Inline, LineBreak, Link, List, ListItem, ListKind,
    Orientation, PageSetup, Paragraph, ParagraphStyle, Pt, Section, Style, StyleId, Table,
    TableCell, TableRow, TextRun, TextStyle, UnderlineStyle,
};
use quildoc_ooxml::{DocxReader, DocxWriter, OoxmlError, SecurityLimits};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for &(name, data) in entries {
            writer.start_file(name, options).expect("start zip entry");
            writer.write_all(data).expect("write zip entry");
        }
        writer.finish().expect("finish zip");
    }
    cursor.into_inner()
}

#[allow(clippy::too_many_lines)]
fn sample_rich_docx() -> Vec<u8> {
    let content_types = br#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
</Types>"#;

    let root_rels = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
</Relationships>"#;

    let core_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title>Contrato Exemplo</dc:title>
  <dc:creator>Equipe quildoc</dc:creator>
  <dc:subject>Testes OOXML</dc:subject>
  <dc:language>pt-BR</dc:language>
  <cp:keywords>rust, docx, ooxml</cp:keywords>
</cp:coreProperties>"#;

    let doc_rels = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rIdNum" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/>
  <Relationship Id="rIdLink" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.org" TargetMode="External"/>
  <Relationship Id="rIdImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/logo.png"/>
  <Relationship Id="rIdHdr" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
  <Relationship Id="rIdFtr" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>
</Relationships>"#;

    let styles_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:style w:type="paragraph" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:rPr>
      <w:rFonts w:ascii="Inter"/>
      <w:sz w:val="22"/>
    </w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="Heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:before="240" w:after="120"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="36"/>
      <w:color w:val="1A2B3C"/>
    </w:rPr>
  </w:style>
</w:styles>"#;

    let numbering_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:abstractNum w:abstractNumId="0">
    <w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl>
  </w:abstractNum>
  <w:abstractNum w:abstractNumId="1">
    <w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl>
  </w:abstractNum>
  <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>
  <w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>
</w:numbering>"#;

    let header_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p><w:r><w:t>Cabeçalho Oficial</w:t></w:r></w:p>
</w:hdr>"#
        .as_bytes();

    let footer_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p><w:r><w:t>Rodapé Oficial</w:t></w:r></w:p>
</w:ftr>"#
        .as_bytes();

    let document_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
            xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body>
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Título Principal</w:t></w:r>
    </w:p>
    <w:p>
      <w:r>
        <w:rPr><w:b/><w:i/><w:u w:val="single"/><w:color w:val="FF0000"/></w:rPr>
        <w:t>Texto formatado</w:t>
      </w:r>
      <w:r><w:br/><w:t>Segunda linha</w:t></w:r>
      <w:hyperlink r:id="rIdLink"><w:r><w:t>Site</w:t></w:r></w:hyperlink>
      <w:r>
        <w:drawing>
          <wp:inline>
            <wp:extent cx="1270000" cy="635000"/>
            <wp:docPr id="1" name="Logo" descr="Logo da empresa"/>
            <a:graphic><a:graphicData><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
              <pic:blipFill><a:blip r:embed="rIdImg"/></pic:blipFill>
            </pic:pic></a:graphicData></a:graphic>
          </wp:inline>
        </w:drawing>
      </w:r>
    </w:p>
    <w:p>
      <w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>
      <w:r><w:t>Bullet A</w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr>
      <w:r><w:t>Bullet B</w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr>
      <w:r><w:t>Passo 1</w:t></w:r>
    </w:p>
    <w:tbl>
      <w:tblGrid><w:gridCol w:w="2880"/><w:gridCol w:w="2880"/></w:tblGrid>
      <w:tr>
        <w:trPr><w:tblHeader/></w:trPr>
        <w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>Cabeçalho Mesclado</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p><w:r><w:t>Grupo</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>Linha 1</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc>
        <w:tc><w:p><w:r><w:t>Linha 2</w:t></w:r></w:p></w:tc>
      </w:tr>
    </w:tbl>
    <w:p><m:oMath/></w:p>
    <w:p><w:r><w:br w:type="page"/></w:r></w:p>
    <w:sectPr>
      <w:headerReference w:type="default" r:id="rIdHdr"/>
      <w:footerReference w:type="default" r:id="rIdFtr"/>
      <w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/>
      <w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/>
    </w:sectPr>
  </w:body>
</w:document>"#
        .as_bytes();

    let fake_png: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

    build_zip(&[
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", root_rels),
        ("docProps/core.xml", core_xml),
        ("word/_rels/document.xml.rels", doc_rels),
        ("word/styles.xml", styles_xml),
        ("word/numbering.xml", numbering_xml),
        ("word/header1.xml", header_xml),
        ("word/footer1.xml", footer_xml),
        ("word/document.xml", document_xml),
        ("word/media/logo.png", fake_png),
    ])
}

#[test]
fn reads_rich_docx_into_valid_document_ir() {
    let bytes = sample_rich_docx();
    let output = DocxReader::read_bytes(&bytes).expect("DOCX should parse");
    let doc = output.document;

    // Validate structural integrity of parsed IR.
    doc.validate()
        .expect("parsed document should be structurally valid");

    // Metadata.
    assert_eq!(doc.metadata.title.as_deref(), Some("Contrato Exemplo"));
    assert_eq!(doc.metadata.author.as_deref(), Some("Equipe quildoc"));
    assert_eq!(doc.metadata.language.as_deref(), Some("pt-BR"));
    assert_eq!(doc.metadata.keywords, vec!["rust", "docx", "ooxml"]);

    // Stylesheet inheritance resolved.
    let h1 = doc
        .stylesheet
        .resolve_paragraph_style(
            Some(&StyleId::from("Heading1")),
            &quildoc_ir::ParagraphStyle::new(),
        )
        .expect("Heading1 resolves");
    assert_eq!(h1.alignment, Alignment::Center);
    assert_eq!(h1.text.font_family, "Inter");
    assert_eq!(h1.text.font_size, Pt::new(18.0));
    assert!(h1.text.bold);
    assert_eq!(h1.text.color, Color::rgb(0x1A, 0x2B, 0x3C));

    // Section page setup, header, footer.
    let section = &doc.sections[0];
    assert_eq!(section.page_setup.orientation, Orientation::Landscape);
    assert_eq!(section.page_setup.margins.top, Pt::new(72.0));
    assert!(section.header.is_some());
    assert!(section.footer.is_some());

    // Formatting, hyperlink, and image in second paragraph.
    let Block::Paragraph(p2) = &section.blocks[1] else {
        panic!("expected second block to be Paragraph");
    };
    let Inline::TextRun(r0) = &p2.inlines[0] else {
        panic!("expected TextRun");
    };
    assert_eq!(r0.text, "Texto formatado");
    assert_eq!(r0.style.bold, Some(true));
    assert_eq!(r0.style.italic, Some(true));
    assert_eq!(r0.style.underline, Some(UnderlineStyle::Single));
    assert_eq!(r0.style.color, Some(Color::rgb(255, 0, 0)));

    assert!(p2.inlines.iter().any(|i| matches!(i, Inline::LineBreak(_))));
    assert!(p2.inlines.iter().any(|i| matches!(
        i,
        Inline::Link(link) if link.target == "https://example.org"
    )));
    let img_inline = p2
        .inlines
        .iter()
        .find_map(|i| match i {
            Inline::Image(img) => Some(img),
            _ => None,
        })
        .expect("embedded image should be parsed");
    assert_eq!(img_inline.width, Some(Pt::new(100.0)));
    assert_eq!(img_inline.height, Some(Pt::new(50.0)));
    assert_eq!(img_inline.alt_text.as_deref(), Some("Logo da empresa"));
    let stored_img = doc
        .resources
        .get_image(img_inline.resource_id)
        .expect("image resource stored");
    assert_eq!(stored_img.format, ImageFormat::Png);

    // Lists grouped by kind (2 unordered bullets, then 1 ordered item).
    let Block::List(unordered) = &section.blocks[2] else {
        panic!("expected unordered List");
    };
    assert_eq!(unordered.kind, ListKind::Unordered);
    assert_eq!(unordered.items.len(), 2);
    assert_eq!(unordered.items[1].level, 1);

    let Block::List(ordered) = &section.blocks[3] else {
        panic!("expected ordered List");
    };
    assert_eq!(ordered.kind, ListKind::Ordered);
    assert_eq!(ordered.items.len(), 1);

    // Table with header, gridSpan, and vMerge -> row_span.
    let Block::Table(table) = &section.blocks[4] else {
        panic!("expected Table");
    };
    assert_eq!(table.column_widths, vec![Pt::new(144.0), Pt::new(144.0)]);
    assert!(table.rows[0].is_header);
    assert_eq!(table.rows[0].cells[0].col_span, 2);
    assert_eq!(table.rows[1].cells[0].row_span, 2);
    assert_eq!(table.rows[2].cells.len(), 1);

    // Page break parsed.
    assert!(section.blocks.iter().any(|b| matches!(b, Block::PageBreak)));

    // Unsupported <m:oMath> emitted a non-fatal warning diagnostic.
    assert!(output.diagnostics.has_warnings());
    assert!(
        output
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::UnsupportedOoxmlElement)
    );
}

#[test]
fn sequential_document_reader_trait_works() {
    let bytes = sample_rich_docx();
    let output = DocxReader::read(Cursor::new(bytes)).expect("DocumentReader::read should work");
    assert_eq!(
        output.document.metadata.title.as_deref(),
        Some("Contrato Exemplo")
    );
}

#[test]
fn rejects_path_traversal_in_zip_entries() {
    let bad_zip = build_zip(&[("../evil.xml", b"<root/>")]);
    let err = DocxReader::read_bytes(&bad_zip).expect_err("path traversal must fail");
    assert!(matches!(err, OoxmlError::InvalidPath { .. }));
}

#[test]
fn rejects_zip_bomb_by_compression_ratio() {
    // 2 MiB of zeros compresses down to ~2 KiB (> 500x ratio).
    let payload = vec![b'A'; 2 * 1024 * 1024];
    let bomb_zip = build_zip(&[("word/document.xml", &payload)]);

    let err = DocxReader::read_bytes(&bomb_zip).expect_err("ZIP bomb must be rejected");
    assert!(matches!(
        err,
        OoxmlError::SecurityLimitExceeded {
            limit: "max_compression_ratio",
            ..
        }
    ));
}

#[test]
fn rejects_part_exceeding_max_part_bytes() {
    let payload = vec![b' '; 2048];
    let zip = build_zip(&[("word/document.xml", &payload)]);
    let limits = SecurityLimits {
        max_part_bytes: 512,
        ..SecurityLimits::default()
    };

    let err =
        DocxReader::read_bytes_with_limits(&zip, limits).expect_err("part limit must trigger");
    assert!(matches!(
        err,
        OoxmlError::SecurityLimitExceeded {
            limit: "max_part_bytes",
            ..
        }
    ));
}

#[test]
fn rejects_excessive_xml_nesting_depth() {
    let mut xml = String::from("<w:document><w:body>");
    for _ in 0..40 {
        xml.push_str("<a>");
    }
    for _ in 0..40 {
        xml.push_str("</a>");
    }
    xml.push_str("</w:body></w:document>");

    let zip = build_zip(&[("word/document.xml", xml.as_bytes())]);
    let limits = SecurityLimits {
        max_xml_depth: 16,
        ..SecurityLimits::default()
    };

    let err =
        DocxReader::read_bytes_with_limits(&zip, limits).expect_err("XML depth limit must trigger");
    assert!(matches!(
        err,
        OoxmlError::SecurityLimitExceeded {
            limit: "max_xml_depth",
            ..
        }
    ));
}

#[test]
fn docx_writer_round_trips_rich_document() {
    let mut doc = Document::new();
    doc.metadata.title = Some("Relatório Anual".into());
    doc.metadata.author = Some("quildoc".into());
    doc.metadata.language = Some("pt-BR".into());
    doc.metadata.keywords = vec!["relatorio".into(), "rust".into()];

    doc.stylesheet.insert(
        Style::new("Normal", "Normal").with_text(
            TextStyle::new()
                .with_font_family("Inter")
                .with_font_size(Pt::new(11.0)),
        ),
    );
    doc.stylesheet.insert(
        Style::new("Title", "Title")
            .based_on("Normal")
            .with_paragraph(ParagraphStyle::new().with_alignment(Alignment::Center))
            .with_text(
                TextStyle::new()
                    .with_font_size(Pt::new(18.0))
                    .with_bold(true),
            ),
    );

    let img_id = doc.resources.insert_image(
        ImageFormat::Png,
        vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A],
    );

    let mut section = Section::new(PageSetup::a4().landscape());
    let mut header = HeaderFooter::new();
    header.push_block(Block::Paragraph(Paragraph::from_text("Confidencial")));
    section.header = Some(header);

    section.push_paragraph(Paragraph::from_text("Relatório 2026").with_style_id("Title"));
    section.push_paragraph(
        Paragraph::new()
            .with_style_id("Normal")
            .with_run(TextRun::new("Negrito").with_style(TextStyle::bold()))
            .with_inline(Inline::LineBreak(LineBreak))
            .with_inline(Inline::Link(Link::new("https://rust-lang.org", "Rust"))),
    );

    let mut list = List::new(ListKind::Ordered);
    list.push_item(ListItem::from_text("Primeiro item"));
    list.push_item(ListItem::from_text("Subitem").with_level(1));
    section.push_list(list);

    let mut table = Table::new();
    table.column_widths = vec![Pt::new(120.0), Pt::new(180.0)];
    table.push_row(TableRow::header(vec![
        TableCell::from_text("Cabeçalho").with_col_span(2),
    ]));
    let mut r1 = TableRow::new();
    r1.push_cell(TableCell::from_text("Grupo").with_row_span(2));
    r1.push_cell(TableCell::from_text("Valor A"));
    table.push_row(r1);
    let mut r2 = TableRow::new();
    r2.push_cell(TableCell::from_text("Valor B"));
    table.push_row(r2);
    section.push_table(table);

    section.push_block(Block::Image(ImageBlock {
        resource_id: img_id,
        width: Some(Pt::new(80.0)),
        height: Some(Pt::new(40.0)),
        alt_text: Some("Logo".into()),
        alignment: Some(Alignment::Center),
    }));
    section.push_block(Block::PageBreak);

    doc.push_section(section);

    // Write via DocumentWriter trait (sequential Vec<u8> sink) and re-read via DocxReader.
    let mut bytes = Vec::new();
    let write_diags = DocxWriter::write(&doc, &mut bytes).expect("DOCX write succeeds");
    assert!(!write_diags.has_warnings());

    let parsed = DocxReader::read_bytes(&bytes).expect("written DOCX re-opens cleanly");
    let rt = parsed.document;
    rt.validate().expect("round-tripped document validates");

    assert_eq!(rt.metadata.title.as_deref(), Some("Relatório Anual"));
    assert_eq!(rt.metadata.author.as_deref(), Some("quildoc"));
    assert_eq!(
        rt.sections[0].page_setup.orientation,
        Orientation::Landscape
    );
    assert!(rt.sections[0].header.is_some());
    assert_eq!(rt.resources.len(), 1);

    let tables: Vec<_> = rt.tables().collect();
    assert_eq!(tables.len(), 1);
    assert!(tables[0].rows[0].is_header);
    assert_eq!(tables[0].rows[0].cells[0].col_span, 2);
    assert_eq!(tables[0].rows[1].cells[0].row_span, 2);
    assert_eq!(tables[0].rows[2].cells.len(), 1);

    assert!(rt.plain_text().contains("Relatório 2026"));
    assert!(rt.plain_text().contains("Primeiro item"));
    assert!(rt.plain_text().contains("Valor B"));
}
