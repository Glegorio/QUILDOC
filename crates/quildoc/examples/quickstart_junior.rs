//! Exemplo completo do "Modo Python" (`v0.4.0`) — Regra dos 5 Minutos:
//! Documento com marca d'água, SVG proporcional, Sumário, tabela estilizada,
//! template estruturado, exportação multi-formato e planilha XLSX.

use quildoc::prelude::*;

fn main() -> Result<(), QuildocError> {
    let logo_svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 80">
        <rect x="0" y="0" width="300" height="80" fill="#7C3AED"/>
        <circle cx="40" cy="40" r="22" fill="#FFFFFF"/>
    </svg>"##;

    let mut doc = Document::a4()
        .title("Proposta — {{CLIENTE}}")
        .watermark("RASCUNHO")
        .first_header("CAPA — PROPOSTA COMERCIAL")
        .header("Proposta {{CLIENTE}} · Página {{PAGE}} de {{PAGES}}")
        .footer("Gerado com quildoc v0.4.0")
        .image_bytes(logo_svg.as_slice(), 160.0)?
        .toc("Sumário")
        .heading("1. Apresentação")
        .justified("Proposta técnica para {{CLIENTE}} em Rust puro, sem binários externos.")
        .table(|t| {
            t.header(["Serviço", "Qtd", "Valor"])
                .row(["{{#each ITENS}}{{NOME}}", "{{QTD}}", "{{VALOR}}{{/each}}"])
                .styled_row(|r| {
                    r.cell("Total")
                        .bold()
                        .bg("#FEF3C7")
                        .cell("R$ 7.300,00")
                        .col_span(2)
                        .align(Alignment::Right)
                })
                .header_bg("#1E293B")
                .striped("#F1F5F9")
                .padding(6.0)
                .borders(0.5, "#CBD5E1")
        });

    let ctx = TemplateContext::new()
        .set("CLIENTE", "Acme Tecnologia Ltda")
        .list(
            "ITENS",
            [
                [("NOME", "Licença Pro"), ("QTD", "2"), ("VALOR", "R$ 4.800")],
                [("NOME", "Implantação"), ("QTD", "1"), ("VALOR", "R$ 2.500")],
            ],
        );
    let report = doc.apply_template(&ctx);

    let pdf_bytes = quildoc::to_pdf_default(&doc)?;
    let md = quildoc::to_markdown(&doc);

    let wb = Workbook::new().sheet("Vendas", |s| {
        s.freeze_header(true)
            .header(["Serviço", "Qtd", "Total"])
            .row(("Licença Pro", 2, formula_cached("B2*2400", 4800.0)))
            .row(("Implantação", 1, 2500.0))
    });
    let xlsx_bytes = wb.to_bytes()?;

    println!("Template: {report}");
    println!(
        "PDF: {} bytes | XLSX: {} bytes | Markdown: {} chars",
        pdf_bytes.len(),
        xlsx_bytes.len(),
        md.len()
    );
    Ok(())
}
