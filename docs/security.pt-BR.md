[English](security.md) · **Português**

# Modelo de Segurança e Hardening (`quildoc`)

## Princípio Fundamental

Toda entrada externa — DOCX, XLSX, ZIP, XML, imagens PNG/JPEG e fontes TrueType/OpenType — é tratada como **dado não confiável**. O `quildoc` foi projetado para processar documentos enviados por usuários com segurança em APIs backend, workers, ferramentas CLI e runtimes WebAssembly.

## Controles de Segurança Implementados

### 1. Segurança de Memória e Zero Binários Externos
- `#![forbid(unsafe_code)]` aplicado em todos os 5 crates do workspace (`quildoc-ir`, `quildoc-ooxml`, `quildoc-layout`, `quildoc-pdf`, `quildoc`).
- Zero bibliotecas nativas C/C++ e zero executáveis externos (sem subprocessos de LibreOffice/Word; macros VBA nunca são executadas).
- Sem `unwrap()`, `expect()` ou `panic!()` nos caminhos de parsing de entrada externa; entradas malformadas retornam `Result<_, Error>` tipado ou `Diagnostics` não fatais.

### 2. Proteção contra ZIP Bombs (`SecurityLimits`)
O `quildoc-ooxml` aplica limites configuráveis em todo pacote aberto:

| Limite | Padrão | Ameaça Mitigada |
|---|---|---|
| `max_archive_bytes` | `64 MiB` | Buffering ilimitado em streams sequenciais |
| `max_entries` | `4.096` | Flood de entradas no diretório central ZIP |
| `max_part_bytes` | `32 MiB` | Bomba de descompressão por parte (aplicado via `Read::take`, sem confiar apenas no cabeçalho ZIP) |
| `max_total_uncompressed_bytes` | `128 MiB` | DoS acumulado por múltiplas partes descompactadas |
| `max_compression_ratio` | `100x` | ZIP bombs de alta razão de compressão (partes >= 1 MiB) |
| `max_xml_depth` | `256` | Stack overflow / XML excessivamente aninhado |
| `max_table_span` | `1.024` | OOM no motor de layout via `<w:gridSpan>` / `row_span` gigante |

### 3. Proteção contra *Path Traversal*
Todos os nomes de entradas ZIP e alvos de `.rels` são validados e normalizados antes da leitura:
- Rejeita segmentos `..`, caminhos absolutos iniciados com `/`, contrabarras (`\`) e bytes NUL (`\0`) com `OoxmlError::InvalidPath`.

### 4. Segurança XML (XXE e Billion Laughs)
- O parsing orientado a eventos via `quick-xml` **não** resolve entidades DTD externas (imune a XXE) e **não** expande entidades recursivamente (imune a Billion Laughs).

### 5. Endurecimento da Document IR e Layout
- `Stylesheet` detecta ciclos de herança `based_on` (`CoreError::StyleInheritanceCycle`).
- `Document::validate()` rejeita dimensões não finitas (`NaN`/`Infinity`), margens/espaçamentos negativos, `line_height <= 0` e spans de tabela fora de `1..=1_024`.
- `XlsxDateTime::from_excel_serial` valida limites de calendário (`0.0..2_958_466.0`), evitando overflow aritmético em datas extremas.

### 6. Segurança em Imagens e PDF (`quildoc-pdf`)
- **Limites antes da alocação:** `MAX_IMAGE_DIMENSION = 16.384` px por eixo, `MAX_IMAGE_PIXELS = 25.000.000` pixels totais e `MAX_DECODED_IMAGE_BYTES = 64 MiB` antes de alocar buffers de decodificação PNG.
- **Validação de marcadores JPEG:** rejeita `seg_len < 2`, cabeçalhos truncados e contagens de componentes inválidas (`!= 1, 3, 4`).
- **Ações URI seguras no PDF:** apenas URIs `http://`, `https://` e `mailto:` sem caracteres de controle ASCII são emitidas como anotações `/Link`. Esquemas perigosos (`javascript:`, `data:`, `vbscript:`) são bloqueados com aviso `DiagnosticCode::UnsupportedPdfFeature`.
