[English](api-reference.md) · **Português**

# Guia de Referência da API (`quildoc`)

Este guia funciona como um **dicionário prático** do `quildoc`: mostra **a sintaxe**, **o que cada função/método faz** e **como implementar no seu código**.

> **Import padrão recomendado:**
> ```rust
> use quildoc::prelude::*;
> ```

---

## 1. Funções de Topo (`quildoc::*`) — Uso Direto em 1 Linha

Atalhos para os casos mais comuns. Todos retornam `Result<_, E>`.

| Sintaxe | Feature | O que faz |
|---|---|---|
| `quildoc::read_docx(path)` | `docx` | Abre e interpreta um arquivo `.docx` do disco, retornando `Document`. |
| `quildoc::read_docx_bytes(bytes)` | `docx` | Interpreta um `.docx` a partir de `&[u8]` em memória (ideal para APIs/WASM). |
| `quildoc::write_docx(&doc, path)` | `docx` | Valida e salva um `Document` em um arquivo `.docx` no disco. |
| `quildoc::to_docx_bytes(&doc)` | `docx` | Valida e serializa um `Document` em `Vec<u8>` (`.docx` em memória). |
| `quildoc::open_xlsx(path)` | `xlsx` | Abre uma planilha `.xlsx` do disco retornando `XlsxWorkbook<File>`. |
| `quildoc::open_xlsx_bytes(bytes)` | `xlsx` | Abre uma planilha `.xlsx` a partir de `&[u8]` em memória. |
| `quildoc::to_pdf(&doc, &fonts)` | `pdf` | Faz layout e gera `Vec<u8>` PDF 1.7 usando um `FontRegistry` customizado. |
| `quildoc::to_pdf_default(&doc)` | `pdf` | Gera `Vec<u8>` PDF 1.7 zero-config usando fontes padrão integradas. |
| `quildoc::write_pdf(&doc, &fonts, path)` | `pdf` | Gera e salva um `.pdf` no disco usando fontes customizadas. |
| `quildoc::write_pdf_default(&doc, path)` | `pdf` | Gera e salva um `.pdf` no disco zero-config. |

### Como implementar
```rust
use quildoc::prelude::*;

let mut doc = quildoc::read_docx("contrato.docx")?;
doc.replace_text("{{CLIENTE}}", "Acme Ltda");
quildoc::write_docx(&doc, "contrato_preenchido.docx")?;
quildoc::write_pdf_default(&doc, "contrato_preenchido.pdf")?;
```

---

## 2. Construção de Documentos (`Document`) — Dialeto Fluente

Todos os métodos abaixo retornam `Self` e podem ser encadeados.

| Sintaxe | O que faz |
|---|---|
| `Document::a4()` | Cria um documento já com 1 seção ISO A4 retrato pronta. |
| `Document::letter()` | Cria um documento já com 1 seção US Letter retrato pronta. |
| `Document::with_page_setup(ps)` | Cria um documento com 1 seção usando um `PageSetup` customizado. |
| `Document::new()` | Cria um documento vazio (0 seções), para controle manual total. |
| `.title("...")` | Define o título nos metadados do documento. |
| `.author("...")` | Define o autor nos metadados do documento. |
| `.subject("...")` | Define o assunto nos metadados do documento. |
| `.language("pt-BR")` | Define o idioma BCP-47 nos metadados. |
| `.style(Style::new(...))` | Registra um estilo nomeado no `Stylesheet` do documento. |
| `.header_text("...")` | Define um cabeçalho de texto na seção ativa (suporta `{{PAGE}}` / `{{PAGES}}` no PDF). |
| `.footer_text("...")` | Define um rodapé de texto na seção ativa (suporta `{{PAGE}}` / `{{PAGES}}` no PDF). |
| `.heading("...")` | Adiciona um título em negrito (16 pt) com espaçamento vertical. |
| `.paragraph("...")` | Adiciona um parágrafo de texto simples. |
| `.rich_paragraph(\|p\| ...)` | Constrói um parágrafo com múltiplos estilos, links e quebras via closure. |
| `.add_paragraph(para)` | Adiciona um `Paragraph` já construído. |
| `.bullet_list([...])` | Adiciona uma lista com marcadores (`•`). |
| `.numbered_list([...])` | Adiciona uma lista numerada (`1.`, `2.`, ...). |
| `.add_list(list)` | Adiciona uma `List` já construída (ex.: com subníveis). |
| `.table_from_rows([[...]])` | Adiciona uma tabela a partir de linhas de texto. |
| `.table_with_header([...], [[...]])` | Adiciona uma tabela com linha de cabeçalho marcada (`is_header = true`, repetida em quebras de página no PDF). |
| `.add_table(table)` | Adiciona uma `Table` já construída (ex.: com `col_span` / `row_span`). |
| `.image_block(fmt, bytes, w, h, alt)` | Registra a imagem em `resources` e adiciona como bloco centralizado. |
| `.page_break()` | Insere uma quebra de página explícita. |
| `.new_section(PageSetup::...)` | Inicia uma nova seção (ex.: mudar para paisagem no meio do documento). |

