//! Benchmark reproduzível do `quildoc` (RNF-002).
//!
//! Execute em modo release:
//! ```bash
//! cargo run --release -p quildoc --example benchmark
//! ```

use std::fmt::Write as _;
use std::io::{Cursor, Write};
use std::time::Instant;

use quildoc::prelude::*;

fn build_10_page_document() -> Document {
    let mut doc = Document::a4()
        .title("Benchmark 10 Páginas")
        .author("quildoc bench")
        .header_text("quildoc — Benchmark {{ANO}}")
        .footer_text("Página {{PAGE}} de {{PAGES}}");

    for page in 1..=10 {
        if page > 1 {
            doc = doc.page_break();
        }
        doc = doc
            .heading(format!("Seção {page} — Relatório {{CLIENTE}}"))
            .paragraph(
                "Este parágrafo simula conteúdo de negócio com texto suficiente para exercitar \
                 quebra automática de linha, resolução de estilos, serialização OOXML e emissão \
                 de PDF 1.7 sem ferramentas externas.",
            )
            .bullet_list([
                "Processamento determinístico em Rust seguro",
                "Zero dependências nativas C/C++",
                "Suporte a DOCX, XLSX e PDF",
            ])
            .table_with_header(
                ["Código", "Descrição", "Valor"],
                [
                    [
                        format!("P{page}-01"),
                        "Serviço A".into(),
                        "R$ 1.200,00".into(),
                    ],
                    [
                        format!("P{page}-02"),
                        "Serviço B".into(),
                        "R$ 2.400,00".into(),
                    ],
                    [
                        format!("P{page}-03"),
                        "Serviço C".into(),
                        "R$ 3.600,00".into(),
                    ],
                ],
            );
    }

    doc
}

fn build_large_xlsx(row_count: u32) -> Vec<u8> {
    let mut sheet_xml = String::with_capacity(row_count as usize * 90);
    sheet_xml.push_str(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for r in 1..=row_count {
        let _ = write!(
            sheet_xml,
            r#"<row r="{r}"><c r="A{r}"><v>{r}</v></c><c r="B{r}"><v>{:.2}</v></c><c r="C{r}" t="b"><v>1</v></c><c r="D{r}" t="inlineStr"><is><t>Item-{r}</t></is></c><c r="E{r}"><v>{}</v></c></row>"#,
            f64::from(r) * 1.5,
            r * 10
        );
    }
    sheet_xml.push_str("</sheetData></worksheet>");

    let root_rels = br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let wb_xml = br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Dados" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let wb_rels = br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in [
            ("_rels/.rels", root_rels.as_slice()),
            ("xl/workbook.xml", wb_xml.as_slice()),
            ("xl/_rels/workbook.xml.rels", wb_rels.as_slice()),
            ("xl/worksheets/sheet1.xml", sheet_xml.as_bytes()),
        ] {
            writer.start_file(name, opts).expect("zip start");
            writer.write_all(data).expect("zip write");
        }
        writer.finish().expect("zip finish");
    }
    cursor.into_inner()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== quildoc reproducible benchmark ===");
    println!(
        "OS: {} | Arch: {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );

    // 1) 10-page DOCX write -> read -> replace -> layout -> PDF
    let doc = build_10_page_document();

    let t0 = Instant::now();
    let docx_bytes = quildoc::to_docx_bytes(&doc)?;
    let write_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let mut parsed = quildoc::read_docx_bytes(&docx_bytes)?;
    let read_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let t2 = Instant::now();
    let replacements = parsed.replace_text("{{CLIENTE}}", "Acme Tecnologia Ltda")
        + parsed.replace_text("{{ANO}}", "2026");
    let replace_ms = t2.elapsed().as_secs_f64() * 1000.0;

    let fonts = FontRegistry::new();
    let t3 = Instant::now();
    let layout = LayoutEngine::new(&fonts).layout(&parsed)?;
    let layout_ms = t3.elapsed().as_secs_f64() * 1000.0;

    let t4 = Instant::now();
    let mut diags = Diagnostics::new();
    let pdf_bytes = PdfRenderer::new(&fonts).render_layout(&layout, &parsed, &mut diags)?;
    let pdf_ms = t4.elapsed().as_secs_f64() * 1000.0;

    println!("\n[1] Pipeline 10 páginas (DOCX -> IR -> replace -> Layout -> PDF):");
    println!(
        "  DOCX size:   {} bytes | write: {write_ms:.2} ms | read: {read_ms:.2} ms",
        docx_bytes.len()
    );
    println!("  Replace:     {replacements} ocorrências em {replace_ms:.2} ms");
    println!(
        "  Layout:      {} páginas em {layout_ms:.2} ms",
        layout.pages.len()
    );
    println!(
        "  PDF size:    {} bytes | emit: {pdf_ms:.2} ms",
        pdf_bytes.len()
    );

    // 2) 100,000-row XLSX incremental streaming
    let row_count = 100_000u32;
    let xlsx_bytes = build_large_xlsx(row_count);
    let limits = SecurityLimits {
        max_part_bytes: 64 * 1024 * 1024,
        max_total_uncompressed_bytes: 128 * 1024 * 1024,
        ..SecurityLimits::default()
    };

    let t5 = Instant::now();
    let mut wb = XlsxWorkbook::from_bytes_with_limits(&xlsx_bytes, limits)?;
    let mut streamed_rows = 0u64;
    let mut streamed_cells = 0u64;
    for row_res in wb.stream_sheet("Dados")? {
        let row = row_res?;
        streamed_rows += 1;
        streamed_cells += row.cells.len() as u64;
    }
    let xlsx_secs = t5.elapsed().as_secs_f64();
    #[allow(clippy::cast_precision_loss)]
    let rows_per_sec = streamed_rows as f64 / xlsx_secs.max(1e-6);

    println!("\n[2] XLSX Streaming ({row_count} linhas × 5 colunas):");
    println!("  XLSX size:   {} bytes", xlsx_bytes.len());
    println!(
        "  Streamed:    {streamed_rows} linhas ({streamed_cells} células) em {:.2} ms ({rows_per_sec:.0} linhas/s)",
        xlsx_secs * 1000.0
    );

    Ok(())
}
