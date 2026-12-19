# Plano Completo de Simplificação da API (`quildoc` — Camada "Modo Python")

> **Objetivo:** transformar o `quildoc` na biblioteca de documentos mais simples e intuitiva do ecossistema Rust — onde um desenvolvedor **Júnior** consegue ser produtivo nos primeiros **5 minutos** — mantendo 100% do poder, segurança (`#![forbid(unsafe_code)]`) e controle de baixo nível na Camada 2.
>
> **Regra permanente vinculada:** [docs/dx-rules.md](dx-rules.md).

---

## 1. Comparação Antes vs. Depois (O Norte do Projeto)

### Antes (`v0.3.0` atual — ~45 linhas com bastante cerimônia)
```rust
let mut tabela = Table::new()
    .with_header_background(Color::rgb(30, 41, 59))
    .striped(Color::rgb(241, 245, 249));
tabela.push_row(TableRow::header(vec![
    TableCell::from_text("Serviço"),
    TableCell::from_text("Qtd"),
    TableCell::from_text("Valor"),
]));
tabela.push_row(TableRow {
    is_header: false,
    cells: vec![
        TableCell::from_text("{{#each ITENS}}{{NOME}}"),
        TableCell::from_text("{{QTD}}"),
        TableCell::from_text("{{VALOR}}{{/each}}"),
    ],
});

let mut doc = Document::a4()
    .watermark("RASCUNHO")
    .image_block_proportional(ImageFormat::Svg, bytes, Some(Pt::new(180.0)), None, "Logo")
    .table_of_contents("Sumário")
    .add_table(tabela);

let ctx = TemplateContext::new()
    .set("CLIENTE", "Acme")
    .flag("DESCONTO", true)
    .list("ITENS", [[("NOME", "Licença"), ("QTD", "2"), ("VALOR", "R$ 4.800")]]);
doc.apply_template(&ctx);

quildoc::write_docx(&doc, "saida/proposta.docx")?;
quildoc::write_pdf_bundled(&doc, "saida/proposta.pdf")?;
std::fs::write("saida/proposta.html", quildoc::to_html(&doc))?;
```

### Depois (Meta do Plano — ~18 linhas, leitura quase Python!)
```rust
use quildoc::prelude::*;

let mut doc = Document::a4()
    .watermark("RASCUNHO")
    .image_file("logo.svg", 180.0)?
    .toc("Sumário")
    .heading("Proposta para {{CLIENTE}}")
    .table(|t| {
        t.header(["Serviço", "Qtd", "Valor"])
         .row(["{{#each ITENS}}{{NOME}}", "{{QTD}}", "{{VALOR}}{{/each}}"])
         .header_bg("#1E293B")
         .striped("#F1F5F9")
    });

doc.render(&serde_json::json!({
    "CLIENTE": "Acme",
    "DESCONTO": true,
    "ITENS": [{ "NOME": "Licença", "QTD": 2, "VALOR": "R$ 4.800" }]
}))?;

quildoc::save(&doc, "saida/proposta.pdf")?;
quildoc::save(&doc, "saida/proposta.docx")?;
quildoc::save(&doc, "saida/proposta.html")?;
```

---

## 2. Escopo Detalhado por Pilar (6 Fases Enxutas)

### Fase 1 — Conversões Ergonômicas Universais (`quildoc-ir`)
**Problema:** usuários precisam escrever `Color::rgb(...)` e `Pt::new(...)` o tempo todo.
**Solução:**
1. **`impl From<f32> for Pt`** e **`impl From<u16> for Pt`** (e métodos fluentes aceitando `impl Into<Pt>`).
2. **`Color::parse` / `IntoColor` trait** aceitando:
   - `Color` diretamente;
   - `&str` em hex (`"#7C3AED"`, `"#FFF"`, `"7C3AED"`);
   - `(u8, u8, u8)` tupla RGB (ex.: `(30, 41, 59)`).
   - Hex inválido faz fallback seguro ou retorna erro tipado conforme o método (nunca `panic!`).

**Critério de aceitação:** `doc.font_size(14.0)`, `t.striped("#F1F5F9")`, `t.header_bg((30, 41, 59))` compilam sem `Pt::new` nem `Color::rgb`.

