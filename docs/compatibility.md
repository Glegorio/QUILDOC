**English** · [Português](compatibility.pt-BR.md)

# Compatibility Matrix (`quildoc`)

## Platforms & CI Targets

| Target | Status | Notes |
|---|---|---|
| `x86_64-pc-windows-msvc` | Validated (local + CI) | Full test suite + CLI + benchmarks |
| `x86_64-unknown-linux-gnu` | Validated (CI) | Full workspace tests, clippy, feature matrix |
| `macos-latest` | Validated (CI) | Full workspace tests |
| `wasm32-unknown-unknown` | Validated in CI (`quildoc-ir`) | `quildoc-ir`, `quildoc-ooxml`, `quildoc-layout`, and `quildoc-pdf` have zero C/native deps; use `*_bytes` APIs in WASM |

## Format & Feature Support

| Module / Feature | Status | Implemented Scope |
|---|---|---|
| `quildoc-ir` | Implemented | Document IR, fluent dialect, `Pt` units, 4-level style inheritance, `Arc<[u8]>` resources, diagnostics, `replace_text`, `validate`, `summary()` |
| `docx` read & write (`quildoc-ooxml`) | Implemented | Secure ZIP/OPC (`SecurityLimits`), multi-section Portrait/Landscape round-trip, metadata, styles, ordered/unordered lists, tables (`tblHeader`, `gridSpan`, `vMerge`), PNG/JPEG images, external links, headers/footers |
| `xlsx` read & streaming (`quildoc-ooxml`) | Implemented | `XlsxWorkbook` & `XlsxStreamReader`, sheet states, shared/inline strings, numbers, booleans, 1900/1904 dates, errors, merged cells, cached & uncached formulas |
| `pdf` (`quildoc-layout`, `quildoc-pdf`) | Implemented | `FontRegistry` (`ttf-parser` + Standard 14 fallback), word-wrapping (including oversized words), pagination, repeating table headers, `{{PAGE}}`/`{{PAGES}}`, PDF 1.7, TrueType Unicode embedding, PNG with `/SMask`, JPEG (`Gray`/`RGB`/`CMYK`), safe URI links |

## Out of Scope for v0.1

VBA macros, SmartArt/WordArt/OLE, track changes/comments, full OMML math, Excel formula recalculation, PDF → DOCX reconstruction, legacy binary `.doc`/`.xls`, and external office executables.
