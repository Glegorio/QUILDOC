//! Fluxo completo fim a fim com o dialeto `v0.4.0`:
//! Criar template estilizado -> DOCX -> preencher placeholders -> gerar PDF 1.7.

use quildoc::prelude::*;

fn main() -> Result<(), QuildocError> {
    let template = Document::a4()
        .title("Contrato de Prestação de Serviços")
        .author("Equipe quildoc")
        .watermark("CONFIDENCIAL")
        .header("Confidencial — Contrato {{NUMERO}}")
        .footer("Página {{PAGE}} de {{PAGES}}")
        .heading("Contrato nº {{NUMERO}}")
        .rich_paragraph(|p| {
            p.text("Contratante: ")
                .bold("{{CLIENTE}}")
                .line_break()
                .text("Portal: ")
                .link("https://example.org", "https://example.org")
        })
        .bullet_list(["Entrega digital imediata", "Sem dependências nativas"])
        .table(|t| {
            t.header(["Serviço", "Valor"])
                .row(["Licença Enterprise", "R$ 2.400,00"])
                .row(["Suporte 24x7", "Incluso"])
                .header_bg("#1E293B")
                .striped("#F1F5F9")
        });

    let docx_bytes = quildoc::to_docx_bytes(&template)?;

    let mut doc = quildoc::read_docx_bytes(&docx_bytes)?;
    doc.replace_all(&[
        ("{{NUMERO}}", "2026-0042"),
        ("{{CLIENTE}}", "Acme Tecnologia Ltda"),
    ]);

    let pdf_bytes = quildoc::to_pdf_default(&doc)?;
    assert!(pdf_bytes.starts_with(b"%PDF-1.7"));

    println!(
        "DOCX: {} bytes | PDF: {} bytes",
        docx_bytes.len(),
        pdf_bytes.len()
    );
    println!("\n{}", doc.summary());
    Ok(())
}