---

### Fase 2 — `TableBuilder` Fluente com Closure (`quildoc-ir`)
**Problema:** montar tabelas exige instanciar `Table`, `TableRow`, `TableCell` e chamar `push_row(TableRow { is_header: false, cells: vec![...] })`.
**Solução:**
Criar `TableBuilder` (espelhando a simplicidade de `SheetBuilder` do XLSX) e expor `Document::table(|t| ...)`:
```rust
doc.table(|t| {
    t.header(["Produto", "Qtd", "Total"])
     .row(["Licença", "2", "R$ 2.400"])
     .row(["Suporte", "1", "R$ 600"])
     .header_bg("#1E293B")
     .striped("#F1F5F9")
     .padding(6.0)
     .borders(0.5, "#CBD5E1")
})
```
E para células customizadas sem sair do fluxo:
```rust
t.styled_row(|r| {
    r.cell("Total").bg("#FEF3C7").valign(VerticalAlignment::Middle)
     .cell("R$ 3.000").col_span(2)
})
```

**Critério de aceitação:** zero necessidade de construir `TableRow` ou `TableCell::from_text` manualmente em casos comuns.

---

### Fase 3 — `doc.render(&qualquer_struct_ou_json)` (`quildoc-ir`, feature `serde`)
**Problema:** montar `TemplateContext::new().list("ITENS", [[("K", "V")]])` é verboso e propenso a erros de sintaxe.
**Solução:**
1. Implementar `TemplateContext::from_serialize<T: serde::Serialize>(value: &T) -> Result<Self, CoreError>` (ou usando um `Serializer` leve/JSON `Value` atrás da feature `serde` — sem adicionar dependências quando `serde` está desligado!):
   - Campos string/número/booleano viram variáveis `{{KEY}}` e flags `{{#if KEY}}` automaticamente!
   - Arrays de objetos viram listas para `{{#each KEY}}` automaticamente!
2. Expor direto no `Document`:
   ```rust
   doc.render(&minha_struct)?;
   ```
3. Manter `TemplateContext` manual disponível para quem usa `quildoc-ir` sem `serde` (0 dependências).

**Critério de aceitação:** passar uma `#[derive(Serialize)] struct Proposta` ou `serde_json::json!({...})` preenche variáveis, condicionais e linhas dinâmicas de tabela em **1 linha**.

---

### Fase 4 — Imagens em 1 Linha (`doc.image_file` / `doc.image_bytes`)
**Problema:** `image_block_proportional(ImageFormat::Svg, bytes, Some(Pt::new(180.0)), None, "Logo")` tem 5 argumentos e `Option<Pt>` explícitos.
**Solução:**
1. Detecção automática de formato por **magic bytes** (`\x89PNG`, `\xFF\xD8`, `RIFF....WEBP`, `<svg`) + fallback por extensão.
2. Métodos limpos no `Document`:
   - `doc.image_bytes(bytes, 180.0)` → detecta formato automaticamente, aplica largura `180pt` mantendo proporção!
   - `quildoc::image_from_file(&mut doc, "logo.svg", 180.0)?` ou `doc.image_file("logo.svg", 180.0)?` (retornando `Result<Self, CoreError>`).
   - `doc.image_fit("foto.png", 200.0, 120.0)?` quando quiser limitar largura e altura.

**Critério de aceitação:** inserir qualquer PNG, JPEG, WebP ou SVG com proporção preservada exige apenas **caminho + largura**.

---

### Fase 5 — Fachada Unificada (`quildoc::open` e `quildoc::save`)
**Problema:** o usuário precisa memorizar `write_docx`, `write_pdf`, `write_pdf_default`, `write_pdf_bundled`, `to_html`, `to_markdown`, `serde_json::to_string`.
**Solução:**
Criar um erro unificado `QuildocError` na fachada `quildoc` (com `From` para `CoreError`, `OoxmlError`, `PdfError`, `io::Error`) e dois verbos principais:
- **`quildoc::save(&doc, path)`**:
  - `.pdf` → usa `to_pdf_bundled` se `feature = "bundled-fonts"` estiver ativa, senão `to_pdf_default`!
  - `.docx` → `write_docx`
  - `.html` / `.htm` → `to_html`
  - `.md` / `.markdown` → `to_markdown`
  - `.json` → `serde_json::to_string_pretty` (se `feature = "serde"` ativa)
  - Qualquer outra extensão → erro didático listando as extensões suportadas e as features necessárias!
