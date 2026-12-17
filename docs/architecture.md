**English** · [Português](architecture.pt-BR.md)

# Workspace Architecture (`quildoc`)

## Overview

`quildoc` is structured as a modular Cargo Workspace centered on a format-independent semantic model (**Document IR**) implemented in `quildoc-ir`.

```text
                 ┌─────────────────┐
                 │    quildoc-ir   │  Document IR, styles, units (Pt), validation
                 └────────┬────────┘
                          │
          ┌───────────────┼────────────────┐
          ▼               ▼                ▼
   ┌────────────┐  ┌─────────────┐  ┌────────────┐
   │quildoc-ooxml│  │quildoc-layout│  │ Extensions │
   └────────────┘  └──────┬──────┘  └────────────┘
                          ▼
                    ┌───────────┐
                    │quildoc-pdf│
                    └───────────┘

                    ┌───────────┐
                    │  quildoc  │  Facade, CLI, prelude, feature flags
                    └───────────┘
```

## Crate Responsibilities

| Crate | Responsibility | External Direct Deps |
|---|---|---|
| `quildoc-ir` | Document IR, fluent builders, typographic units (`Pt`), 4-level style inheritance, `Arc<[u8]>` resources, diagnostics, `replace_text`, `validate`, I/O traits | **0** (`std` only) |
| `quildoc-ooxml` | Secure OPC/ZIP layer (`SecurityLimits`), DOCX reader/writer (multi-section), XLSX workbook reader & incremental row streaming (`XlsxStreamReader`) | `zip`, `quick-xml` |
| `quildoc-layout` | `FontRegistry` (`ttf-parser` + Standard 14 fallback), line wrapping, pagination, multi-page tables with repeating headers, format-independent `LayoutTree` | `ttf-parser` |
| `quildoc-pdf` | PDF 1.7 emission, Standard 14 & TrueType Unicode embedding (`CIDFontType2` + `ToUnicode`), PNG with alpha `/SMask`, JPEG (`DeviceGray`/`DeviceRGB`/`DeviceCMYK`), safe URI links | `pdf-writer`, `png`, `flate2`, `ttf-parser` |
| `quildoc` | Public facade, top-level convenience functions, `prelude`, feature flags (`docx`, `xlsx`, `pdf`), and CLI binary | Workspace crates only |

## Dependency Rules

1. `quildoc-ir` has zero external dependencies and never depends on format crates.
2. Internal crates never depend on the `quildoc` facade.
3. `quildoc-layout` never depends on `quildoc-pdf`.

## Architectural Decision Records (ADRs)

- [ADR-0001: Cargo Workspace, MSRV & Feature Flags](decisions/0001-cargo-workspace.md)
- [ADR-0002: Document IR Ownership & Resource Storage](decisions/0002-document-ir-ownership.md)
- [ADR-0003: OOXML Parsing Strategy (`zip` & `quick-xml`)](decisions/0003-ooxml-parser-strategy.md)
- [ADR-0004: Ergonomic Public API Dialect](decisions/0004-ergonomic-api-dialect.md)
- [ADR-0005: Layout Engine & Typography (`ttf-parser`)](decisions/0005-layout-and-typography.md)
- [ADR-0006: PDF 1.7 Emission Backend (`pdf-writer` & `png`)](decisions/0006-pdf-backend.md)
