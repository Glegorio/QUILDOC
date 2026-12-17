**English** · [Português](referencia-api.md)

# API Reference Guide (`quildoc`)

A practical dictionary of `quildoc`'s public API: **exact syntax**, **what each function/method does**, **errors returned**, and **how to use it**.

> **Recommended import:**
> ```rust
> use quildoc::prelude::*;
> ```

---

## 1. Top-Level Functions (`quildoc::*`)

| Syntax | Feature | Description | Errors |
|---|---|---|---|
| `quildoc::read_docx(path)` | `docx` | Opens and parses a `.docx` file from disk into `Document`. | `OoxmlError` (I/O, ZIP, XML, security limits) |
| `quildoc::read_docx_bytes(bytes)` | `docx` | Parses a `.docx` from `&[u8]` in memory. | `OoxmlError` |
| `quildoc::write_docx(&doc, path)` | `docx` | Validates and writes `Document` to a `.docx` file. | `OoxmlError` (`Core`, `Io`, `Zip`) |
| `quildoc::to_docx_bytes(&doc)` | `docx` | Validates and serializes `Document` into `.docx` `Vec<u8>`. | `OoxmlError` (`Core`, `Zip`) |
| `quildoc::open_xlsx(path)` | `xlsx` | Opens an `.xlsx` workbook from disk. | `OoxmlError` |
| `quildoc::open_xlsx_bytes(bytes)` | `xlsx` | Opens an `.xlsx` workbook from `&[u8]`. | `OoxmlError` |
| `quildoc::to_pdf(&doc, &fonts)` | `pdf` | Lays out and renders `Document` to PDF 1.7 `Vec<u8>` using `FontRegistry`. | `PdfError` (`Layout`, `Io`) |
| `quildoc::to_pdf_default(&doc)` | `pdf` | Zero-config PDF 1.7 rendering using built-in Standard 14 fonts. | `PdfError` |
| `quildoc::write_pdf(&doc, &fonts, path)` | `pdf` | Renders and saves a `.pdf` file using `FontRegistry`. | `PdfError` |
| `quildoc::write_pdf_default(&doc, path)` | `pdf` | Renders and saves a `.pdf` file zero-config. | `PdfError` |

---

## 2. Fluent Document Builders (`Document`)

| Syntax | Description |
|---|---|
| `Document::a4()` / `Document::letter()` | Creates a document with one ready ISO A4 or US Letter portrait section. |
| `Document::with_page_setup(ps)` | Creates a document with one section using a custom `PageSetup`. |
| `Document::new()` | Creates an empty document (0 sections). |
| `.title(...)` / `.author(...)` / `.subject(...)` / `.language(...)` | Sets document metadata fields. |
| `.style(Style::new(...))` | Registers a named style in `document.stylesheet`. |
| `.header_text("...")` / `.footer_text("...")` | Sets plain-text running header/footer on the active section (supports `{{PAGE}}` / `{{PAGES}}` in PDF). |
| `.heading("...")` | Appends a 16pt bold heading paragraph. |
| `.paragraph("...")` | Appends a plain-text paragraph. |
| `.rich_paragraph(\|p\| ...)` | Builds a rich paragraph via closure (`.text`, `.bold`, `.italic`, `.styled`, `.link`, `.image`, `.line_break`, `.align`). |
| `.bullet_list([...])` / `.numbered_list([...])` | Appends an unordered or ordered list. |
| `.table_from_rows([[...]])` / `.table_with_header([...], [[...]])` | Appends a table (with optional repeating header row). |
| `.image_block(fmt, bytes, w, h, alt)` | Registers an image in `resources` and appends a centered block image. |
| `.page_break()` / `.new_section(PageSetup::...)` | Inserts a page break or starts a new section with its own `PageSetup`. |

---

## 3. Manipulation, Validation & Debugging

