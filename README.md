<div align="center">

<img src="assets/quildoc-banner.svg" alt="quildoc" width="640" />

<br />

[![Rust](https://img.shields.io/badge/Rust-1.85%2B-7C3AED?style=flat-square&logo=rust&logoColor=white)](#installation)
[![License](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-0EA5E9?style=flat-square)](#license)
[![Unsafe](https://img.shields.io/badge/unsafe-forbid-10B981?style=flat-square)](#security)
[![DOCX](https://img.shields.io/badge/DOCX-read%20%2F%20write-8B5CF6?style=flat-square)](#supported-capabilities)
[![XLSX](https://img.shields.io/badge/XLSX-read%20%2F%20write%20%2F%20streaming-059669?style=flat-square)](#xlsx-reading-and-incremental-streaming)
[![PDF](https://img.shields.io/badge/PDF-1.7-E11D48?style=flat-square)](#pdf-17-emission-and-truetype-fonts)

<br />

**English** · [Português](README.pt-BR.md)

<br />

[Installation](#installation) ·
[Quick Start](#quick-start) ·
[Usage Guide](#usage-guide) ·
[CLI](#cli) ·
[Architecture](#architecture) ·
[Benchmarks](#benchmarks) ·
[API Reference](docs/api-reference.md)

</div>

---

## Overview

`quildoc` is a modular, pure-Rust library for reading, creating, manipulating, and converting **DOCX**, **XLSX**, and **PDF** documents.

All formats converge on a format-independent semantic model (**Document IR**) in `quildoc-ir`. The entire workspace enforces `#![forbid(unsafe_code)]`, has zero mandatory C/C++ native dependencies, and does not invoke external binaries such as LibreOffice or Microsoft Office.

### Supported Capabilities

| Domain | Implemented Scope |
|---|---|
| **Document IR (`quildoc-ir`)** | Value-owned `Send + Sync` tree (`Document`, `Section`, `PageSetup`, `HeaderFooter`, `Block`, `Paragraph`, `Inline`, `Table`, `List`, `ImageBlock`); typographic point (`Pt`) unit conversions; deterministic 4-level style inheritance with cycle detection; `Arc<[u8]>` binary resource registry; fluent builder API; `TemplateEngine` (loops, conditionals, dynamic table rows, `replace_all`); Markdown (GFM) and self-contained HTML5 export; optional `serde` JSON support; structural validation (`validate` / `validate_all`); `summary()` debug view. |
| **DOCX (`quildoc-ooxml`, feature `docx`)** | Secure OPC/ZIP reader (`DocxReader`) and writer (`DocxWriter`) supporting metadata (`core.xml`), named styles and inheritance (`styles.xml`), ordered/unordered lists (`numbering.xml`), paragraphs, runs, inline formatting, soft line breaks, page breaks, external hyperlinks, rich tables (`tblHeader`, `gridSpan`, `vMerge` ↔ `row_span`, cell shading `w:shd`, per-side borders, `w:vAlign`, zebra striping), embedded PNG/JPEG images, headers/footers, and `sectPr` page setup. |
| **XLSX (`quildoc-ooxml`, feature `xlsx`)** | Workbook reader (`XlsxWorkbook`), streaming row iterator (`XlsxStreamReader`), and workbook writer (`Workbook`, `SheetBuilder`, `XlsxWriter`, `write_xlsx`, `to_xlsx_bytes`) supporting multi-sheet workbooks, styled headers, auto-fitted/custom column widths, frozen headers, shared and inline strings, numbers, booleans, error cells, merged ranges, `1900`/`1904` date systems, formulas (with/without cached values), and explicit `CellValue::FormulaUncached` reporting. |
| **Layout Engine (`quildoc-layout`, feature `pdf`)** | Format-independent `LayoutTree` with top-down `Pt` coordinates, `FontRegistry` (`ttf-parser` + `rustybuzz` OpenType shaping for kerning, ligatures & RTL + optional `bundled-fonts` Lato OFL + Standard 14 fallback), word-wrapping line breaking, true `Alignment::Justify`, indents, nested lists, running & first-page headers/footers (`different_first_page`, `{{PAGE}}` / `{{PAGES}}`), translucent diagonal `Watermark`, 2-pass automatic `TableOfContents`, proportional image sizing, and multi-page table splitting with header repetition. |
| **PDF 1.7 Backend (`quildoc-pdf`, feature `pdf`)** | `PdfRenderer` emitting PDF 1.7 streams (`pdf-writer`), Standard 14 Type1 fonts (`WinAnsiEncoding`), **subsetted** TrueType Unicode fonts (`subsetter`, `Type0` / `CIDFontType2` + remapped `ToUnicode` CMap), PNG & WebP decoding with alpha `/SMask` separation, direct JPEG passthrough (`DCTDecode`), pure-Rust SVG vector rendering, translucent `/ExtGState` watermarks, clickable URI `/Link` annotations, and document metadata. |
| **Security & Diagnostics** | Configurable `SecurityLimits` guarding against ZIP bombs (streaming byte limits and compression ratio checks), path traversal, XXE/Billion Laughs, excessive archive entries, abusive XML nesting depth, giant table spans (`max_table_span = 1,024`), oversized image allocations (`25M` pixels / `64 MiB` max), and unsafe PDF link URIs (`javascript:`, `data:`). Fatal errors (`Result<_, E>`) are strictly separated from non-fatal `Diagnostics`. |

---

## Installation

Add `quildoc` to your project without cloning this repository.

**From crates.io:**

```bash
cargo add quildoc
```

```toml
[dependencies]
quildoc = "0.4"
```

**Directly from GitHub:**

```toml
[dependencies]
quildoc = { git = "https://github.com/Glegorio/QUILDOC" }
```

### Feature Flags

Default features: `["docx", "xlsx", "pdf"]`. Disable defaults to compile only the modules you need:

| Feature | External Dependencies Added | Capabilities Enabled |
|---|---|---|
| *(none / `default-features = false`)* | **0** (`std` only) | `quildoc-ir`: Document IR, styles, units, `replace_text`, `replace_all`, `TemplateEngine`, `to_markdown`, `to_html`, `validate`, `summary` |
| `docx` | `zip`, `quick-xml` | `DocxReader`, `DocxWriter`, `read_docx*`, `write_docx`, `to_docx_bytes` |
| `xlsx` | `zip`, `quick-xml` | `XlsxWorkbook`, `XlsxStreamReader`, `Workbook`, `XlsxWriter`, `open_xlsx*`, `write_xlsx`, `to_xlsx_bytes` |
| `pdf` | `ttf-parser`, `rustybuzz`, `pdf-writer`, `subsetter`, `png`, `image-webp`, `flate2` | `FontRegistry`, `LayoutEngine`, `PdfRenderer`, `to_pdf*`, `write_pdf*` |
| `bundled-fonts` | *(enables `pdf` + embedded OFL Lato TTF)* | `FontRegistry::with_bundled_fonts`, `to_pdf_bundled`, `write_pdf_bundled` |
| `serde` | `serde` | `Serialize` / `Deserialize` for `Document` IR, styles, resources, and diagnostics |

```toml
[dependencies]
quildoc = { version = "0.4", default-features = false, features = ["docx", "pdf", "bundled-fonts"] }
```

**MSRV:** Rust `1.85+` (Edition `2024`).

---

## Quick Start

Designed around the **5-Minute Junior Rule** ([docs/dx-rules.md](docs/dx-rules.md)): zero ceremony for common tasks, full low-level control whenever you need it.

```rust
use quildoc::prelude::*;

fn main() -> Result<(), QuildocError> {
    let mut doc = Document::a4()
        .title("Commercial Proposal")
        .watermark("DRAFT")
        .header("Proposal {{YEAR}} · Page {{PAGE}} of {{PAGES}}")
        .toc("Contents")
        .heading("Proposal for {{CLIENT}}")
        .justified("Prepared for {{CLIENT}} in pure Rust with zero external binaries.")
        .table(|t| {
            t.header(["Service", "Qty", "Total"])
                .row(["Annual License", "2", "$2,400.00"])
                .row(["Onboarding", "1", "Included"])
                .header_bg("#1E293B")
                .striped("#F1F5F9")
                .padding(6.0)
        });

    doc.replace_all(&[("{{CLIENT}}", "Acme Corp"), ("{{YEAR}}", "2026")]);
    // With `feature = "serde"`, you can also call `doc.render(&my_struct)?`!

    // One verb saves to PDF, DOCX, HTML, Markdown, or JSON based on extension
    quildoc::save(&doc, "proposal.pdf")?;
    quildoc::save(&doc, "proposal.docx")?;
    quildoc::save(&doc, "proposal.html")?;
    quildoc::save(&doc, "proposal.md")?;

    // Multi-sheet XLSX spreadsheets with the same fluent style
    Workbook::new()
        .sheet("Sales", |s| {
            s.freeze_header(true)
                .header(["Product", "Qty", "Total"])
                .row(("Annual License", 2, formula_cached("=B2*1200", 2400.0)))
        })
        .save("sales.xlsx")?;

    Ok(())
}
```

---

## Usage Guide

For a complete dictionary of all public functions, structs, and methods with copy-pasteable snippets, see [docs/api-reference.md](docs/api-reference.md).

### DOCX Template Processing (Disk and In-Memory)

```rust
use quildoc::prelude::*;

fn render_contract() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = quildoc::read_docx("contract_template.docx")?;
    doc.replace_text("{{CLIENT}}", "Acme Corp");
    doc.replace_text("{{DATE}}", "2026-12-17");

    quildoc::write_docx(&doc, "contract_out.docx")?;
    quildoc::write_pdf_default(&doc, "contract_out.pdf")?;
    Ok(())
}
```

For HTTP services, serverless workers, or WebAssembly environments without filesystem access:

```rust
let mut doc = quildoc::read_docx_bytes(&incoming_docx)?;
doc.replace_text("{{CLIENT}}", "Acme Corp");

let docx_bytes: Vec<u8> = quildoc::to_docx_bytes(&doc)?;
let pdf_bytes: Vec<u8> = quildoc::to_pdf_default(&doc)?;
```

### PDF 1.7 Emission and TrueType Fonts

By default, `to_pdf_default` / `write_pdf_default` uses built-in Standard 14 Helvetica metrics. For full Unicode rendering and font embedding (`CIDFontType2` + `ToUnicode` CMap), load `.ttf`/`.otf` files or byte slices into `FontRegistry`:

```rust
use quildoc::prelude::*;

let mut fonts = FontRegistry::new();
fonts.load_file("Inter", "assets/Inter-Regular.ttf")?;
fonts.set_default("Inter");

let pdf_bytes = quildoc::to_pdf(&doc, &fonts)?;
std::fs::write("output.pdf", pdf_bytes)?;
```

### XLSX Reading and Incremental Streaming

`XlsxStreamReader` parses rows sequentially from the underlying ZIP deflate stream without materializing all rows in memory. `XlsxWorkbook` loads global `sharedStrings.xml` and `styles.xml` tables once on open.

```rust
use quildoc::prelude::*;

fn stream_sales() -> Result<(), OoxmlError> {
    let mut wb = quildoc::open_xlsx("sales.xlsx")?;

    for sheet in wb.sheets() {
        println!("{} ({:?})", sheet.name, sheet.state);
    }

    for row in wb.stream_sheet("Sales")?.skip(1).take(100) {
        let row = row?;
        let product = row.get(1).and_then(Cell::as_str).unwrap_or("");
        let amount = row.get(2).and_then(Cell::as_f64).unwrap_or(0.0);
        println!("Row {}: {} = {:.2}", row.index, product, amount);
    }

    Ok(())
}
```

### Security Limits, Validation, and Diagnostics

All external ZIP/XML/DOCX/XLSX inputs are treated as untrusted. Customize `SecurityLimits` and inspect non-fatal `Diagnostics` via `DocxReader` / `XlsxWorkbook`:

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

Install the `quildoc` binary directly without cloning:

```bash
cargo install quildoc
```

| Command | Action |
|---|---|
| `quildoc inspect <file.docx>` | Print document structural `summary()` and non-fatal diagnostics |
| `quildoc to-pdf <input.docx> <output.pdf>` | Convert a `.docx` file directly to `.pdf` |
| `quildoc replace <in.docx> <out.docx> <from> <to>` | Replace text placeholders across a `.docx` document |
| `quildoc sheets <file.xlsx>` | List worksheet names, visibility states, and workbook date system |
| `quildoc version` | Display version and compiled feature flags |

---

## Architecture

```text
                 ┌─────────────────┐
                 │    quildoc-ir   │  Document IR, styles, units (Pt), validation
                 └────────┬────────┘
                          │
          ┌───────────────┼───────────────┐
          ▼               ▼               ▼
   ┌────────────┐  ┌─────────────┐  ┌───────────┐
   │ quildoc-ooxml│  │ quildoc-layout│  │ Extensions│
   └────────────┘  └──────┬──────┘  └───────────┘
                          ▼
                    ┌───────────┐
                    │ quildoc-pdf │
                    └───────────┘

                    ┌───────────┐
                    │   quildoc   │  Public facade, CLI, prelude, feature flags
                    └───────────┘
```

- `quildoc-ir` has **0 external dependencies** and never depends on format crates.
- Internal crates never depend on the `quildoc` facade.
- `quildoc-layout` emits a backend-agnostic `LayoutTree` independent of PDF.

---

## Benchmarks

Reproducible benchmark executed with `cargo run --release -p quildoc --example benchmark` (`Windows x86_64`, `rustc 1.100.1`, default features):

| Scenario | Measured Time | Output / Throughput |
|---|---|---|
| 10-page DOCX write (`to_docx_bytes`) | `2.63 ms` | `3,611 bytes` |
| 10-page DOCX read (`read_docx_bytes`) | `1.40 ms` | `Document` IR |
| Placeholder replacement (`replace_text`) | `0.18 ms` | In-memory |
| 10-page layout (`LayoutEngine::layout`) | `0.73 ms` | `10` pages |
| 10-page PDF 1.7 emission (`PdfRenderer`) | `3.00 ms` | `11,432 bytes` |
| **100,000-row × 5-col XLSX streaming** | **`478.12 ms`** | **~209,153 rows/s** (`500,000` cells) |

See [docs/benchmarks.md](docs/benchmarks.md) for methodology and caveats.

---

## Documentation

- [API Reference Guide](docs/api-reference.md) ([PT-BR](docs/referencia-api.md))
- [Workspace Architecture](docs/architecture.md) ([PT-BR](docs/architecture.pt-BR.md))
- [Document IR Specification](docs/document-ir.md) ([PT-BR](docs/document-ir.pt-BR.md))
- [Compatibility Matrix](docs/compatibility.md) ([PT-BR](docs/compatibility.pt-BR.md))
- [Security Model & Hardening](docs/security.md) ([PT-BR](docs/security.pt-BR.md))
- [Security & Functional Audit Report](docs/audit-report.md) ([PT-BR](docs/audit-report.pt-BR.md))
- [Benchmarks](docs/benchmarks.md) ([PT-BR](docs/benchmarks.pt-BR.md))
- [Changelog](CHANGELOG.md)

## Security

See [docs/security.md](docs/security.md) for threat model details, ZIP bomb protection, path traversal validation, XML depth limits, and image decoding bounds.

## License

Dual-licensed under **MIT** or **Apache-2.0**, at your option:

- [LICENSE-MIT](LICENSE-MIT)
- [LICENSE-APACHE](LICENSE-APACHE)