### Como implementar
```rust
use quildoc::prelude::*;

let doc = Document::a4()
    .title("Relatório Mensal")
    .author("Ana Silva")
    .header_text("Relatório Mensal")
    .footer_text("Página {{PAGE}} de {{PAGES}}")
    .heading("Resumo Executivo")
    .paragraph("Resultados consolidados do trimestre.")
    .bullet_list(["Crescimento de 24%", "Zero incidentes críticos"])
    .table_with_header(
        ["Mês", "Receita"],
        [["Outubro", "R$ 120k"], ["Novembro", "R$ 145k"]],
    )
    .new_section(PageSetup::a4().landscape())
    .heading("Anexo em Paisagem");
```

---

## 3. Parágrafos e Texto Rico (`Paragraph`, `TextRun`, `Link`)

| Sintaxe | O que faz |
|---|---|
| `Paragraph::new()` | Cria um parágrafo vazio. |
| `Paragraph::from_text("...")` | Cria um parágrafo com um único `TextRun` simples. |
| `.text("...")` | Adiciona texto normal ao parágrafo. |
| `.bold("...")` | Adiciona texto em **negrito**. |
| `.italic("...")` | Adiciona texto em *itálico*. |
| `.styled("...", TextStyle)` | Adiciona texto com formatação completa (fonte, tamanho, cor, sublinhado). |
| `.link("https://...", "rótulo")` | Adiciona um hyperlink externo clicável (DOCX e PDF). |
| `.image(resource_id, w, h)` | Adiciona uma imagem inline dentro do parágrafo. |
| `.line_break()` | Adiciona uma quebra de linha suave (`Shift+Enter`). |
| `.align(Alignment::Center)` | Define alinhamento (`Left`, `Center`, `Right`, `Justify`). |
| `.with_style_id("Heading1")` | Vincula o parágrafo a um estilo nomeado no `Stylesheet`. |
| `.plain_text()` | Extrai todo o texto do parágrafo como `String`. |

### Como implementar
```rust
use quildoc::prelude::*;

let doc = Document::a4().rich_paragraph(|p| {
    p.align(Alignment::Justify)
        .text("Acesso ao sistema em ")
        .link("https://quildoc.rs", "quildoc.rs")
        .text(" com status ")
        .styled(
            "ATIVO",
            TextStyle::bold().with_color(Color::rgb(0, 140, 60)),
        )
        .line_break()
        .italic("Atualizado automaticamente.")
});
```

---

## 4. Listas e Tabelas (`List`, `Table`)

| Sintaxe | O que faz |
|---|---|
| `List::unordered(["A", "B"])` | Cria lista com marcadores. |
| `List::ordered(["1", "2"])` | Cria lista numerada. |
| `ListItem::from_text("...").with_level(1)` | Cria item de lista aninhado (nível `0` = raiz, `1` = subitem). |
| `Table::from_rows([["A", "B"]])` | Cria tabela simples a partir de matriz de textos. |
| `Table::with_header(["H1", "H2"], [["A", "B"]])` | Cria tabela com cabeçalho repetível entre páginas. |
| `TableCell::from_text("...").with_col_span(2)` | Mescla horizontalmente `N` colunas (`gridSpan`). |
| `TableCell::from_text("...").with_row_span(2)` | Mescla verticalmente `N` linhas (`vMerge`). |

### Como implementar (tabela com mesclagens)
```rust
use quildoc::prelude::*;

let mut table = Table::new();
table.column_widths = vec![Pt::new(150.0), Pt::new(250.0)];
table.push_row(TableRow::header(vec![
    TableCell::from_text("Resumo Geral").with_col_span(2),
]));

let mut r1 = TableRow::new();
r1.push_cell(TableCell::from_text("Categoria A").with_row_span(2));
r1.push_cell(TableCell::from_text("Subitem 1"));
table.push_row(r1);

let mut r2 = TableRow::new();
r2.push_cell(TableCell::from_text("Subitem 2"));
table.push_row(r2);

let doc = Document::a4().add_table(table);
```

