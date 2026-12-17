# Changelog

Todas as alterações relevantes do projeto `quildoc` são documentadas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto adota [Semantic Versioning](https://semver.org/).

## [0.1.2] - 2026-12-17

### Changed
- Bump da versão do workspace para `0.1.2` para publicação automatizada via GitHub Actions (`release.yml`).

## [0.1.1] - 2026-12-17

### Security
- `SecurityLimits::max_table_span = 1_024` e `MAX_TABLE_SPAN` em `quildoc-ir`/`quildoc-layout` contra DoS/OOM via `<w:gridSpan>` gigante (SEC-001).
- `MAX_IMAGE_PIXELS = 25_000_000` e `MAX_DECODED_IMAGE_BYTES = 64 MiB` antes da alocação de buffers PNG em `quildoc-pdf` (SEC-002).
- Bloqueio de esquemas URI perigosos (`javascript:`, `data:`, `vbscript:`) e caracteres de controle em links PDF com diagnóstico `UnsupportedPdfFeature`.
- Checagem de `max_part_bytes` também dentro de `XlsxStreamReader::parse_row` (SEC-003).

### Fixed
- Limite de calendário (`0.0..2_958_466.0`) em `XlsxDateTime::from_excel_serial` evitando overflow em seriais extremos (BUG-001).
- Validação de `NaN`/`Infinity` em `ParagraphStyle` (`space_before`, `space_after`, `line_height`, recuos), `letter_spacing`, `cell_padding` e `Border.width` em `Document::validate()` (BUG-002).
- Round-trip completo de múltiplas seções (Retrato → Paisagem) em `DocxWriter` e `DocxReader` (BUG-003).
- Quebra por caractere de palavras/URLs maiores que a largura útil em `LayoutEngine` (BUG-004).
- Suporte a JPEG CMYK (`/DeviceCMYK`) e rejeição de contagens de componentes inválidas em `quildoc-pdf` (BUG-005).

### Documentation
- `clippy::missing_errors_doc` habilitado no workspace com `# Errors` documentado em 100% da API pública.
- Documentação completa bilíngue (EN + PT-BR) em `docs/`, `README.md` e `README.pt-BR.md`.
- Suíte de auditoria e regressão (`crates/quildoc/tests/audit_tests.rs`, 46 testes no workspace).

## [0.1.0] - 2026-12-17

### Added
- **Workspace modular (`edition = "2024"`, MSRV `1.85`, `#![forbid(unsafe_code)]`):**
  - Crates `quildoc-ir`, `quildoc-ooxml`, `quildoc-layout`, `quildoc-pdf` e fachada `quildoc` com feature flags (`docx`, `xlsx`, `pdf`).
  - Licenças duais (`MIT OR Apache-2.0`), CI via GitHub Actions e documentação técnica em `docs/`.
- **`quildoc-ir` (Document IR e Dialeto Fluente):**
  - Unidades tipográficas (`Pt`) com conversões para polegadas, mm, twips, half-points e EMUs.
  - Document IR por valor (`Document`, `Metadata`, `Section`, `PageSetup`, `HeaderFooter`, `Block`, `Paragraph`, `Inline`, `Table`, `List`, `ImageBlock`, `Resources` com `Arc<[u8]>`).
  - `Stylesheet` com resolução determinística em 4 níveis e detecção de ciclos de herança.
  - Builders fluentes (`Document::a4`, `.title`, `.heading`, `.paragraph`, `.rich_paragraph`, `.bullet_list`, `.numbered_list`, `.table_with_header`) e `doc.summary()` para depuração rápida.
  - Operações de manipulação (`replace_text` com suporte a texto fragmentado em múltiplos `TextRun`s, travessia tipada e validação estrutural `validate` / `validate_all`).
  - Contratos de I/O sequencial (`DocumentReader`, `DocumentWriter`) e coletor de diagnósticos não fatais (`Diagnostics`).
- **`quildoc-ooxml` (DOCX e XLSX):**
  - Camada segura OPC/ZIP (`SecurityLimits`, `OoxmlPackage`) com proteção contra *ZIP bombs*, *path traversal*, limites de entradas/partes e profundidade de XML.
  - `DocxReader` e `DocxWriter` com suporte completo a metadados, estilos, listas, tabelas (`tblHeader`, `gridSpan`, `vMerge`), imagens PNG/JPEG, hyperlinks externos, cabeçalhos/rodapés e `sectPr`.
  - `XlsxWorkbook` e `XlsxStreamReader` para leitura e streaming incremental de planilhas (sistemas de data 1900/1904, shared/inline strings, fórmulas com e sem cache, células mescladas e helpers tipados em `Row`/`Cell`).
- **`quildoc-layout` e `quildoc-pdf`:**
  - `FontRegistry` (`ttf-parser` + fallback Standard 14), `LayoutEngine` e `LayoutTree` independente de PDF (quebra de linha, paginação, cabeçalhos/rodapés com `{{PAGE}}`/`{{PAGES}}`, listas e tabelas multipágina com repetição de cabeçalho).
  - `PdfRenderer` emitindo PDF 1.7 válido (`pdf-writer`) com fontes Standard 14 e incorporação TrueType CIDFontType2 + `ToUnicode` CMap, imagens PNG (com `/SMask` de transparência) e JPEG (`DCTDecode`), primitivas vetoriais, anotações clicáveis de hyperlink URI e metadados.
- **Fachada `quildoc`, CLI e Documentação:**
  - Atalhos de topo (`read_docx`, `read_docx_bytes`, `write_docx`, `to_docx_bytes`, `open_xlsx`, `open_xlsx_bytes`, `to_pdf`, `to_pdf_default`, `write_pdf`, `write_pdf_default`).
  - CLI integrada (`quildoc`) com identidade visual roxa em ASCII 3D e comandos `inspect`, `to-pdf`, `replace`, `sheets` e `version`.
  - Guia de Referência da API (`docs/referencia-api.md`), benchmarks reproduzíveis (`docs/benchmarks.md`) e exemplos executáveis (`basic_ir`, `docx_template`, `docx_to_pdf`, `benchmark`).
