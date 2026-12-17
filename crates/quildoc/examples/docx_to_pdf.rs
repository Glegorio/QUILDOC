//! Fluxo completo fim a fim:
//! Criar template -> serializar DOCX -> ler DOCX -> substituir placeholders -> gerar PDF.

use quildoc::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Criar um template DOCX em memória
    let template = Document::a4()
        .title("Contrato de Prestação de Serviços")
        .author("Equipe quildoc")
        .header_text("Confidencial — Contrato {{NUMERO}}")
        .footer_text("Página {{PAGE}} de {{PAGES}}")
        .heading("Contrato nº {{NUMERO}}")
        .rich_paragraph(|p| {
            p.text("Contratante: ")
                .bold("{{CLIENTE}}")
                .line_break()
                .text("Portal: ")
                .link("https://example.org", "https://example.org")
        })
        .bullet_list(["Entrega digital imediata", "Sem dependências nativas"])
        .table_with_header(
            ["Serviço", "Valor"],
            [
                ["Licença Enterprise", "R$ 2.400,00"],
                ["Suporte 24x7", "Incluso"],
            ],
        );

    let docx_bytes = quildoc::to_docx_bytes(&template)?;

    // 2. Ler o DOCX e substituir placeholders
    let mut doc = quildoc::read_docx_bytes(&docx_bytes)?;
    doc.replace_text("{{NUMERO}}", "2026-0042");
    doc.replace_text("{{CLIENTE}}", "Acme Tecnologia Ltda");

    // 3. Gerar PDF (zero-config ou com FontRegistry customizado)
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
