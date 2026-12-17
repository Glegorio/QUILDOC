# ADR-0004: Dialeto Ergonômico da API Pública (`quildoc`)

- **Estado:** Aprovada
- **Data:** 2026-12-17

## Contexto

Embora a arquitetura modular (`quildoc-ir`, `quildoc-ooxml`, `quildoc-layout`, `quildoc-pdf`, `quildoc`) ofereça tipagem forte e ownership claro, a construção manual de documentos (`Document::new()` -> `Section::new(...)` -> `Paragraph::from_text(...)`) e a abertura manual de `std::fs::File` geram verbosidade desnecessária para os casos de uso mais comuns.

## Problema

Como tornar o `quildoc` extremamente agradável, leve e intuitivo de aprender, programar e debugar, sem sacrificar o controle granular, a segurança ou a portabilidade (incluindo WASM)?

## Decisão

Adotar o princípio **Fácil de compreender, fácil de programar, fácil de debugar** como diretriz permanente da biblioteca, implementado em duas camadas complementares:

1. **Camada fluente e direta (90% dos casos):**
   - `Document::a4()` e `Document::letter()` criam documentos já com uma seção pronta e encadeamento fluente (`.title()`, `.author()`, `.heading()`, `.paragraph()`, `.rich_paragraph(|p| ...)`, `.bullet_list()`, `.numbered_list()`, `.table_from_rows()`, `.table_with_header()`, `.header_text()`, `.footer_text()`, `.page_break()`).
   - `Paragraph` oferece builders concisos (`.text()`, `.bold()`, `.italic()`, `.styled()`, `.link()`, `.line_break()`, `.align()`).
   - `List::unordered(...)`, `List::ordered(...)`, `Table::from_rows(...)` e `Table::with_header(...)` eliminam boilerplate.
   - Funções de topo na fachada `quildoc`: `read_docx(path)`, `read_docx_bytes(bytes)`, `write_docx(&doc, path)`, `to_docx_bytes(&doc)`, `open_xlsx(path)`, `open_xlsx_bytes(bytes)`.
   - Métodos de caminho em `DocxReader::open`, `DocxWriter::save` e `XlsxWorkbook::open_file`.
   - Helpers de leitura em `Cell` / `Row` (`as_str`, `as_f64`, `as_bool`, `as_datetime`, `to_display_string`, `row.get(col)`, `row.texts()`).
2. **Camada de controle completo e depuração (10% avançado):**
   - `ReadOutput` com acesso explícito a `diagnostics` e `into_document()`.
   - `*_with_limits` para `SecurityLimits` customizados.
   - `Document::summary(&self) -> String` para inspeção estrutural legível durante debug.
   - `read_bytes` / `to_docx_bytes` / `open_xlsx_bytes` garantindo portabilidade total em ambientes sem filesystem (como WASM).

## Alternativas Consideradas

- **Macros DSL complexas:** rejeitadas por dificultarem autocompletar na IDE, mensagens de erro do compilador e depuração. Métodos Rust fluentes dão autocompletar nativo e erros claros.
- **Esconder `Diagnostics` ou `SecurityLimits`:** rejeitado por violar RF-008 e RNF-003.

## Consequências

- **Positivas:** curva de aprendizado muito menor; código do usuário curto e legível; fácil depuração; 100% compatível com a camada de baixo nível já existente.
- **Negativas:** ligeiro aumento na superfície de métodos auxiliares em `quildoc-ir` e `quildoc` (mitigado por convenções estritas de nomenclatura).
