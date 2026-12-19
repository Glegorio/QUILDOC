# Changelog

Todas as alterações relevantes do projeto `quildoc` são documentadas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto adota [Semantic Versioning](https://semver.org/).

## [0.3.0] - 2026-12-18

### Added
- **Subsetting de Fontes TrueType no PDF (`quildoc-pdf`, via `subsetter`):**
  - Incorpora no PDF apenas os glifos efetivamente usados no documento (com prefixo padrão PDF `QDOCA*+`, tabela `/W` e `/ToUnicode` CMap remapeados), reduzindo PDFs com fontes customizadas de ~650 KB–1,3 MB para ~15–30 KB.
- **Shaping Tipográfico Avançado (`quildoc-layout`, via `rustybuzz`):**
  - Integração de `rustybuzz` (Rust puro) para kerning preciso, ligaturas, scripts complexos e suporte inicial a texto bidirecional (árabe/hebraico) em `FontRegistry::shape_text` e `PositionedText::shaped_glyphs`.
  - Texto justificado real (`Alignment::Justify`) com distribuição uniforme de espaço entre palavras nas linhas não finais.
- **Fontes Unicode Embutidas Opcionais (`feature = "bundled-fonts"`):**
  - Fontes `Lato` Regular e Bold (SIL OFL 1.1) embutidas opcionalmente via `FontRegistry::with_bundled_fonts()`, `quildoc::to_pdf_bundled` e `quildoc::write_pdf_bundled`, garantindo PDFs Unicode sem arquivos `.ttf` externos em Docker/Linux/WASM.
- **Marca d'Água, Cabeçalho/Rodapé da Primeira Página e Sumário Automático (TOC):**
  - `Watermark` (`Document::watermark` / `with_watermark`) renderizada em diagonal translúcida (`/ExtGState`) atrás do conteúdo em todas as páginas.
  - `Section::{different_first_page, first_page_header, first_page_footer}` e builders `different_first_page`, `first_page_header_text`, `first_page_footer_text`.
  - `Block::TableOfContents(TableOfContents)` (`Document::table_of_contents`) com layout em 2 passagens calculando o número real de página de cada título.
- **Imagens WebP, SVG Vetorial e Redimensionamento Proporcional:**
  - `ImageFormat::WebP` (decodificado em Rust puro via `image-webp` com limites de dimensões/pixels/bytes) e `ImageFormat::Svg` (parser vetorial puro em Rust emitindo primitivas PDF nítidas em qualquer zoom: `<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polygon>`, `<polyline>`, `<path>`).
  - Preservação automática da razão de aspecto em `LayoutEngine` quando apenas `width` ou `height` é informado (`Document::image_block_proportional`).

## [0.2.0] - 2026-12-18

### Added
- **Escrita de Planilhas XLSX (`quildoc-ooxml` + `quildoc`, feature `xlsx`):**
  - `Workbook`, `SheetBuilder`, `CellInput`, `IntoRow` (com suporte a arrays, slices, `Vec` e tuplas heterogêneas de até 12 colunas) e `XlsxWriter` (`write_to_bytes`, `write_seek`, `save`).
  - Atalhos de fachada `quildoc::write_xlsx` e `quildoc::to_xlsx_bytes`.
  - Suporte completo a múltiplas abas, cabeçalhos estilizados, números, booleanos, datas (`1900`/`1904` via `XlsxDateTime::to_excel_serial`), fórmulas (com ou sem valor em cache), largura automática/customizada de colunas, painel congelado (`freeze_header`) e células mescladas.
- **Serialização `serde` no Document IR (`quildoc-ir` + `quildoc`, feature `serde`):**
  - `#[derive(Serialize, Deserialize)]` em toda a árvore do `Document` IR, `Stylesheet`, `Resources` (`Arc<[u8]>`), `Pt` e `Diagnostics` atrás da feature opcional `serde`.
- **Estilização Rica de Tabelas (`quildoc-ir`, `quildoc-ooxml`, `quildoc-layout`, `quildoc-pdf`):**
  - Cor de fundo por célula (`TableCell::background` / `w:shd`), bordas individuais por lado (`Borders::none().with_top/right/bottom/left`), alinhamento vertical (`VerticalAlignment::{Top, Middle, Bottom}` / `w:vAlign`), cor de cabeçalho (`Table::with_header_background`) e zebra striping automático (`Table::striped`) no DOCX, LayoutEngine, PDF e HTML.
- **Motor de Templates Avançado (`quildoc-ir`):**
  - `Document::replace_all(&[...])` para substituição em lote.
  - `TemplateEngine`, `TemplateContext`, `TemplateReport` e `Document::apply_template(&ctx)` suportando variáveis `{{KEY}}`, condicionais em bloco e inline (`{{#if}}`/`{{#unless}}`), loops de blocos (`{{#each}}`) e clonagem dinâmica de linhas de tabela.
- **Exportação para Markdown (GFM) e HTML5 (`quildoc-ir` + `quildoc`):**
  - `quildoc::to_markdown`, `quildoc::to_html`, `quildoc::to_html_fragment` (e métodos equivalentes em `Document`) com zero dependências externas, suporte a tabelas GFM, listas, estilos de tabela, filtro de URIs seguras e imagens Base64 embutidas no HTML autocontido.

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
