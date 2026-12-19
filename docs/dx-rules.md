# Regras Permanentes de Design e Simplicidade (`quildoc` DX Rules)

> **Regra obrigatória para humanos e agentes de IA.**
> Toda nova API pública, builder, função de fachada, exemplo ou erro no `quildoc` DEVE obedecer a este documento antes de ser considerada concluída.

---

## Princípio Supremo — A Regra dos 5 Minutos (Teste do Júnior)

**Um desenvolvedor Júnior em Rust deve conseguir entender, copiar e adaptar qualquer fluxo principal do `quildoc` em menos de 5 minutos e menos de 15 linhas de código — sem precisar ler o código-fonte da biblioteca.**

Se uma tarefa simples (como criar uma tabela estilizada, inserir um logo, preencher um template ou salvar um PDF) exigir que o usuário lembre de 4 ou 5 structs diferentes (`TableRow`, `TableCell`, `Pt::new`, `Some(...)`, `ImageFormat::Svg`), **a API ainda não está pronta**.

---

## As 7 Regras Obrigatórias de DX

### 1. Arquitetura em 2 Camadas (Nunca Sacrificar Controle, Nunca Obrigar Complexidade)
Toda funcionalidade deve existir em **duas camadas claras**:
- **Camada 1 — Modo Simples (80% dos casos, estilo Python):** zero cerimônia, defaults inteligentes, builders com closures e inferência por extensão/tipo.
- **Camada 2 — Modo Avançado (20% dos casos, controle total):** structs explícitas (`Document`, `TableCell`, `Borders`, `FontRegistry`, `SecurityLimits`, `Diagnostics`) sempre acessíveis e sem "mágica" escondida.

### 2. Um Único Verbo Óbvio para I/O
- **Abrir:** `quildoc::open("arquivo.docx")?` (e futuramente `open_xlsx`).
- **Salvar:** `quildoc::save(&doc, "saida.pdf")?` decide automaticamente pelo sufixo (`.pdf`, `.docx`, `.html`, `.md`, `.json`).
- **Defaults inteligentes:** se a feature `bundled-fonts` estiver ativa, `save(&doc, "x.pdf")` já usa as fontes embutidas automaticamente, sem obrigar o usuário a lembrar de `_bundled`.
- Funções explícitas (`write_docx`, `write_pdf`, `to_pdf_bytes`, etc.) continuam disponíveis na Camada 2.

### 3. Zero Tipos Cerimoniais na Camada Simples
Na Camada 1, o usuário **nunca** deve ser obrigado a embrulhar valores simples em wrappers verbosos:
- **Cores:** aceitar `impl IntoColor` — funciona com `"#7C3AED"`, `"#FFF"`, `Color::rgb(124, 58, 237)` ou `(124, 58, 237)`.
- **Medidas:** aceitar `impl Into<Pt>` — funciona com `180.0_f32`, `180_u16`, `Pt::new(180.0)`.
- **Imagens:** `doc.image("logo.svg", 180.0)?` detecta o formato (`.png`, `.jpg`, `.webp`, `.svg`) pela extensão/magic bytes e preserva a proporção automaticamente.
- **Templates:** `doc.render(&minha_struct)?` ou `doc.render(&json!({ ... }))?` aceita qualquer `serde::Serialize` diretamente, sem obrigar o usuário a montar mapas aninhados na mão.

### 4. Builders com Closures Consistentes (Estilo Único)
Todo elemento composto usa o mesmo padrão fluente com closure:
- Planilha: `Workbook::new().sheet("Vendas", |s| s.header(...).row(...))`
- Tabela: `doc.table(|t| t.header(...).row(...).header_bg("#1E293B").striped("#F1F5F9"))`
- Parágrafo rico: `doc.rich_paragraph(|p| p.bold("Olá ").text("mundo"))`

### 5. Nomenclatura Curta, Previsível e Sem Prefixos Misturados
- Na Camada 1 (`Document`, `TableBuilder`, `SheetBuilder`, `Paragraph`), **não misture** `with_*`, `add_*` e nomes diretos:
  - Preferir nomes curtos e diretos: `.title(...)`, `.watermark(...)`, `.toc(...)`, `.table(|t| ...)`, `.image(...)`, `.header_bg(...)`, `.striped(...)`, `.borders(...)`, `.padding(...)`.
- Reservar prefixos (`push_*`, `set_*`) apenas para mutação imperativa (`&mut self`).

### 6. Erros Didáticos (O quê + Onde + Como Corrigir)
Todo erro voltado ao usuário deve responder em uma frase clara:
1. **O quê** falhou (ex.: extensão não suportada `.xyz`).
2. **Onde** falhou (ex.: caminho do arquivo, linha/célula ou campo).
3. **Como corrigir** (ex.: extensões aceitas: `.pdf`, `.docx`, `.html`, `.md`, `.json`, ou qual feature habilitar no `Cargo.toml`).

### 7. Gate Obrigatório de Revisão de DX (Checklist de PR)
Antes de considerar qualquer nova funcionalidade concluída, verifique:
- [ ] Consigo escrever o caso de uso principal em **≤ 10 linhas**?
- [ ] Um júnior precisa importar **no máximo `use quildoc::prelude::*;`**?
- [ ] Existe algum `Some(...)`, `None`, `vec![TableCell::from_text(...)]` ou `Pt::new(...)` que pode ser eliminado com um `Into` ou método dedicado?
- [ ] O exemplo no README parece quase tão limpo quanto Python?
- [ ] A Camada 2 (controle avançado) continua intacta e sem `unsafe`?
