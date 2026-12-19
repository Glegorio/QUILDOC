//! Exemplo básico do dialeto simplificado (`v0.4.0`) do `quildoc`:
//! criar um documento com tabela estilizada, substituir placeholders e validar.

use quildoc::prelude::*;

fn main() -> Result<(), CoreError> {
    let mut doc = Document::a4()
        .title("Proposta Comercial")
        .author("Equipe quildoc")
        .language("pt-BR")
        .header("Confidencial — Proposta {{ANO}}")
        .heading("Proposta para {{CLIENTE}}")
        .rich_paragraph(|p| {
            p.text("Preparado especialmente para ")
                .bold("{{CLIENTE}}")
                .text(". Consulte mais detalhes no ")
                .link("https://example.org", "portal do cliente")
                .text(".")
        })
        .bullet_list(["Entrega imediata", "Suporte técnico dedicado"])
        .table(|t| {
            t.header(["Item", "Valor"])
                .row(["Licença Anual", "R$ 1.200,00"])
                .row(["Implantação", "Inclusa"])
                .header_bg("#1E293B")
                .striped("#F1F5F9")
                .padding(6.0)
        });

    let substituicoes =
        doc.replace_all(&[("{{CLIENTE}}", "Acme Tecnologia Ltda"), ("{{ANO}}", "2026")]);

    doc.validate()?;

    println!("Substituições realizadas: {substituicoes}\n");
    println!("{}", doc.summary());
    Ok(())
}
