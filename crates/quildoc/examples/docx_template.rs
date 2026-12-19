//! Exemplo de fluxo completo de template DOCX:
//! criar -> serializar em `.docx` -> abrir -> preencher template -> validar.

use quildoc::prelude::*;

fn main() -> Result<(), QuildocError> {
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

    let docx_bytes = quildoc::to_docx_bytes(&template)?;
    println!("DOCX gerado: {} bytes", docx_bytes.len());

    let mut contrato = quildoc::read_docx_bytes(&docx_bytes)?;
    contrato.replace_all(&[
        ("{{CLIENTE}}", "Acme Tecnologia Ltda"),
        ("{{VIGENCIA}}", "12 meses"),
    ]);

    contrato.validate()?;
    println!("\n{}", contrato.summary());
    Ok(())
}
