//! Exemplo básico do dialeto fluente do `quildoc`:
//! criar um documento, substituir placeholders, validar e inspecionar com `summary()`.

use quildoc::prelude::*;

fn main() -> Result<(), CoreError> {
    let mut doc = Document::a4()
        .title("Proposta Comercial")
        .author("Equipe quildoc")
        .language("pt-BR")
        .header_text("Confidencial — Proposta {{ANO}}")
        .heading("Proposta para {{CLIENTE}}")
        .rich_paragraph(|p| {
            p.text("Preparado especialmente para ")
                .bold("{{CLIENTE}}")
                .text(". Consulte mais detalhes no ")
                .link("https://example.org", "portal do cliente")
                .text(".")
        })
        .bullet_list(["Entrega imediata", "Suporte técnico dedicado"])
        .table_with_header(
            ["Item", "Valor"],
            [["Licença Anual", "R$ 1.200,00"], ["Implantação", "Inclusa"]],
        );

    let substituicoes = doc.replace_text("{{CLIENTE}}", "Acme Tecnologia Ltda");
    doc.replace_text("{{ANO}}", "2026");

    doc.validate()?;

    println!("Substituições de cliente: {substituicoes}\n");
    println!("{}", doc.summary());
    Ok(())
}