| Syntax | Description | Errors |
|---|---|---|
| `doc.replace_text(pattern, replacement)` | Replaces all non-overlapping matches across body, headers, footers, tables, lists, and links—including placeholders split across multiple `TextRun`s. | Infallible (`usize` count) |
| `doc.plain_text()` | Extracts body text joined by `\n`. | Infallible |
| `doc.paragraphs()` / `doc.tables()` | Iterators over top-level paragraphs/tables across all sections. | Infallible |
| `doc.find_paragraphs(\|p\| ...)` | Recursively finds paragraphs matching a predicate (including inside tables/lists). | Infallible |
| `doc.validate()` | Validates styles, cycles, resources, page bounds, finite dimensions, and table spans (`1..=1_024`). | `CoreError` |
| `doc.validate_all()` | Returns all structural validation errors as `Vec<CoreError>`. | Infallible |
| `doc.summary()` | Returns a human-readable structural tree string for terminal debugging. | Infallible |

---

## 4. OOXML Security & Diagnostics (`DocxReader`, `DocxWriter`, `XlsxWorkbook`)

| Syntax | Description | Errors |
|---|---|---|
| `DocxReader::open(path)` / `open_with_limits(path, limits)` | Opens a `.docx` returning `ReadOutput { document, diagnostics }`. | `OoxmlError` |
| `DocxReader::read_bytes(bytes)` / `read_bytes_with_limits(bytes, limits)` | Parses `.docx` from memory with default or custom `SecurityLimits`. | `OoxmlError` |
| `DocxWriter::save(&doc, path)` / `write_to_bytes(&doc)` | Validates and writes `.docx` returning `Diagnostics`. | `OoxmlError` |
| `XlsxWorkbook::open_file(path)` / `from_bytes(bytes)` | Opens `.xlsx` (loads sheet list, `sharedStrings.xml`, and `styles.xml`). | `OoxmlError` |
| `wb.read_sheet(name)` | Materializes a worksheet into `(Sheet, Diagnostics)`. | `OoxmlError` |
| `wb.stream_sheet(name)` | Opens an incremental `XlsxStreamReader` iterating rows lazily from the ZIP stream. | `OoxmlError` |
| `row.get(col_1based)` / `row.texts()` | Accesses a cell by 1-based column index or formats all cells as strings. | Infallible |
| `cell.as_str()` / `as_f64()` / `as_bool()` / `as_datetime()` | Typed value accessors on `Cell`. | Infallible |

---

## 5. Fonts, Layout & PDF (`FontRegistry`, `LayoutEngine`, `PdfRenderer`)

| Syntax | Description | Errors |
|---|---|---|
| `FontRegistry::new()` | Creates a registry with built-in Standard 14 Helvetica fallback. | Infallible |
| `fonts.load_file(name, path)` / `load_bytes(name, bytes)` | Validates and registers a TrueType/OpenType font face. | `LayoutError` (`Io`, `InvalidFont`) |
| `fonts.set_default(family)` | Sets the default fallback family. | Infallible |
| `LayoutEngine::new(&fonts).layout(&doc)` | Produces a format-independent `LayoutTree`. | `LayoutError` (`Core`) |
| `PdfRenderer::new(&fonts).render(&doc)` | Emits PDF 1.7 `Vec<u8>`. | `PdfError` (`Layout`, `Io`) |
| `PdfRenderer::new(&fonts).render_with_diagnostics(&doc)` | Emits `(Vec<u8>, Diagnostics)` (font fallbacks, skipped images, blocked URIs). | `PdfError` |

---

## 6. Error Types Reference

All error types implement `std::fmt::Display` and `std::error::Error`:

- **`CoreError` (`quildoc-ir`):** `InvalidPageSetup`, `MissingResource`, `MissingStyle`, `StyleInheritanceCycle`, `InvalidTableStructure`, `InvalidDimension`, `Io`.
- **`OoxmlError` (`quildoc-ooxml`):** `Zip`, `Xml { part, source }`, `SecurityLimitExceeded { limit, details }`, `InvalidPath { path, reason }`, `MissingPart`, `InvalidPackage`, `Core`, `Io`.
- **`LayoutError` (`quildoc-layout`):** `Core`, `InvalidFont { name, reason }`, `Io`.
- **`PdfError` (`quildoc-pdf`):** `Layout`, `InvalidImage { reason }`, `Io`.
