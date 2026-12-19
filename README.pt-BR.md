<div align="center">

<img src="assets/quildoc-banner.svg" alt="quildoc" width="640" />

<br />

[![Rust](https://img.shields.io/badge/Rust-1.85%2B-7C3AED?style=flat-square&logo=rust&logoColor=white)](#instalação)
[![License](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-0EA5E9?style=flat-square)](#licença)
[![Unsafe](https://img.shields.io/badge/unsafe-forbid-10B981?style=flat-square)](#segurança)
[![DOCX](https://img.shields.io/badge/DOCX-read%20%2F%20write-8B5CF6?style=flat-square)](#capacidades-suportadas)
[![XLSX](https://img.shields.io/badge/XLSX-leitura%20%2F%20escrita%20%2F%20streaming-059669?style=flat-square)](#leitura-xlsx-e-streaming-incremental)
[![PDF](https://img.shields.io/badge/PDF-1.7-E11D48?style=flat-square)](#emissão-pdf-17-e-fontes-truetype)

<br />

[English](README.md) · **Português**

<br />

[Instalação](#instalação) ·
[Exemplo Rápido](#exemplo-rápido) ·
[Manual de Uso](#manual-de-uso) ·
[CLI](#cli) ·
[Arquitetura](#arquitetura) ·
[Benchmarks](#benchmarks) ·
[Referência da API](docs/referencia-api.md)

</div>

---

## Visão Geral

`quildoc` é uma biblioteca modular em Rust puro para leitura, criação, manipulação e conversão de documentos **DOCX**, **XLSX** e **PDF**.

Todos os formatos convergem para um modelo semântico intermediário independente de formato (**Document IR**) em `quildoc-ir`. O workspace aplica `#![forbid(unsafe_code)]`, não possui dependências nativas C/C++ obrigatórias e não invoca binários externos como LibreOffice ou Microsoft Office.

### Capacidades Suportadas

| Domínio | Escopo Implementado |
|---|---|
| **Document IR (`quildoc-ir`)** | Árvore por valor `Send + Sync` (`Document`, `Section`, `PageSetup`, `HeaderFooter`, `Block`, `Paragraph`, `Inline`, `Table`, `List`, `ImageBlock`); unidade tipográfica `Pt` com conversões; herança determinística de estilos em 4 níveis com detecção de ciclos; registro de recursos binários `Arc<[u8]>`; builders fluentes; `TemplateEngine` (loops, condicionais, linhas dinâmicas de tabela, `replace_all`); exportação Markdown (GFM) e HTML5 autocontido; suporte opcional `serde` (JSON ↔ IR); validação estrutural (`validate` / `validate_all`); visão de depuração `summary()`. |
| **DOCX (`quildoc-ooxml`, feature `docx`)** | Leitor (`DocxReader`) e escritor (`DocxWriter`) sobre OPC/ZIP seguro com suporte a metadados (`core.xml`), estilos e herança (`styles.xml`), listas ordenadas e não ordenadas (`numbering.xml`), parágrafos, runs, formatação inline, quebras de linha/página, hyperlinks externos, tabelas ricas (`tblHeader`, `gridSpan`, `vMerge` ↔ `row_span`, cor de fundo `w:shd`, bordas por lado, alinhamento vertical `w:vAlign`, zebra striping), imagens PNG/JPEG, cabeçalhos/rodapés e `sectPr`. |
| **XLSX (`quildoc-ooxml`, feature `xlsx`)** | Leitor de workbooks (`XlsxWorkbook`), iterador incremental (`XlsxStreamReader`) e escritor (`Workbook`, `SheetBuilder`, `XlsxWriter`, `write_xlsx`, `to_xlsx_bytes`) com múltiplas abas, cabeçalhos estilizados, largura automática/customizada de colunas, painel congelado, strings compartilhadas/inline, números, booleanos, células de erro, células mescladas, datas `1900`/`1904`, fórmulas (com ou sem cache) e `CellValue::FormulaUncached` explícito. |
| **Motor de Layout (`quildoc-layout`, feature `pdf`)** | `LayoutTree` independente de formato em coordenadas `Pt` top-down, `FontRegistry` (`ttf-parser` + shaping OpenType via `rustybuzz` para kerning, ligaturas e RTL + `bundled-fonts` Lato OFL opcional + fallback Standard 14), quebra de linha, texto justificado real (`Alignment::Justify`), recuos, listas aninhadas, cabeçalhos/rodapés com 1ª página diferente (`different_first_page`, `{{PAGE}}` / `{{PAGES}}`), marca d'água diagonal translúcida (`Watermark`), Sumário automático em 2 passagens (`TableOfContents`), redimensionamento proporcional de imagens e tabelas multipágina com repetição de cabeçalho. |
| **Backend PDF 1.7 (`quildoc-pdf`, feature `pdf`)** | `PdfRenderer` emitindo PDF 1.7 (`pdf-writer`), fontes Type1 Standard 14 (`WinAnsiEncoding`), fontes TrueType Unicode **com subsetting automático** (`subsetter`, `Type0` / `CIDFontType2` + `ToUnicode` CMap remapeado), decodificação PNG e WebP com canal alpha `/SMask`, passthrough JPEG (`DCTDecode`), renderização vetorial pura de SVG, marcas d'água translúcidas (`/ExtGState`), anotações clicáveis de link URI e metadados. |
| **Segurança e Diagnósticos** | `SecurityLimits` configurável contra *ZIP bombs* (leitura limitada por fluxo e razão de compressão), *path traversal*, XXE/Billion Laughs, excesso de entradas ZIP, profundidade abusiva de XML, spans gigantes em tabelas (`max_table_span = 1.024`), bombas de pixels em imagens (`25M` pixels / `64 MiB` máx.) e URIs perigosas no PDF (`javascript:`, `data:`). Erros fatais (`Result<_, E>`) são estritamente separados de avisos não fatais (`Diagnostics`). |

---

## Instalação

Adicione o `quildoc` ao seu projeto sem precisar clonar este repositório.

**Via crates.io:**

```bash
cargo add quildoc
```

```toml
[dependencies]
quildoc = "0.4"
```

**Diretamente pelo GitHub:**

```toml
[dependencies]
quildoc = { git = "https://github.com/Glegorio/QUILDOC" }
```

### Feature Flags

Features padrão: `["docx", "xlsx", "pdf"]`. Desabilite o padrão para compilar apenas os módulos necessários:

| Feature | Dependências Externas Adicionadas | Capacidades Habilitadas |
|---|---|---|
| *(nenhuma / `default-features = false`)* | **0** (apenas `std`) | `quildoc-ir`: Document IR, estilos, unidades, `replace_text`, `replace_all`, `TemplateEngine`, `to_markdown`, `to_html`, `validate`, `summary` |
| `docx` | `zip`, `quick-xml` | `DocxReader`, `DocxWriter`, `read_docx*`, `write_docx`, `to_docx_bytes` |
| `xlsx` | `zip`, `quick-xml` | `XlsxWorkbook`, `XlsxStreamReader`, `Workbook`, `XlsxWriter`, `open_xlsx*`, `write_xlsx`, `to_xlsx_bytes` |
| `pdf` | `ttf-parser`, `rustybuzz`, `pdf-writer`, `subsetter`, `png`, `image-webp`, `flate2` | `FontRegistry`, `LayoutEngine`, `PdfRenderer`, `to_pdf*`, `write_pdf*` |
| `bundled-fonts` | *(habilita `pdf` + fontes OFL Lato embutidas)* | `FontRegistry::with_bundled_fonts`, `to_pdf_bundled`, `write_pdf_bundled` |
| `serde` | `serde` | `Serialize` / `Deserialize` para `Document` IR, estilos, recursos e diagnósticos |

```toml
[dependencies]
quildoc = { version = "0.4", default-features = false, features = ["docx", "pdf", "bundled-fonts"] }
```

**MSRV:** Rust `1.85+` (Edition `2024`).

---

## Exemplo Rápido

Projetado sob a **Regra dos 5 Minutos** ([docs/dx-rules.md](docs/dx-rules.md)): simplicidade quase Python para 80% dos casos, com controle total de baixo nível sempre disponível.

```rust
use quildoc::prelude::*;

fn main() -> Result<(), QuildocError> {
    let mut doc = Document::a4()
        .title("Proposta Comercial")
        .watermark("RASCUNHO")
        .header("Proposta {{ANO}} · Página {{PAGE}} de {{PAGES}}")
        .toc("Sumário")
        .heading("Proposta para {{CLIENTE}}")
        .justified("Preparado para {{CLIENTE}} em Rust puro, sem binários externos.")
        .table(|t| {
            t.header(["Serviço", "Qtd", "Total"])
                .row(["Licença Anual", "2", "R$ 2.400,00"])
                .row(["Implantação", "1", "Inclusa"])
                .header_bg("#1E293B")
                .striped("#F1F5F9")
                .padding(6.0)
        });

    doc.replace_all(&[("{{CLIENTE}}", "Acme Ltda"), ("{{ANO}}", "2026")]);
    // Com `feature = "serde"`, basta chamar `doc.render(&minha_struct)?`!

    // Um único verbo salva em PDF, DOCX, HTML, Markdown ou JSON pela extensão
    quildoc::save(&doc, "proposta.pdf")?;
    quildoc::save(&doc, "proposta.docx")?;
    quildoc::save(&doc, "proposta.html")?;
    quildoc::save(&doc, "proposta.md")?;

    // Planilhas XLSX multi-aba no mesmo estilo fluente
    Workbook::new()
        .sheet("Vendas", |s| {
            s.freeze_header(true)
                .header(["Produto", "Qtd", "Total"])
                .row(("Licença Anual", 2, formula_cached("=B2*1200", 2400.0)))
        })
        .save("vendas.xlsx")?;

    Ok(())
}
```

---

## Manual de Uso

Para um dicionário completo com a sintaxe de cada função, struct e método acompanhado de exemplos práticos, consulte [docs/referencia-api.md](docs/referencia-api.md).

### Processamento de Templates DOCX (Disco e Memória)

```rust
use quildoc::prelude::*;

fn gerar_contrato() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = quildoc::read_docx("contrato_template.docx")?;
    doc.replace_text("{{CLIENTE}}", "Acme Tecnologia Ltda");
    doc.replace_text("{{DATA}}", "17/12/2026");

    quildoc::write_docx(&doc, "contrato_final.docx")?;
    quildoc::write_pdf_default(&doc, "contrato_final.pdf")?;
    Ok(())
}
```

Para serviços HTTP, workers serverless ou WebAssembly (sem acesso a filesystem):

```rust
let mut doc = quildoc::read_docx_bytes(&docx_entrada)?;
doc.replace_text("{{CLIENTE}}", "Acme Tecnologia Ltda");

let docx_bytes: Vec<u8> = quildoc::to_docx_bytes(&doc)?;
let pdf_bytes: Vec<u8> = quildoc::to_pdf_default(&doc)?;
```

### Emissão PDF 1.7 e Fontes TrueType

Por padrão, `to_pdf_default` / `write_pdf_default` usa métricas Standard 14 Helvetica integradas. Para renderização Unicode completa com incorporação de fonte (`CIDFontType2` + `ToUnicode` CMap), carregue arquivos `.ttf`/`.otf` ou slices de bytes em `FontRegistry`:

```rust
use quildoc::prelude::*;

let mut fonts = FontRegistry::new();
fonts.load_file("Inter", "assets/Inter-Regular.ttf")?;
fonts.set_default("Inter");

let pdf_bytes = quildoc::to_pdf(&doc, &fonts)?;
std::fs::write("saida.pdf", pdf_bytes)?;
```

### Leitura XLSX e Streaming Incremental

`XlsxStreamReader` faz parsing sequencial das linhas diretamente do fluxo deflate do ZIP sem materializar todas as linhas em memória. `XlsxWorkbook` carrega as tabelas globais `sharedStrings.xml` e `styles.xml` na abertura.

```rust
use quildoc::prelude::*;

fn processar_vendas() -> Result<(), OoxmlError> {
    let mut wb = quildoc::open_xlsx("vendas.xlsx")?;

    for aba in wb.sheets() {
        println!("{} ({:?})", aba.name, aba.state);
    }

    for row in wb.stream_sheet("Vendas")?.skip(1).take(100) {
        let row = row?;
        let produto = row.get(1).and_then(Cell::as_str).unwrap_or("");
        let valor = row.get(2).and_then(Cell::as_f64).unwrap_or(0.0);
        println!("Linha {}: {} = {:.2}", row.index, produto, valor);
    }

    Ok(())
}
```

### Limites de Segurança, Validação e Diagnósticos

Todo pacote ZIP/XML/DOCX/XLSX recebido externamente é tratado como entrada não confiável. Customize `SecurityLimits` e inspecione avisos não fatais via `DocxReader` / `XlsxWorkbook`:

```rust
use quildoc::prelude::*;

let limits = SecurityLimits {
    max_archive_bytes: 16 * 1024 * 1024,
    max_entries: 1_024,
    max_part_bytes: 8 * 1024 * 1024,
    max_total_uncompressed_bytes: 32 * 1024 * 1024,
    max_compression_ratio: 100,
    max_xml_depth: 128,
    max_table_span: 1_024,
};

let output = DocxReader::open_with_limits("upload.docx", limits)?;
output.document.validate()?;

for diag in &output.diagnostics {
    eprintln!("{diag}");
}
```

---

## CLI

Instale o binário `quildoc` diretamente sem clonar o repositório:

```bash
cargo install quildoc
```

| Comando | Ação |
|---|---|
| `quildoc inspect <arquivo.docx>` | Imprime o `summary()` estrutural e diagnósticos não fatais do documento |
| `quildoc to-pdf <entrada.docx> <saida.pdf>` | Converte um arquivo `.docx` diretamente para `.pdf` |
| `quildoc replace <in.docx> <out.docx> <de> <para>` | Substitui placeholders textuais em um `.docx` |
| `quildoc sheets <arquivo.xlsx>` | Lista nomes de abas, estado de visibilidade e sistema de datas |
| `quildoc version` | Exibe versão e feature flags compiladas |

---

## Arquitetura

```text
                 ┌─────────────────┐
                 │    quildoc-ir   │  Document IR, estilos, unidades (Pt), validação
                 └────────┬────────┘
                          │
          ┌───────────────┼───────────────┐
          ▼               ▼               ▼
   ┌────────────┐  ┌─────────────┐  ┌───────────┐
   │ quildoc-ooxml│  │ quildoc-layout│  │ Extensões │
   └────────────┘  └──────┬──────┘  └───────────┘
                          ▼
                    ┌───────────┐
                    │ quildoc-pdf │
                    └───────────┘

                    ┌───────────┐
                    │   quildoc   │  Fachada pública, CLI, prelude, feature flags
                    └───────────┘
```

- `quildoc-ir` possui **0 dependências externas** e não depende de nenhum crate de formato.
- Crates internos nunca dependem da fachada `quildoc`.
- `quildoc-layout` emite uma `LayoutTree` agnóstica, independente do backend PDF.

---

## Benchmarks

Benchmark reproduzível executado com `cargo run --release -p quildoc --example benchmark` (`Windows x86_64`, `rustc 1.100.1`, features padrão):

| Cenário | Tempo Medido | Saída / Throughput |
|---|---|---|
| Escrita DOCX 10 páginas (`to_docx_bytes`) | `2.63 ms` | `3.611 bytes` |
| Leitura DOCX 10 páginas (`read_docx_bytes`) | `1.40 ms` | `Document` IR |
| Substituição de placeholders (`replace_text`) | `0.18 ms` | Em memória |
| Layout 10 páginas (`LayoutEngine::layout`) | `0.73 ms` | `10` páginas |
| Emissão PDF 1.7 10 páginas (`PdfRenderer`) | `3.00 ms` | `11.432 bytes` |
| **Streaming XLSX 100.000 linhas × 5 colunas** | **`478.12 ms`** | **~209.153 linhas/s** (`500.000` células) |

Consulte [docs/benchmarks.md](docs/benchmarks.md) para metodologia e condições de teste.

---

## Documentação

- [Guia de Referência da API](docs/referencia-api.md) ([EN](docs/api-reference.md))
- [Arquitetura do Workspace](docs/architecture.pt-BR.md) ([EN](docs/architecture.md))
- [Especificação do Document IR](docs/document-ir.pt-BR.md) ([EN](docs/document-ir.md))
- [Matriz de Compatibilidade](docs/compatibility.pt-BR.md) ([EN](docs/compatibility.md))
- [Modelo de Segurança e Hardening](docs/security.pt-BR.md) ([EN](docs/security.md))
- [Relatório de Auditoria Funcional e de Segurança](docs/audit-report.pt-BR.md) ([EN](docs/audit-report.md))
- [Benchmarks](docs/benchmarks.pt-BR.md) ([EN](docs/benchmarks.md))
- [Changelog](CHANGELOG.md)

## Segurança

Consulte [docs/security.pt-BR.md](docs/security.pt-BR.md) para detalhes do modelo de ameaças, proteção contra ZIP bombs, *path traversal*, XXE, spans gigantes de tabela, limites de decodificação de imagens e validação de URIs PDF.

## Licença

Licenciado sob licença dual **MIT** ou **Apache-2.0**, à sua escolha:

- [LICENSE-MIT](LICENSE-MIT)
- [LICENSE-APACHE](LICENSE-APACHE)