---

## 5. Estilos, Cores, Página e Unidades (`Style`, `Color`, `PageSetup`, `Pt`)

| Sintaxe | O que faz |
|---|---|
| `Pt::new(12.0)` | Valor em pontos tipográficos (`1 pt = 1/72 polegada`). |
| `Pt::from_mm(210.0)` / `.to_mm()` | Converte milímetros ↔ pontos. |
| `Pt::from_inches(1.0)` / `.to_inches()` | Converte polegadas ↔ pontos (`72 pt`). |
| `Pt::from_twips(240)` / `.to_twips()` | Converte twips OOXML (`1/20 pt`) ↔ pontos. |
| `Pt::from_half_points(22)` / `.to_half_points()` | Converte half-points OOXML (`w:sz`) ↔ pontos. |
| `Pt::from_emus(12_700)` / `.to_emus()` | Converte EMUs OOXML ↔ pontos. |
| `Color::rgb(r, g, b)` / `Color::from_hex("#1A2B3C")` | Cria cor RGB ou interpreta hexadecimal. |
| `PageSetup::a4()` / `PageSetup::letter()` | Configura tamanho de página padrão. |
| `.landscape()` / `.with_margins(Margins::uniform(Pt::new(36.0)))` | Altera orientação para paisagem e ajusta margens. |
| `Style::new("H1", "Heading 1").based_on("Normal")` | Define estilo nomeado com herança determinística em 4 níveis. |
| `doc.stylesheet.resolve_paragraph_style(...)` | Resolve estilo efetivo de parágrafo sem mutar os estilos originais. |
| `doc.stylesheet.resolve_text_style(...)` | Resolve estilo efetivo de texto (padrão → herança → bloco → inline). |

---

## 6. Manipulação, Busca, Validação e Debug

| Sintaxe | O que faz |
|---|---|
| `doc.replace_text("{{OLD}}", "NEW")` | Substitui todas as ocorrências (inclusive fragmentadas entre múltiplos `TextRun`s) no corpo, cabeçalhos, rodapés, tabelas, listas e links. Retorna a contagem. |
| `doc.plain_text()` | Extrai todo o texto do corpo unido por `\n`. |
| `doc.paragraphs()` | Iterador sobre parágrafos de topo de todas as seções. |
| `doc.tables()` | Iterador sobre tabelas de topo de todas as seções. |
| `doc.find_paragraphs(\|p\| ...)` | Busca parágrafos (inclusive dentro de tabelas e listas) por predicado. |
| `doc.validate()` | Valida integridade estrutural (retorna o primeiro `CoreError`). |
| `doc.validate_all()` | Retorna `Vec<CoreError>` com todos os problemas encontrados. |
| `doc.summary()` | Gera árvore legível em texto do documento para debug instantâneo. |

### Como implementar (debug rápido)
```rust
use quildoc::prelude::*;

let mut doc = quildoc::read_docx("modelo.docx")?;
let n = doc.replace_text("{{CLIENTE}}", "João Silva");
doc.validate()?;

println!("Substituições: {n}");
println!("{}", doc.summary());
```

---

## 7. OOXML Avançado: Diagnósticos e Limites de Segurança

Use `DocxReader` e `DocxWriter` diretamente quando precisar de:
- `SecurityLimits` customizados (uploads de usuários / ambiente multi-tenant);
- Inspecionar `Diagnostics` (avisos não fatais como elementos OOXML fora do escopo);
- Ler/gravar via `Read + Seek` (`read_seek`, `write_seek`) ou `Read`/`Write` genéricos (`DocumentReader`, `DocumentWriter`).

| Sintaxe | O que faz |
|---|---|
| `DocxReader::open(path)` | Lê arquivo `.docx` retornando `ReadOutput { document, diagnostics }`. |
| `DocxReader::open_with_limits(path, limits)` | Lê `.docx` aplicando `SecurityLimits` customizados. |
| `DocxReader::read_bytes_with_limits(bytes, limits)` | Lê `.docx` em memória com limites customizados. |
| `DocxWriter::save(&doc, path)` | Salva `.docx` retornando `Diagnostics`. |
| `DocxWriter::write_to_bytes(&doc)` | Serializa `.docx` retornando `(Vec<u8>, Diagnostics)`. |
| `SecurityLimits::default()` | Limites seguros padrão (64 MiB arquivo, 4.096 entradas, 32 MiB/parte, razão máx. 100× contra ZIP bomb, profundidade XML 256). |