- **`quildoc::open(path)`**:
  - `.docx` → `read_docx`
  - `.json` → `serde_json::from_str` (se `feature = "serde"` ativa)
- Atalhos paralelos para planilhas:
  - `wb.save("vendas.xlsx")?` (método direto no `Workbook`!)
  - `quildoc::formula("=SUM(B2:B10)")` (helper curto sem precisar escrever `CellInput::formula(...)`).

**Critério de aceitação:** o fluxo completo de um iniciante usa apenas `quildoc::open`, `doc.render`, `quildoc::save` e `wb.save`.

---

### Fase 6 — Padronização de Nomes, Documentação "Quick Start" e Exemplos
**Solução:**
1. Criar aliases curtos e consistentes sem quebrar compatibilidade (depreciando gradualmente se necessário apenas na `v1.0`):
   - `doc.toc("Sumário")` (alias curto para `table_of_contents`)
   - `doc.header("...")` / `doc.footer("...")` (aliases curtos para `header_text` / `footer_text`)
   - `doc.first_header("...")` / `doc.first_footer("...")`
   - `doc.justified("...")` (atalho de 1 linha para parágrafo justificado!)
2. Reescrever o **Quick Start** do `README.md` e `README.pt-BR.md` usando a Camada 1 ("Modo Python") em ≤ 15 linhas.
3. Adicionar um teste dedicado `crates/quildoc/tests/dx_junior_tests.rs` validando que todos os fluxos principais funcionam usando **apenas `use quildoc::prelude::*;`** e a Camada 1.

---

## 3. Tabela Resumo da Evolução de Ergonomia

| Tarefa | Hoje (`v0.3.0`) | Com este Plano (`v0.4.0`) |
|---|---|---|
| Salvar PDF / DOCX / HTML / MD | 4 funções diferentes + `fs::write` | `quildoc::save(&doc, "out.pdf")?` |
| Criar tabela estilizada | 12+ linhas (`Table`, `TableRow`, `TableCell`) | `doc.table(\|t\| t.header(...).row(...).striped("#F1F5F9"))` |
| Preencher template | `TemplateContext::new().list(..., [[(...)]])` | `doc.render(&minha_struct)?` |
| Inserir imagem proporcional | `image_block_proportional(Fmt, bytes, Some(Pt::new(w)), None, alt)` | `doc.image_file("logo.svg", 180.0)?` |
| Passar cor | `Color::rgb(30, 41, 59)` | `"#1E293B"` ou `(30, 41, 59)` ou `Color::rgb(...)` |
| Salvar planilha | `quildoc::write_xlsx(&wb, "a.xlsx")?` | `wb.save("a.xlsx")?` (e `quildoc::write_xlsx` continua existindo) |
| Parágrafo justificado | `.rich_paragraph(\|p\| p.align(Alignment::Justify).text("..."))` | `.justified("...")` |

---

## 4. Compatibilidade e Ordem de Execução Recomendada

Como o projeto ainda está em `0.x` (pré-`1.0`), **agora é o melhor momento possível** para consolidar esse dialeto simples:
- **100% aditivo na maior parte:** quase tudo pode ser adicionado sem quebrar a Camada 2 (`Table`, `TableCell`, `FontRegistry`, `PdfRenderer`, `SecurityLimits`).
- **Ordem sugerida de implementação:**
  1. Fase 1 (`Into<Pt>` + `IntoColor`) — base para tudo ficar limpo.
  2. Fase 2 (`TableBuilder` + `doc.table(|t| ...)`) — maior ganho visual imediato.
  3. Fase 4 (`image_bytes` / `image_file` com detecção automática).
  4. Fase 5 (`quildoc::save` / `quildoc::open` / `wb.save` / `QuildocError`).
  5. Fase 3 (`doc.render(&T)` via `serde::Serialize`).
  6. Fase 6 (aliases curtos, READMEs, testes de DX e validação completa).
