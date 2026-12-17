//! Exemplo de fluxo completo de template DOCX:
//! criar -> serializar em `.docx` -> abrir -> substituir placeholders -> validar.

use quildoc::prelude::*;

fn main() -> Result<(), OoxmlError> {
    // 1. Criar um documento template em poucas linhas
    let template = Document::a4()
        .title("Contrato de Prestação de Serviços")
        .heading("Contrato — {{CLIENTE}}")
        .rich_paragraph(|p| {
            p.text("Contratante: ")
                .bold("{{CLIENTE}}")
                .line_break()
                .text("Vigência: ")
                .italic("{{VIGENCIA}}")
        })
        .numbered_list([
            "Objeto do contrato",
            "Valores e pagamento",
            "Confidencialidade",
        ]);

    // 2. Serializar para bytes `.docx` (ou usar `quildoc::write_docx(&template, "template.docx")?`)
    let docx_bytes = quildoc::to_docx_bytes(&template)?;
    println!("DOCX gerado: {} bytes", docx_bytes.len());

    // 3. Abrir o `.docx` (ou `quildoc::read_docx("template.docx")?`) e preencher placeholders
    let mut contrato = quildoc::read_docx_bytes(&docx_bytes)?;
    contrato.replace_text("{{CLIENTE}}", "Acme Tecnologia Ltda");
    contrato.replace_text("{{VIGENCIA}}", "12 meses");

    // 4. Validar e inspecionar de forma legível para debug
    contrato.validate()?;
    println!("\n{}", contrato.summary());

    Ok(())
}