---

## 8. Planilhas XLSX e Streaming Incremental (`XlsxWorkbook`, `XlsxStreamReader`)

| Sintaxe | O que faz |
|---|---|
| `XlsxWorkbook::open_file(path)` / `from_bytes(bytes)` | Abre planilha `.xlsx` (carrega metadados de abas, `sharedStrings` e `styles`). |
| `wb.sheets()` | Lista `&[SheetInfo]` (nome, `sheet_id`, caminho interno, estado `Visible`/`Hidden`/`VeryHidden`). |
| `wb.date_system()` | Informa se o arquivo usa `DateSystem::Epoch1900` ou `Epoch1904`. |
| `wb.read_sheet("Aba")` | Materializa a aba inteira em `(Sheet, Diagnostics)`. |
| `wb.stream_sheet("Aba")` | Abre `XlsxStreamReader` para iterar linha por linha sem materializar toda a planilha. |
| `row.get(1)` | Obtém `Option<&Cell>` pela coluna 1-based (`1 = A`, `2 = B`, ...). |
| `row.texts()` | Converte todas as células da linha para `Vec<String>` (ótimo para logs/debug). |
| `cell.as_str()` / `as_f64()` / `as_bool()` / `as_datetime()` | Extrai o valor tipado da célula sem `match` manual. |
| `cell.to_display_string()` | Formata qualquer `CellValue` em `String` legível. |
| `CellCoord::parse_a1("BC42")` / `.to_a1()` | Converte referências A1 ↔ `(row, col)`. |

### Como implementar (ETL em streaming)
```rust
use quildoc::prelude::*;

let mut wb = quildoc::open_xlsx("pedidos.xlsx")?;
let mut stream = wb.stream_sheet("Pedidos")?;

for row_res in stream.by_ref().skip(1) {
    let row = row_res?;
    let cliente = row.get(1).and_then(Cell::as_str).unwrap_or("—");
    let total = row.get(2).and_then(Cell::as_f64).unwrap_or(0.0);
    println!("#{}: {} -> R$ {:.2}", row.index, cliente, total);
}
```

---

## 9. Fontes, Layout e Emissão PDF (`FontRegistry`, `LayoutEngine`, `PdfRenderer`)

| Sintaxe | O que faz |
|---|---|
| `FontRegistry::new()` | Cria registro de fontes com fallback Standard 14 (Helvetica) pronto para uso. |
| `fonts.load_file("Inter", "Inter.ttf")` | Carrega e valida uma fonte TrueType/OpenType do disco. |
| `fonts.load_bytes("Inter", bytes)` | Carrega e valida uma fonte a partir de bytes (`include_bytes!` / WASM). |
| `fonts.set_default("Inter")` | Define a família padrão do documento. |
| `LayoutEngine::new(&fonts).layout(&doc)` | Executa paginação e retorna `LayoutTree` independente de PDF. |
| `layout.summary()` | Imprime resumo de páginas e contagem de primitivas para debug. |
| `PdfRenderer::new(&fonts).render(&doc)` | Gera `Vec<u8>` PDF 1.7. |
| `PdfRenderer::new(&fonts).render_with_diagnostics(&doc)` | Gera `(Vec<u8>, Diagnostics)` (ex.: avisos de fonte substituída ou imagem ignorada). |
| `PdfRenderer::new(&fonts).save(&doc, "saida.pdf")` | Gera e grava o PDF no disco. |

---

## 10. Mapa de Erros (Como Tratar e Debugar)

Todos os erros implementam `std::fmt::Display` e `std::error::Error` (compatíveis com `?` em `Box<dyn std::error::Error>` ou `anyhow::Result`):

| Tipo de Erro | Origem | Principais Variantes |
|---|---|---|
| `CoreError` | `quildoc-ir` | `InvalidPageSetup`, `MissingResource`, `MissingStyle`, `StyleInheritanceCycle`, `InvalidTableStructure`, `InvalidDimension`, `Io` |
| `OoxmlError` | `quildoc-ooxml` | `Zip`, `Xml { part, source }`, `SecurityLimitExceeded { limit, details }`, `InvalidPath { path, reason }`, `MissingPart`, `InvalidPackage`, `Core`, `Io` |
| `LayoutError` | `quildoc-layout` | `Core`, `InvalidFont { name, reason }`, `Io` |
| `PdfError` | `quildoc-pdf` | `Layout`, `InvalidImage { reason }`, `Io` |
